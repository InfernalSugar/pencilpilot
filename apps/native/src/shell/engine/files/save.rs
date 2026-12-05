//! The engine into a project file: the layers, the open cut's exposures and drawings, the
//! frame rate, the palette, what the app keeps in `extra`; everything the native app
//! doesn't edit (other scenes and cuts, sounds, fonts, reference pictures, line data, the
//! timelapse, layer styles…) kept as the file had it.
//!
//! Drawings are read from the painter a tile at a time on every core and named by their
//! content: a tile the old file already has isn't compressed again but copied over as
//! stored ([`ppstudio::Project::write_from`]); only changed tiles are encoded.

use std::collections::{BTreeMap, HashMap, HashSet};

use ppstudio::{Cut, Drawing, Exposure, Layer, Manifest, Palette, PaletteColour, Project, TileRef};
use rayon::prelude::*;

use super::super::Engine;
use super::Doc;
use super::load::{colour_hex, mark_name, name_of, status_name};
use crate::state::State;

/// How saving went (ms, tiles), for checks.
#[derive(Debug, Clone, Default)]
pub struct SaveTimes {
    /// the window's part (the project made, the changed tiles read), and the rest (written
    /// on another thread)
    pub window_ms: f64,
    pub tiles_ms: f64,
    pub write_ms: f64,
    /// tiles read from the painter, and of those new to the file (compressed)
    pub tiles: usize,
    pub new_tiles: usize,
    /// tiles unchanged since the last save, not read again
    pub reused: usize,
}

const TILE: usize = 64;

/// Now, as RFC 3339 UTC.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // (civil from days: Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!(
        "{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// A small picture of what the canvas shows (at most 320 px across, straight RGBA8): each
/// pixel the average of a 4 × 4 grid of samples over its area (not every pixel: a 4K canvas
/// has 8 million, and the window waits for this). [`png`] makes the file's PNG of it.
pub fn thumbnail(e: &Engine) -> (u32, u32, Vec<u8>) {
    let (w, h) = (e.painter.width() as usize, e.painter.height() as usize);
    let k = (w.max(h)).div_ceil(320).max(1);
    let (tw, th) = (w.div_ceil(k), h.div_ceil(k));
    let src = e.painter.rgba();
    let mut out = vec![0u8; tw * th * 4];
    const N: usize = 4;
    for ty in 0..th {
        for tx in 0..tw {
            let mut acc = [0u32; 4];
            let mut n = 0;
            for sy in 0..N {
                let y = (ty * k + (sy * k) / N).min(h - 1);
                for sx in 0..N {
                    let x = (tx * k + (sx * k) / N).min(w - 1);
                    let i = (y * w + x) * 4;
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = (ty * tw + tx) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n) as u8;
            }
        }
    }
    (tw as u32, th as u32, out)
}

/// The thumbnail as PNG (on the writing thread).
pub fn png((w, h, rgba): &(u32, u32, Vec<u8>)) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, *w, *h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(out)
}

/// A layer as the file keeps it, for a layer the file didn't have.
fn new_layer(id: u32) -> Layer {
    Layer {
        id,
        name: String::new(),
        visible: true,
        opacity: 1.0,
        blend: "normal".into(),
        locked: false,
        alpha_lock: false,
        clip: false,
        imported: false,
        group: 0,
        adjust: None,
        style: None,
        text: None,
        lines: false,
        fill: None,
        smart: None,
        copy_of: None,
        link: None,
        shape: None,
    }
}

/// A layer's mask as the file keeps it (64 × 64 grey tiles, 255 = shown, all-shown tiles
/// left out), as the current app reads it from the engine (`maskThumbnail` at full size);
/// None without a mask. Tiles new to the file go into `p`.
/// A smart layer's source as the file keeps it: its tiles (the painter's own pixels, 15-bit
/// little-endian, as RGBA16 tiles are sized), and its matrix.
fn smart_refs(sm: &brush::smart::Smart, p: &mut Project) -> ppstudio::Smart {
    let mut tiles: Vec<TileRef> = sm
        .tiles()
        // (the file's tiles start at the canvas' corner)
        .filter(|((x, y), _)| *x >= 0 && *y >= 0)
        .map(|((x, y), t)| {
            let bytes = t.to_bytes();
            let hash = ppstudio::tile_hash(&bytes);
            p.tiles.entry(hash.clone()).or_insert(bytes);
            TileRef {
                x: x as u32,
                y: y as u32,
                hash,
            }
        })
        .collect();
    tiles.sort_by_key(|r| (r.y, r.x));
    ppstudio::Smart {
        tiles,
        matrix: sm.m,
    }
}

fn mask_refs(
    painter: &brush::Painter,
    id: u32,
    w: u32,
    h: u32,
    p: &mut Project,
    known: &dyn Fn(&str) -> bool,
) -> Option<Vec<TileRef>> {
    if !painter.layers().iter().any(|l| l.id == id && l.has_mask()) {
        return None;
    }
    let (cols, rows) = (
        w.div_ceil(TILE as u32) as i32,
        h.div_ceil(TILE as u32) as i32,
    );
    let mut out = Vec::new();
    for ((x, y), px) in painter.mask_tiles(id) {
        if x < 0 || y < 0 || x >= cols || y >= rows {
            continue;
        }
        let mut tile = vec![255u8; TILE * TILE];
        let (x0, y0) = (x as usize * TILE, y as usize * TILE);
        let wn = (w as usize - x0).min(TILE);
        let hn = (h as usize - y0).min(TILE);
        for row in 0..hn {
            for col in 0..wn {
                let v = brush::layers::mask_value(px[row][col]);
                tile[row * TILE + col] = (v * 255.0).round() as u8;
            }
        }
        if tile.iter().all(|&v| v == 255) {
            continue;
        }
        let hash = ppstudio::tile_hash(&tile);
        if !known(&hash) {
            p.tiles.entry(hash.clone()).or_insert(tile);
        }
        out.push(TileRef {
            x: x as u32,
            y: y as u32,
            hash,
        });
    }
    out.sort_by_key(|r| (r.y, r.x));
    Some(out)
}

/// Editable strokes (the current app's line data, `lines/<drawing>`) that no longer match
/// their drawing's pixels, so the current app mustn't draw from them again: the names of
/// the drawings whose pixels changed here, to be left out of the file. Every other drawing's
/// line data stays as the file had it, byte for byte. A line layer one of whose drawings
/// changed becomes a plain layer (the painter already makes it one when paint lands on it;
/// one whose pixels changed some other way is made plain here): the current app draws a line
/// layer's drawings from their strokes, and this app doesn't record strokes as line data. A
/// plain layer's editable strokes become plain pixels where its drawing changed (the current
/// app bakes strokes other paint lands on).
pub fn stale_lines(
    layers: &mut [Layer],
    on_layer: &HashMap<u32, HashSet<String>>,
    changed: &HashSet<String>,
) -> std::collections::BTreeSet<String> {
    let none = HashSet::new();
    for l in layers {
        let names = on_layer.get(&l.id).unwrap_or(&none);
        if l.lines && names.iter().any(|n| changed.contains(n)) {
            l.lines = false;
        }
    }
    changed.iter().cloned().collect()
}

/// The project as a file's contents (pixels the old file has left out: see
/// [`Project::write_from`]). Updates `doc`'s painter → file layer ids for new layers.
/// `since_save`: what the painter says may have changed since the last save (tiles of
/// drawings showing, and drawings kept), from [`brush::Painter::take_since_save`].
pub fn project(
    e: &Engine,
    s: &State,
    doc: &mut Doc,
    since_save: brush::SinceSave,
) -> Result<(Project, SaveTimes), String> {
    let mut times = SaveTimes::default();
    let (w, h) = (e.painter.width(), e.painter.height());
    let now = now_rfc3339();
    let app = format!("Krayumi {}", env!("CARGO_PKG_VERSION"));
    let mut p = Project::new(&app, &now, w, h, s.fps.max(1));
    // (the file's manifest as it was opened, read where it is: cloning it whole, every tile's
    // name, is a millisecond or two at 4K)
    let fresh = p.manifest.clone();
    let base: &Manifest = doc.base.as_ref().unwrap_or(&fresh);
    let mut m = base.clone();
    m.app = app;
    m.modified = now;
    m.canvas = ppstudio::Canvas {
        width: w,
        height: h,
        space: e.painter.space(),
        depth: if doc.deep { 16 } else { 8 },
    };
    m.timeline.fps = s.fps.clamp(1, 120);

    // ---- layers: the painter's, bottom first, keeping what the file had for each ----
    let mut next_id = base.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    for pl in e.painter.layers() {
        doc.layer_ids.entry(pl.id).or_insert_with(|| {
            next_id += 1;
            next_id - 1
        });
    }
    let fid = |pid: u32| doc.layer_ids.get(&pid).copied().unwrap_or(0);
    m.layers = e
        .painter
        .layers()
        .iter()
        // (others' strokes as they draw them, drawing together, aren't the project's)
        .filter(|pl| !e.frames.previews.contains(&pl.id))
        .map(|pl| {
            let id = fid(pl.id);
            let mut l = base
                .layers
                .iter()
                .find(|l| l.id == id)
                .cloned()
                .unwrap_or_else(|| new_layer(id));
            l.name = pl.props.name.clone();
            l.visible = pl.props.visible;
            l.locked = pl.props.locked;
            l.opacity = pl.props.opacity;
            l.blend = pl.props.blend.as_str().into();
            l.alpha_lock = pl.props.alpha_lock;
            l.clip = pl.props.clip;
            l.group = pl.group();
            // what the painter keeps of the current app's own (an adjustment's settings, a
            // style, a text or line layer: painting on those makes them plain layers)
            l.adjust = pl
                .props
                .adjust
                .is_some()
                .then(|| pl.props.adjust_spec.clone());
            if super::spec::layer_style(l.style.as_ref()) != pl.props.style {
                l.style = super::spec::style_json(&pl.props.style);
            }
            l.text = (!pl.props.text.is_empty()).then(|| pl.props.text.clone());
            l.lines = pl.props.lines;
            l.fill = (!pl.props.fill.is_empty()).then(|| pl.props.fill.clone());
            l.smart = pl.props.smart.as_ref().map(|sm| smart_refs(&sm.0, &mut p));
            l.copy_of = Some(fid(pl.props.copy_of)).filter(|f| pl.props.copy_of != 0 && *f != 0);
            l.link = (!pl.props.link.is_empty()).then(|| pl.props.link.clone());
            l.shape = (!pl.props.shape.is_empty()).then(|| pl.props.shape.clone());
            l
        })
        .collect();
    {
        m.groups = e
            .painter
            .groups()
            .iter()
            .map(|g| ppstudio::Group {
                id: g.id,
                name: g.name.clone(),
                visible: g.visible,
                opacity: g.opacity,
            })
            .collect();
    }
    let here: HashSet<u32> = m.layers.iter().map(|l| l.id).collect();
    m.active_layer = s
        .sheet
        .tracks
        .get(s.active_layer)
        .map_or(0, |t| fid(t.layer));

    // ---- every scene and cut: each layer's exposures (the open cut's the sheet's) ----
    let previews = &e.frames.previews;
    let adjust = |p: u32| {
        e.painter
            .layers()
            .iter()
            .any(|l| l.id == p && l.props.adjust.is_some())
    };
    let statics: Vec<u32> = s
        .sheet
        .tracks
        .iter()
        .filter(|t| t.kind == 'S' && !previews.contains(&t.layer))
        .map(|t| fid(t.layer))
        .filter(|l| *l != 0 && here.contains(l))
        .collect();
    let mut model = s.cuts.with_sheet(&s.sheet);
    // (the open scene's sound as the timeline has it: clips moved, muted)
    if s.sound.from_file {
        model[s.cuts.scene].audio = s.sound.clips.clone();
    }
    // painter drawing → the painter layer it's on
    let mut drawings: Vec<(u32, u32)> = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();
    let mut kinds: BTreeMap<String, String> = BTreeMap::new();
    let mut scenes: Vec<ppstudio::Scene> = Vec::new();
    for sc in &model {
        let mut cuts = Vec::new();
        for c in &sc.cuts {
            let mut tracks: BTreeMap<u32, Vec<Exposure>> = BTreeMap::new();
            for (p, cels) in &c.tracks {
                let layer = fid(*p);
                if layer == 0 || !here.contains(&layer) || previews.contains(p) {
                    continue;
                }
                let mut ex: Vec<Exposure> = Vec::new();
                for cel in cels {
                    // (a static layer's exposures as they are: it shows its first drawing)
                    ex.push(Exposure {
                        drawing: (cel.drawing != 0).then(|| name_of(cel.drawing)),
                        length: cel.hold.max(1),
                    });
                    if cel.drawing != 0 {
                        if seen.insert(cel.drawing) {
                            drawings.push((cel.drawing, *p));
                        }
                        if let Some(k) = mark_name(cel.mark) {
                            kinds
                                .entry(name_of(cel.drawing))
                                .or_insert_with(|| k.into());
                        }
                    }
                }
                // (an adjustment layer has no drawings: no track, as the current app writes it)
                if ex.is_empty() && adjust(*p) {
                    continue;
                }
                tracks.insert(layer, ex);
            }
            cuts.push(Cut {
                name: c.name.clone(),
                tracks,
                camera: c.camera.map(|k| ppstudio::Camera {
                    x: k.x,
                    y: k.y,
                    width: k.w,
                    height: k.h,
                }),
                action: c.action.clone(),
                dialogue: c.dialogue.clone(),
                transition: c.transition.clone(),
            });
        }
        scenes.push(ppstudio::Scene {
            name: sc.name.clone(),
            cuts,
            audio: sc
                .audio
                .iter()
                .map(|c| ppstudio::AudioClip {
                    name: c.name.clone(),
                    file: c.file.clone(),
                    start: c.start,
                    gain: c.gain,
                    muted: c.muted,
                })
                .collect(),
            markers: sc.markers.clone(),
        });
    }
    (doc.scene, doc.cut) = (s.cuts.scene, s.cuts.cut);
    doc.had_scenes = true;
    m.timeline.static_layers = statics;
    // each layer's production stage, as the state has them (by the file's layer ids)
    m.timeline.layer_stages = s
        .stages
        .iter()
        .filter_map(|(p, st)| {
            let f = fid(*p);
            (f != 0 && here.contains(&f)).then(|| (f.to_string(), st.clone()))
        })
        .collect();
    // keyframes, by the file's layer ids
    m.timeline.motion = s
        .motion
        .iter()
        .filter_map(|(l, keys)| {
            let f = fid(*l);
            (f != 0 && here.contains(&f) && !keys.is_empty()).then(|| (f.to_string(), keys.clone()))
        })
        .collect();
    // colorize masks, by the file's layer ids (ones with a layer gone are left out)
    m.timeline.colorize = s
        .colorize
        .iter()
        .filter_map(|(h, c)| {
            let ids = [fid(*h), fid(c.lines), fid(c.flats)];
            ids.iter().all(|f| *f != 0 && here.contains(f)).then(|| {
                (
                    ids[0].to_string(),
                    ppstudio::Colorize {
                        lines: ids[1],
                        flats: ids[2],
                        gap: c.gap.clamp(0.0, ppstudio::COLORIZE_GAP_MAX),
                    },
                )
            })
        })
        .collect();
    m.timeline.mouth_charts.retain(|c| here.contains(&c.layer));
    // the mouth charts as they are here (lip-sync's)
    if !s.mouths.is_empty() || m.timeline.mouth_charts.is_empty() {
        m.timeline.mouth_charts = s
            .mouths
            .iter()
            .filter(|(_, c)| c.values().any(|d| *d != 0))
            .filter_map(|(p, c)| {
                let f = fid(*p);
                (f != 0 && here.contains(&f)).then(|| ppstudio::MouthChart {
                    layer: f,
                    shapes: c
                        .iter()
                        .filter(|(_, d)| **d != 0)
                        .map(|(k, d)| (k.clone(), name_of(*d)))
                        .collect(),
                })
            })
            .collect();
    }
    // (every chart drawing is written, on a frame or not: the current app's `drawingsIn`)
    for (p, c) in &s.mouths {
        if !here.contains(&fid(*p)) {
            continue;
        }
        for &d in c.values() {
            if d != 0 && seen.insert(d) {
                drawings.push((d, *p));
            }
        }
    }

    // ---- drawing together: the session's whole timeline (every scene and cut, as everyone
    // has it), its drawings with it (kept as they came) ----
    if let Some(tl) = super::super::together::serve::session_timeline(e, s) {
        let lay = |p: u32| Some(fid(p)).filter(|l| *l != 0 && here.contains(l));
        let add = |d: u32, p: u32, drawings: &mut Vec<(u32, u32)>| {
            if d != 0 && !drawings.iter().any(|(x, _)| *x == d) {
                drawings.push((d, p));
            }
        };
        // sound files the session sent go in the file; a clip whose file this app hasn't
        // (nor the file before) can't be written, and is left out
        for (f, b) in e.together.win.sounds() {
            p.audio.insert(f.clone(), b.to_vec());
        }
        let has = |f: &str| {
            p.audio.contains_key(f)
                || doc
                    .source
                    .as_ref()
                    .is_some_and(|o| o.has(&format!("audio/{f}")))
        };
        for sc in &mut scenes {
            sc.audio.retain(|a| has(&a.file));
        }
        m.timeline.mouth_charts = tl
            .mouths
            .iter()
            .filter_map(|c| {
                Some(ppstudio::MouthChart {
                    layer: lay(c.layer)?,
                    shapes: c
                        .shapes
                        .iter()
                        .filter(|(_, d)| **d != 0)
                        .map(|(k, d)| {
                            add(*d, c.layer, &mut drawings);
                            (k.clone(), name_of(*d))
                        })
                        .collect(),
                })
            })
            .collect();
        m.timeline.layer_stages = tl
            .stages
            .iter()
            .filter_map(|(p, st)| Some((lay(*p)?.to_string(), st.clone())))
            .collect();
        m.timeline.motion = tl
            .motion
            .iter()
            .filter_map(|(l, keys)| {
                let keys: Vec<ppstudio::MotionKey> = keys
                    .iter()
                    .filter_map(|k| serde_json::from_value(k.clone()).ok())
                    .collect();
                (!keys.is_empty()).then_some((lay(*l)?.to_string(), keys))
            })
            .collect();
        m.timeline.colorize = tl
            .colorize
            .iter()
            .filter_map(|(h, (l, f, g))| {
                Some((
                    lay(*h)?.to_string(),
                    ppstudio::Colorize {
                        lines: lay(*l)?,
                        flats: lay(*f)?,
                        gap: g.clamp(0.0, ppstudio::COLORIZE_GAP_MAX),
                    },
                ))
            })
            .collect();
        m.timeline.palettes = tl
            .palettes
            .iter()
            .map(|p| ppstudio::Palette {
                name: p.name.clone(),
                colours: p
                    .colours
                    .iter()
                    .map(|c| ppstudio::PaletteColour {
                        name: c.name.clone(),
                        hex: c.hex.clone(),
                    })
                    .collect(),
            })
            .collect();
    }

    // ---- drawings: every cut's from the painter or as kept; a mouth chart's not in any
    // cut as the file had them ----
    let mut keep: HashSet<String> = HashSet::new();
    for c in &m.timeline.mouth_charts {
        keep.extend(c.shapes.values().cloned());
    }
    let ours: HashSet<String> = drawings.iter().map(|(d, _)| name_of(*d)).collect();
    m.drawings = base
        .drawings
        .iter()
        .filter(|(n, _)| keep.contains(*n) && !ours.contains(*n))
        .map(|(n, d)| (n.clone(), d.clone()))
        .collect();
    // each layer's mask, as the painter has it, in every drawing of the layer (as the
    // current app writes it: the mask is the layer's)
    let source_has = |h: &str| doc.source.as_ref().is_some_and(|o| o.has_tile(h));
    let mut masks: HashMap<u32, Option<Vec<TileRef>>> = HashMap::new();
    m.layer_masks.clear();
    for pl in e.painter.layers() {
        let refs = mask_refs(&e.painter, pl.id, w, h, &mut p, &source_has);
        if pl.props.adjust.is_some() {
            // an adjustment layer has no drawings: its mask is kept with it (an empty one, as
            // every adjustment layer starts with, isn't written)
            if let Some(r) = refs.filter(|r| !r.is_empty()) {
                m.layer_masks.insert(fid(pl.id), r);
            }
        } else {
            masks.insert(fid(pl.id), refs);
        }
    }
    // every drawing's tiles, named on every core: a drawing kept as the file has it
    // (unchanged since read) keeps its tiles; one changed here is read from the painter
    // (or from where it was put away: the painter's own pixels, compressed)
    let t0 = std::time::Instant::now();
    let (cols, rows) = (
        w.div_ceil(TILE as u32) as i32,
        h.div_ceil(TILE as u32) as i32,
    );
    use super::super::frames::store::Kept;
    let store = &e.frames.store;
    // 16-bit projects write RGBA16 tiles (8 bytes a pixel); a file's kept tiles stay as
    // they are only when the file was written at this depth
    let deep = doc.deep;
    let bpp = if deep { 8 } else { 4 };
    // (the depth the store's file tiles were read at: saving doesn't change those, so a
    // project whose depth changed re-encodes them at every save until it's opened again)
    let same_depth = doc.file_deep == deep;
    // tiles past the canvas aren't written (as the current app's writer leaves them out); a
    // shared project's tiles at its edge are written as they are, as that writer writes them
    // (a solo project's are cut at the edge)
    let shared = !e.together.view.ids.is_empty();
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < cols && y < rows;
    let mut kept_refs: HashMap<u32, Vec<TileRef>> = HashMap::new();
    // (drawing, tile, where: None the painter, Some(i) the store's i-th tile)
    let mut jobs: Vec<(u32, (i32, i32), Option<usize>)> = Vec::new();
    for (d, _) in &drawings {
        match store.drawings.get(d).map(|k| &**k) {
            Some(Kept::File(refs)) if !same_depth => jobs.extend(
                refs.iter()
                    .enumerate()
                    .filter(|(_, (x, y, _))| on(*x, *y))
                    .map(|(i, (x, y, _))| (*d, (*x, *y), Some(i))),
            ),
            Some(Kept::File(refs)) => {
                kept_refs.insert(
                    *d,
                    refs.iter()
                        .filter(|(x, y, _)| on(*x, *y))
                        .map(|(x, y, h)| TileRef {
                            x: *x as u32,
                            y: *y as u32,
                            hash: h.clone(),
                        })
                        .collect(),
                );
            }
            Some(Kept::Raw(tiles)) => jobs.extend(
                tiles
                    .iter()
                    .enumerate()
                    .filter(|(_, (k, _))| on(k.0, k.1))
                    .map(|(i, (k, _))| (*d, *k, Some(i))),
            ),
            // (from others, drawing together: their RGBA tiles, kept as they came, past the
            // canvas's edge too, as the current app keeps them)
            Some(Kept::Wire(tiles)) => jobs.extend(
                tiles
                    .iter()
                    .enumerate()
                    .filter(|(_, (k, _))| on(k.0, k.1))
                    .map(|(i, (k, _))| (*d, *k, Some(i))),
            ),
            // (put on disk past Settings' memory for frames: read back a tile at a time)
            Some(Kept::Disk(dt)) => jobs.extend(
                dt.keys()
                    .enumerate()
                    .filter(|(_, k)| on(k.0, k.1))
                    .map(|(i, k)| (*d, k, Some(i))),
            ),
            None => jobs.extend(
                e.painter
                    .drawing_tile_keys(*d)
                    .into_iter()
                    .filter(|&(x, y)| on(x, y))
                    .map(|k| (*d, k, None)),
            ),
        }
    }
    let source = doc.source.as_ref();
    let painter = &e.painter;
    // where drawings read from the file had each tile: one that didn't change keeps the
    // file's bytes (the painter rounds faint colour a little on the way out)
    let origin: HashMap<(u32, (i32, i32)), &String> = drawings
        .iter()
        .filter_map(|(d, _)| Some((*d, store.origin.get(d)?)))
        .flat_map(|(d, refs)| refs.iter().map(move |(x, y, h)| ((d, (*x, *y)), h)))
        .collect();
    // (drawing, tile, its name, its bytes when the old file hasn't it)
    // (and the tile's fingerprint: what a save made of it is kept for the next)
    type Named = (u32, (i32, i32), String, Option<Vec<u8>>, Option<u128>);
    // what the last save made of each tile, by its fingerprint: unchanged since and in the
    // file it copies from, the tile isn't read again (a 4K autosave reads a few tiles, not
    // all of them; not drawing together, where tiles at the edge are written as they came)
    if doc.tile_hashes.0 != (w, h) || shared {
        doc.tile_hashes = ((w, h), HashMap::new());
    }
    let cache = &doc.tile_hashes.1;
    let ready = &doc.tile_px;
    // (a tile as the cache has it: in the file copied from, or its bytes made ready)
    let known = |d: u32, k: (i32, i32), f: u128, hash: &String| -> Option<Named> {
        if source.is_some_and(|o| o.has_tile(hash)) {
            return Some((d, k, hash.clone(), None, Some(f)));
        }
        let px = ready.get(&(d, k))?;
        Some((d, k, hash.clone(), Some(px.clone()), Some(f)))
    };
    let reuse = |d: u32, k: (i32, i32), f: Option<u128>| -> Option<Named> {
        let f = f?;
        let (cf, hash) = cache.get(&(d, k))?;
        if *cf != f {
            return None;
        }
        known(d, k, f, hash)
    };
    // (the painter says which tiles may have changed since the last save: the others are
    // what it made of them then, not even read; drawing together, every tile is read)
    let (touched, kept_changed) = since_save;
    let untouched = |d: u32, k: (i32, i32)| -> Option<Named> {
        if shared || kept_changed.contains(&d) || touched.contains(&(d, k)) {
            return None;
        }
        let (f, hash) = cache.get(&(d, k))?;
        known(d, k, *f, hash)
    };
    // (a drawing put on disk whose file can't be read now: the save stops, rather than
    // write the project without it over the one that has it)
    let lost = std::sync::atomic::AtomicU32::new(0);
    let tiles: Vec<Named> = super::super::frames::store::pool().install(|| {
        jobs.par_iter()
            .filter_map(|&(d, (x, y), at)| {
                let mut px = vec![0u8; TILE * TILE * bpp];
                // (8-bit bytes as a 16-bit project's when it is one)
                let at_depth = |b: Vec<u8>| if deep { ppstudio::rgba8_to_16(&b) } else { b };
                // (a decoded tile at the project's depth)
                let encode = |t: &brush::DecodedTile, px: &mut [u8]| {
                    if deep {
                        brush::encode_tile16(t, px);
                    } else {
                        brush::encode_tile(t, px);
                    }
                };
                // (a tile as it came from someone, drawing together: its bytes exactly)
                let mut as_came = false;
                let mut fp = None;
                match at {
                    None => {
                        if let Some(t) = store.exact.get(&d).and_then(|m| m.get(&(x, y)))
                            && let Some(b) = super::super::frames::store::file_rgba(t)
                        {
                            px = at_depth(b);
                            as_came = true;
                        } else {
                            if let Some(n) = untouched(d, (x, y)) {
                                return Some(n);
                            }
                            fp = painter.tile_fingerprint(d, (x, y)).filter(|_| !shared);
                            if let Some(n) = reuse(d, (x, y), fp) {
                                return Some(n);
                            }
                            let got = if deep {
                                painter.drawing_tile_rgba16(d, (x, y), &mut px)
                            } else {
                                painter.drawing_tile_rgba(d, (x, y), &mut px)
                            };
                            if !got {
                                return None;
                            }
                        }
                    }
                    Some(i) => match store.drawings.get(&d).map(|k| &**k) {
                        Some(Kept::Raw(t)) => {
                            // (its stored bytes fingerprinted: marked apart from the
                            // painter's own tiles')
                            let bytes = &t.get(i)?.1;
                            fp = (!shared).then(|| brush::fingerprint_bytes(bytes) ^ 1);
                            if let Some(n) = reuse(d, (x, y), fp) {
                                return Some(n);
                            }
                            let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(
                                &t.get(i)?.1,
                                brush::DecodedTile::BYTES,
                            )
                            .ok()?;
                            encode(&brush::DecodedTile::from_bytes(&raw)?, &mut px);
                        }
                        Some(Kept::Wire(t)) => {
                            px = at_depth(super::super::frames::store::file_rgba(&t.get(i)?.1)?);
                            as_came = true;
                        }
                        // (a file's tile at the other depth: made this one's)
                        Some(Kept::File(refs)) => {
                            let (_, _, hash) = refs.get(i)?;
                            match super::super::frames::store::file_tile(store.file.get(hash)?) {
                                Some(t) => encode(&t, &mut px),
                                None => return None,
                            }
                        }
                        Some(Kept::Disk(dt)) => {
                            let Some(bytes) = dt.read(i) else {
                                lost.store(d, std::sync::atomic::Ordering::Relaxed);
                                return None;
                            };
                            fp = (!shared).then(|| brush::fingerprint_bytes(&bytes) ^ 1);
                            if let Some(n) = reuse(d, (x, y), fp) {
                                return Some(n);
                            }
                            let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(
                                &bytes,
                                brush::DecodedTile::BYTES,
                            )
                            .ok()?;
                            encode(&brush::DecodedTile::from_bytes(&raw)?, &mut px);
                        }
                        _ => return None,
                    },
                }
                // (paint past the canvas's edge isn't part of the picture: as the file cuts
                // tiles from a whole canvas)
                let (x0, y0) = (x.max(0) as usize * TILE, y.max(0) as usize * TILE);
                let (wn, hn) = (
                    (w as usize).saturating_sub(x0).min(TILE),
                    (h as usize).saturating_sub(y0).min(TILE),
                );
                if !as_came && !shared && (wn < TILE || hn < TILE) {
                    for row in 0..TILE {
                        let from = if row < hn { wn } else { 0 };
                        px[(row * TILE + from) * bpp..(row + 1) * TILE * bpp].fill(0);
                    }
                }
                // (nothing in it: every pixel's alpha none)
                let clear = |p: &[u8]| {
                    if deep {
                        p[6] == 0 && p[7] == 0
                    } else {
                        p[3] == 0
                    }
                };
                if px.chunks(bpp).all(clear) {
                    return None;
                }
                let mut hash = ppstudio::tile_hash(&px);
                let mut known = source.is_some_and(|o| o.has_tile(&hash));
                // (unchanged since it was read: the file's own bytes for it)
                if !known
                    && same_depth
                    && let Some(orig) = origin.get(&(d, (x, y)))
                    && source.is_some_and(|o| o.has_tile(orig))
                    && let Some(file) = store.file_px(orig)
                    && let Some(t) = super::super::frames::store::decode_px(&file)
                {
                    let mut back = vec![0u8; TILE * TILE * bpp];
                    encode(&t, &mut back);
                    if back == px {
                        hash = (*orig).clone();
                        known = true;
                    }
                }
                Some((d, (x, y), hash, (!known).then_some(px), fp))
            })
            .collect()
    });
    let lost = lost.into_inner();
    if lost != 0 {
        return Err(format!(
            "drawing {lost}, put on disk past the memory for frames, couldn't be read back \
             (its file in the frames folder is gone)"
        ));
    }
    times.tiles = tiles.len();
    // (for the next save: the tiles read this time; those reused are there already. One
    // gone since is never asked for: a tile back where it was was changed, and drawing ids
    // aren't used again. Pruned when it outgrows the drawings.)
    let mut reused = 0;
    let cache = &mut doc.tile_hashes.1;
    if cache.len() > 2 * tiles.len() + 1024 {
        cache.clear();
        doc.tile_px.clear();
    }
    for (d, k, hash, _, f) in &tiles {
        let Some(f) = f else { continue };
        match cache.get(&(*d, *k)) {
            Some((cf, h)) if cf == f && h == hash => reused += 1,
            _ => {
                cache.insert((*d, *k), (*f, hash.clone()));
                // (bytes made ready for what the tile was are no use now)
                doc.tile_px.remove(&(*d, *k));
            }
        }
    }
    times.reused = reused;
    let mut refs: HashMap<u32, Vec<TileRef>> = kept_refs;
    for (d, (x, y), hash, px, _) in tiles {
        if let Some(px) = px
            && !p.tiles.contains_key(&hash)
        {
            times.new_tiles += 1;
            p.tiles.insert(hash.clone(), px);
        }
        refs.entry(d).or_default().push(TileRef {
            x: x as u32,
            y: y as u32,
            hash,
        });
    }
    for (d, layer) in &drawings {
        let mut tiles = refs.remove(d).unwrap_or_default();
        tiles.sort_by_key(|r| (r.y, r.x));
        let name = name_of(*d);
        let mask = masks.get(&fid(*layer)).cloned().flatten();
        m.drawings.insert(name, Drawing { tiles, mask });
    }
    times.tiles_ms = t0.elapsed().as_secs_f64() * 1e3;
    // each file layer's drawings, in every cut (and its mouth chart)
    let mut on_layer: HashMap<u32, HashSet<String>> = HashMap::new();
    for c in scenes.iter().flat_map(|sc| &sc.cuts) {
        for (l, t) in &c.tracks {
            on_layer
                .entry(*l)
                .or_default()
                .extend(t.iter().filter_map(|x| x.drawing.clone()));
        }
    }
    for c in &m.timeline.mouth_charts {
        on_layer
            .entry(c.layer)
            .or_default()
            .extend(c.shapes.values().cloned());
    }
    // drawings kept as the file had them get their layer's mask as it is now
    for (l, names) in &on_layer {
        let Some(mask) = masks.get(l) else {
            continue;
        };
        for n in names {
            if !ours.contains(n)
                && let Some(d) = m.drawings.get_mut(n)
            {
                d.mask = mask.clone();
            }
        }
    }
    // editable strokes the pixels no longer follow (see [`stale_lines`]): drawings changed
    // since they were read, and new ones with paint
    let mut changed: HashSet<String> = drawings
        .iter()
        .filter_map(|(d, _)| {
            let name = name_of(*d);
            let now = &m.drawings.get(&name)?.tiles;
            let Some(was) = store.origin.get(d) else {
                return (!now.is_empty()).then_some(name);
            };
            let was: HashSet<(u32, u32, &str)> = was
                .iter()
                .filter(|(x, y, _)| on(*x, *y))
                .map(|(x, y, h)| (*x as u32, *y as u32, h.as_str()))
                .collect();
            let now: HashSet<(u32, u32, &str)> =
                now.iter().map(|r| (r.x, r.y, r.hash.as_str())).collect();
            (was != now).then_some(name)
        })
        .collect();
    // ...but a line layer's drawing changed only by line strokes painted here stays a line
    // drawing: its line data is the file's and those strokes after it
    for (d, layer) in &drawings {
        let name = name_of(*d);
        let added = e.lines.done(*d);
        let line_layer = e
            .painter
            .layers()
            .iter()
            .any(|l| l.id == *layer && l.props.lines);
        // (a plain layer's drawing with editable strokes no other paint landed on: its strokes
        // and the pixels under them, as the painter keeps them)
        let plain = !line_layer && e.lines.plain.contains(d) && !e.lines.tainted.contains(d);
        // (a drawing whose strokes were edited here: its whole list, as it is now)
        let edited = e.lines.store.get(d).cloned();
        if !changed.contains(&name)
            || (added.is_empty() && edited.is_none())
            || !(line_layer || plain)
        {
            continue;
        }
        let from_file = store.origin.contains_key(d);
        if let Some(list) = edited.as_ref().filter(|_| line_layer) {
            changed.remove(&name);
            p.lines
                .insert(name, super::super::lines::encode(list, None));
            continue;
        }
        // (a plain layer's drawing whose strokes were edited here, moved or some become
        // plain pixels: its list as it is now over the pixels kept under it; none left: its
        // pixels alone)
        if let Some(list) = edited.filter(|_| plain) {
            if list.is_empty() {
                continue;
            }
            changed.remove(&name);
            let base = e.painter.base_packed(*d);
            p.lines
                .insert(name, super::super::lines::encode(&list, Some(&base)));
            continue;
        }
        let old: Vec<u8> = match doc.source.as_mut() {
            Some(src) if from_file && src.has(&format!("lines/{name}")) => {
                match src.entry(&format!("lines/{name}"), ppstudio::LINES_MAX) {
                    Ok(b) => b,
                    Err(_) => continue,
                }
            }
            _ => Vec::new(),
        };
        let mut strokes = if old.is_empty() {
            Vec::new()
        } else {
            match super::super::lines::split(&old) {
                Some((v, _)) => v,
                None => continue,
            }
        };
        if !from_file && !old.is_empty() {
            continue;
        }
        strokes.extend(added.iter().map(|s| (*s).clone()));
        if plain {
            changed.remove(&name);
            let base = e.painter.base_packed(*d);
            p.lines
                .insert(name, super::super::lines::encode(&strokes, Some(&base)));
            continue;
        }
        // (drawn again here where it can be: it must make what the drawing shows)
        let refs: Vec<&krayumi_together::lines::LineStroke> = strokes.iter().collect();
        let px = if e.painter.has_drawing(*d) {
            e.painter.drawing_rgba(*d)
        } else {
            // (put away: from the store's copy)
            let mut px = vec![0u8; (w * h) as usize * 4];
            let mut t = vec![0u8; TILE * TILE * 4];
            for ((tx, ty), dt) in store.decode(*d).unwrap_or_default() {
                brush::encode_tile(&dt, &mut t);
                for row in 0..TILE {
                    let y = ty as usize * TILE + row;
                    let x0 = tx as usize * TILE;
                    if tx < 0 || ty < 0 || y >= h as usize || x0 >= w as usize {
                        continue;
                    }
                    let n = TILE.min(w as usize - x0);
                    let dst = (y * w as usize + x0) * 4;
                    px[dst..dst + n * 4].copy_from_slice(&t[row * TILE * 4..(row * TILE + n) * 4]);
                }
            }
            px
        };
        match super::super::lines::replays(&refs, &px, w, h) {
            Some(true) => {}
            // (strokes this app can't draw: from the file, trusted; its own always can be)
            None if from_file => {}
            _ => continue,
        }
        changed.remove(&name);
        p.lines
            .insert(name, super::super::lines::encode(&strokes, None));
    }
    p.lines_left_out = stale_lines(&mut m.layers, &on_layer, &changed);
    // a line layer converted to pixels: its drawings' line data goes (its pixels are the
    // drawings now, not its strokes drawn again)
    for l in &m.layers {
        let was_lines = base.layers.iter().any(|b| b.id == l.id && b.lines);
        if was_lines && !l.lines {
            p.lines_left_out
                .extend(on_layer.get(&l.id).into_iter().flatten().cloned());
        }
    }
    // the mask tiles kept must be written too: copied from the old file
    m.timeline
        .drawing_kinds
        .retain(|d, _| keep.contains(d) && !ours.contains(d));
    m.timeline.drawing_kinds.extend(kinds);
    m.timeline
        .drawing_kinds
        .retain(|d, _| m.drawings.contains_key(d));
    for c in &mut m.timeline.mouth_charts {
        c.shapes.retain(|_, d| m.drawings.contains_key(d));
    }
    m.timeline.frames = ppstudio::Timeline::flatten(&scenes, &m.timeline.static_layers);
    if m.timeline.frames.is_empty() {
        m.timeline.frames = vec![Default::default()];
    }
    m.timeline.scenes = scenes;
    // sound files added here go in the file (those of clips still there)
    for sc in &m.timeline.scenes {
        for a in &sc.audio {
            if let Some(b) = e.sound.added.get(&a.file) {
                p.audio.insert(a.file.clone(), b.to_vec());
            }
        }
    }

    // ---- the fonts imported that texts use (kept as files: it opens the same elsewhere;
    // those the file had stay with it) ----
    let used: std::collections::HashSet<String> = e
        .painter
        .layers()
        .iter()
        .filter_map(|l| super::super::tools::text::parse_text(&l.props.text))
        .map(|t| t.font)
        .collect();
    for (family, file, bytes) in &e.tools.fonts {
        if used.contains(family) && !m.fonts.iter().any(|f| f.file == *file) {
            m.fonts.push(ppstudio::FontFile {
                family: family.clone(),
                file: file.clone(),
            });
            p.fonts.insert(file.clone(), bytes.clone());
        }
    }

    // ---- the reference pictures, in their order (each file kept as imported) ----
    m.references = s
        .tooling
        .refs
        .pics
        .iter()
        .map(|r| ppstudio::RefFile {
            name: r.name.clone(),
            file: r.file.clone(),
        })
        .collect();
    for r in &s.tooling.refs.pics {
        p.references.insert(r.file.clone(), r.bytes.to_vec());
    }

    // ---- the 3D model painted on (kept as OBJ), and how it's seen ----
    m.models = s
        .paint3d
        .source
        .iter()
        .map(|r| ppstudio::ModelFile {
            name: r.name.clone(),
            file: r.file.clone(),
        })
        .collect();
    if let Some(r) = &s.paint3d.source {
        p.models.insert(r.file.clone(), r.bytes.to_vec());
    }

    // ---- the palettes (the native app's default one alone, unchanged, isn't written) ----
    let mut all = s.palettes.clone();
    if all.is_empty() {
        all.push((s.palette_name.clone(), s.palette.clone()));
    }
    let unchanged_default = all.len() == 1 && all[0] == super::default_palette();
    let pals: Vec<Palette> = all
        .iter()
        .take(crate::shell::palettes::MAX_PALETTES)
        .map(|(name, cs)| Palette {
            name: name.chars().take(40).collect(),
            colours: cs
                .iter()
                .take(crate::shell::palettes::MAX_COLOURS)
                .map(|(n, c)| PaletteColour {
                    name: n.chars().take(40).collect(),
                    hex: colour_hex(*c),
                })
                .collect(),
        })
        .collect();
    if !(unchanged_default && m.timeline.palettes.is_empty()) {
        m.timeline.palettes = pals;
    }

    // ---- what the app keeps for itself (the web app's keys, and the native app's) ----
    let mut extra = match &base.extra {
        serde_json::Value::Object(o) => o.clone(),
        _ => serde_json::Map::new(),
    };
    use serde_json::json;
    extra.insert("scene".into(), json!(doc.scene));
    extra.insert("cut".into(), json!(doc.cut));
    extra.insert("frame".into(), json!(s.frame));
    extra.insert("color".into(), json!(colour_hex(s.colour)));
    extra.insert("brushId".into(), json!(s.brush_id));
    extra.insert("size".into(), json!(s.brush_scale));
    extra.insert(
        "opacity".into(),
        json!(super::super::tools::stroke_opacity(s)),
    );
    let status: serde_json::Map<String, serde_json::Value> = s
        .sheet
        .status
        .iter()
        .filter(|(d, _)| ours.contains(&name_of(**d)))
        .map(|(d, st)| (name_of(*d), json!(status_name(*st))))
        .collect();
    // (empty ones aren't added: only a file that had them keeps them, emptied)
    if !status.is_empty() || extra.contains_key("colourStatus") {
        extra.insert("colourStatus".into(), serde_json::Value::Object(status));
    }
    match s.sheet.loop_range {
        Some((a, b)) => extra.insert("loop".into(), json!([a, b])),
        None => extra.remove("loop"),
    };
    // layer comps, by the file's layer ids
    if s.comps.is_empty() {
        extra.remove("layerComps");
    } else {
        extra.insert(
            "layerComps".into(),
            crate::shell::engine::comps::to_json(&s.comps, fid),
        );
    }
    // the 3D view
    if s.paint3d.source.is_none() {
        extra.remove("paint3d");
    } else {
        extra.insert(
            "paint3d".into(),
            crate::shell::engine::paint3d::to_json(&s.paint3d),
        );
    }
    // the moodboard
    if s.board.items.is_empty() {
        extra.remove("moodboard");
    } else {
        extra.insert(
            "moodboard".into(),
            crate::shell::moodboard_ui::to_json(&s.board),
        );
    }
    // artboards
    if s.artboards.is_empty() {
        extra.remove("artboards");
    } else {
        extra.insert(
            "artboards".into(),
            crate::shell::engine::artboards::to_json(&s.artboards),
        );
    }
    // the colour mixer pad, if it's kept with the project
    match crate::shell::mixer_ui::to_json(&s.mixer) {
        Some(m) => extra.insert("mixer".into(), m),
        None => extra.remove("mixer"),
    };
    // guide sets kept with the project
    if s.guide_sets.is_empty() {
        extra.remove("guideSets");
    } else {
        extra.insert(
            "guideSets".into(),
            crate::shell::engine::guide_sets::to_json(&s.guide_sets),
        );
    }
    // selections kept with the project
    if s.selections.is_empty() {
        extra.remove("selections");
    } else {
        extra.insert(
            "selections".into(),
            crate::shell::engine::saved_sel::to_json(&s.selections),
        );
    }
    // the guides, as the current app keeps them with the project; the layers with drawing
    // assist (by the file's ids; none: left out, as the current app leaves them)
    if let Ok(g) = serde_json::to_value(&s.tooling.guides) {
        extra.insert("guides".into(), g);
    }
    let assisted: Vec<u32> = s
        .tooling
        .assist
        .iter()
        .map(|p| fid(*p))
        .filter(|f| *f != 0 && here.contains(f))
        .collect();
    if assisted.is_empty() {
        extra.remove("assistLayers");
    } else {
        extra.insert("assistLayers".into(), json!(assisted));
    }
    if !s.notes.is_empty() || extra.contains_key("notes") {
        extra.insert("notes".into(), super::notes_json(&s.notes));
    }
    m.extra = serde_json::Value::Object(extra);

    p.manifest = m;
    // the stroke log, timelapse, sounds… stay in the old file: copied from it
    if doc.source.is_some() {
        p.strokes.clear();
    }
    // (made into a PNG by whoever writes the file)
    p.thumbnail = None;
    Ok((p, times))
}

/// Tiles of new paint whose bytes are kept made ready at most (128 MB).
const READY_MOST: usize = 8192;

/// While the window rests: up to `most` of the tiles changed since the last save made out as
/// the save will make them out (the same steps as `project`'s), so the next save's part on
/// the window's thread is only what changed after. A tile settles when it's as the cache
/// says (its fingerprint), or when its name, worked out now, is in the file the save copies
/// from; one the file hasn't stays for the save to read (`unsettled`, until the next edit).
/// Whether there's more to do.
pub fn settle_tiles(e: &mut Engine, s: &State, most: usize) -> bool {
    // (a 16-bit project's tiles aren't made ready ahead: its save reads them)
    if e.files.doc.deep {
        return false;
    }
    use super::super::frames::store;
    let (w, h) = (e.painter.width(), e.painter.height());
    if !e.together.view.ids.is_empty() {
        return false;
    }
    let edits = e.painter.edits();
    if e.files.unsettled.0 != edits {
        e.files.unsettled = (edits, HashSet::new());
    }
    let doc_id = s.doc_id;
    let has_source = e.files.doc.source.is_some()
        || e.files
            .recovery_source
            .as_ref()
            .is_some_and(|(id, _)| *id == doc_id);
    if !has_source {
        return false;
    }
    if e.files.doc.tile_hashes.0 != (w, h) {
        e.files.doc.tile_hashes = ((w, h), HashMap::new());
    }
    let keys = e.painter.since_save_some(most, &e.files.unsettled.1);
    if keys.is_empty() {
        return false;
    }
    let source = match &e.files.doc.source {
        Some(o) => o,
        None => match &e.files.recovery_source {
            Some((_, k)) => &k.0,
            None => return false,
        },
    };
    let (cols, rows) = (w.div_ceil(64) as i32, h.div_ceil(64) as i32);
    let painter = &e.painter;
    let st = &e.frames.store;
    let cache = &e.files.doc.tile_hashes.1;
    // (each tile: settled or not, and what the cache learns)
    type Out = (
        (u32, (i32, i32)),
        bool,
        Option<(u128, String)>,
        Option<Vec<u8>>,
    );
    let out: Vec<Out> = store::pool().install(|| {
        keys.par_iter()
            .map(|&(d, (x, y))| {
                let k = (d, (x, y));
                // (past the canvas, or not the painter's: nothing a save reads)
                if x < 0 || y < 0 || x >= cols || y >= rows {
                    return (k, true, None, None);
                }
                if st.exact.get(&d).is_some_and(|m| m.contains_key(&(x, y))) {
                    return (k, false, None, None);
                }
                let Some(fp) = painter.tile_fingerprint(d, (x, y)) else {
                    return (k, true, None, None);
                };
                if cache.get(&k).is_some_and(|(f, _)| *f == fp) {
                    return (k, true, None, None);
                }
                let mut px = vec![0u8; TILE * TILE * 4];
                if !painter.drawing_tile_rgba(d, (x, y), &mut px) {
                    return (k, true, None, None);
                }
                let (x0, y0) = (x as usize * TILE, y as usize * TILE);
                let (wn, hn) = (
                    (w as usize).saturating_sub(x0).min(TILE),
                    (h as usize).saturating_sub(y0).min(TILE),
                );
                if wn < TILE || hn < TILE {
                    for row in 0..TILE {
                        let from = if row < hn { wn } else { 0 };
                        px[(row * TILE + from) * 4..(row + 1) * TILE * 4].fill(0);
                    }
                }
                if px.chunks(4).all(|p| p[3] == 0) {
                    return (k, true, None, None);
                }
                let hash = ppstudio::tile_hash(&px);
                if source.has_tile(&hash) {
                    return (k, true, Some((fp, hash)), None);
                }
                // (unchanged since it was read: the file's own bytes for it)
                let orig = st
                    .origin
                    .get(&d)
                    .and_then(|r| r.iter().find(|(a, b, _)| (*a, *b) == (x, y)))
                    .map(|(_, _, h)| h);
                if let Some(orig) = orig
                    && source.has_tile(orig)
                    && let Some(file) = st.file_rgba(orig)
                    && let Some(t) = brush::decode_tile(&file)
                {
                    let mut back = vec![0u8; TILE * TILE * 4];
                    brush::encode_tile(&t, &mut back);
                    if back == px {
                        return (k, true, Some((fp, orig.clone())), None);
                    }
                }
                // (new paint: its bytes made ready for the save)
                (k, true, Some((fp, hash)), Some(px))
            })
            .collect()
    });
    let mut settled = Vec::new();
    for (k, mut ok, learnt, px) in out {
        match px {
            // (bytes kept up to a point: past it, the save reads the tile)
            Some(px) if e.files.doc.tile_px.len() < READY_MOST => {
                e.files.doc.tile_px.insert(k, px);
            }
            Some(_) => ok = false,
            // (the file has it now: bytes made ready before are no use)
            None if learnt.is_some() => {
                e.files.doc.tile_px.remove(&k);
            }
            None => {}
        }
        if let Some(v) = learnt.filter(|_| ok) {
            e.files.doc.tile_hashes.1.insert(k, v);
        }
        if ok {
            settled.push(k);
        } else {
            e.files.unsettled.1.insert(k);
        }
    }
    e.painter.since_save_settled(&settled);
    true
}
