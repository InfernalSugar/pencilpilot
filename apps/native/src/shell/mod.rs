//! The app's shell: header, tool column, the canvas in its card, the side panel and the
//! bottom strip, laid out as the design's FullApp artboards, in a window or off-screen.
//!
//! Each piece lives in its own file and has one job: draw itself in its region from the
//! [`State`], change the state, and push [`crate::state::Action`]s.

pub mod actions_ui;
pub mod adjust_ui;
pub mod align_ui;
pub mod artboards_ui;
pub mod brushes_ui;
pub mod bug_ui;
pub mod canvas;
pub mod colorize_ui;
pub mod compose_ui;
pub mod comps_ui;
pub mod creator;
pub mod demo;
pub mod dialog;
pub mod dialogs;
pub mod engine;
pub mod export_ui;
pub mod fill_ui;
pub mod film_ui;
pub mod gamut;
pub mod gamut_ui;
pub mod guide;
pub mod header;
pub mod help;
pub mod help_ui;
pub mod history_ui;
pub mod home;
pub mod kit;
pub mod layout;
pub mod lipsync_ui;
pub mod moodboard_ui;
pub mod motion_ui;
pub mod navigator_ui;
pub mod notes_ui;
pub mod paint3d_ui;
pub mod palettes;
pub mod panel;
pub mod path_preview;
pub mod pentest_ui;
pub mod player_ui;
pub mod refine_ui;
pub mod refs;
pub mod ring;
pub mod scenes_ui;
#[cfg(test)]
mod screens_tests;
pub mod shape_ui;
pub mod shift_ui;
pub mod shortcuts;
pub mod spotlight;
pub mod strips;
pub mod stroke_ui;
pub mod style_ui;
pub mod tabs_ui;
pub mod together_ui;
pub mod tools;
pub mod touch;
pub mod tour;
pub mod update_ui;
pub mod view;
pub mod views_ui;
pub mod workspaces;

use krayumi_gpu::{Canvas, Compositor, FrameImage, Gpu, Renderer2d};
use krayumi_ui::ui::{Frame, Rect, Ui};

use crate::shell::engine::files;
use crate::state::State;

/// The panel's and the timeline's edges (towards the canvas): a drag there resizes them (the
/// current app's), within [`crate::settings::DOCK_WIDTHS`] and `BOTTOM_HEIGHTS`.
fn edges(f: &mut Frame, r: &layout::Regions, s: &mut State) {
    use crate::settings::{BOTTOM_HEIGHTS, DOCK_WIDTHS};
    use krayumi_ui::ui::id;
    let t = f.theme();
    let p = f.pointer();
    let left = s.settings.left_handed;
    let mut zones = Vec::new();
    if r.panel.w > 0.0 {
        // (the gap between the canvas and the panel)
        let x = if left {
            r.panel.right()
        } else {
            r.panel.x - layout::GAP
        };
        zones.push((0u8, Rect::new(x, r.panel.y, layout::GAP, r.panel.h)));
    }
    if r.strip.h > 0.0 && s.workspace.has_timeline() {
        zones.push((
            1u8,
            Rect::new(r.strip.x, r.strip.y - layout::GAP, r.strip.w, layout::GAP),
        ));
    }
    for (what, z) in zones {
        let res = f.interact(id(&format!("shell/edge/{what}")), z);
        let l = &mut s.settings.layout;
        if res.held && p.down {
            let (from, size) = *s.panel.edge.get_or_insert(if what == 0 {
                (p.x, l.dock_width as f32)
            } else {
                (
                    p.y,
                    if l.bottom_height > 0 {
                        l.bottom_height as f32
                    } else {
                        r.strip.h
                    },
                )
            });
            if what == 0 {
                let d = if left { p.x - from } else { from - p.x };
                l.dock_width = (size + d)
                    .round()
                    .clamp(DOCK_WIDTHS.0 as f32, DOCK_WIDTHS.1 as f32)
                    as u32;
            } else {
                l.bottom_height = (size + from - p.y)
                    .round()
                    .clamp(BOTTOM_HEIGHTS.0 as f32, BOTTOM_HEIGHTS.1 as f32)
                    as u32;
            }
        } else if res.hovered || res.held {
            s.panel.edge = None;
        }
        if res.hovered || res.held {
            // a grip in the gap
            let g = if what == 0 {
                Rect::new(z.x + z.w / 2.0 - 2.0, z.y + z.h / 2.0 - 24.0, 4.0, 48.0)
            } else {
                Rect::new(z.x + z.w / 2.0 - 24.0, z.y + z.h / 2.0 - 2.0, 48.0, 4.0)
            };
            f.put(
                krayumi_gpu::Quad::rect(g.x, g.y, g.w, g.h, krayumi_ui::theme::alpha(t.ink, 0.35))
                    .radius(2.0),
            );
            f.tooltip(
                id(&format!("shell/edge/{what}")),
                if what == 0 {
                    "Drag to make the panel wider or narrower"
                } else {
                    "Drag to make the timeline taller or shorter"
                },
                z,
            );
        }
    }
    if !p.down {
        s.panel.edge = None;
    }
}

/// One pass of the whole shell. Returns the quad index the canvas goes in front of, and the
/// canvas's rectangle (logical pixels) inside its card.
pub fn build(f: &mut Frame, s: &mut State, width: f32, height: f32) -> (usize, Rect) {
    let win = Rect::new(0.0, 0.0, width, height);
    s.canvas_ui.clear();
    if s.home.shown {
        // the start page instead of the studio (the project stays open behind it); the
        // tabs over it once two are open
        tabs_ui::keys(f, s);
        let page = tabs_ui::strip(f, win.inset(8.0), s);
        let page = if page == win.inset(8.0) {
            win
        } else {
            Rect::new(0.0, page.y - 8.0, width, height - page.y + 8.0)
        };
        home::build(f, page, s);
        tabs_ui::confirm(f, win, s);
        dialogs::build(f, win, s);
        // (the first time: the tour offered over the start page)
        tour::build(f, win, s);
        bug_ui::window(f, win, s);
        files::popup::build(f, Rect::new(0.0, 0.0, width, width * 0.6), s);
        update_ui::card(f, win, s);
        return (f.mark(), Rect::default());
    }
    // the workspace in use: its layout, tab and tools
    workspaces::sync(s);
    let r = layout::regions_with(
        width,
        height,
        s.workspace,
        s.settings.left_handed,
        &s.settings.layout,
    );
    guide::keys(f, s);
    header::build(f, r.header, s);
    if let Some(tr) = r.tools {
        tools::build(f, tr, s);
    }
    // (where a pen on the reference draws: the viewer says, if it shows this pass)
    s.tooling.refs.pen_area = None;
    #[cfg(test)]
    s.panel.hits.retain(|(n, _)| !n.starts_with("refs/side/"));
    s.tooling.refs.showing = false;
    refs::alt_r(f, s);
    // the reference beside the canvas takes part of its area
    let whole_canvas = r.canvas;
    let (canvas_area, side) = refs::split_canvas(r.canvas, s);
    let r = layout::Regions {
        canvas: canvas_area,
        ..r
    };
    if let Some(sr) = side {
        refs::side(f, sr, whole_canvas, s);
    }
    // the projects open in tabs: their strip over the canvas, once two are open
    tabs_ui::keys(f, s);
    let tabbed = tabs_ui::strip(f, r.canvas, s);
    let r = layout::Regions {
        canvas: tabbed,
        ..r
    };
    // View › New view: the view worked in is the canvas card from here on
    let whole_card = r.canvas;
    let (worked, second) = views_ui::cards(f, r.canvas, s);
    let r = layout::Regions {
        canvas: worked,
        ..r
    };
    if let Some(r2) = second {
        views_ui::other(f, r2, s);
    }
    // the canvas's card; the drawing goes in front of it, the rest in front of the drawing
    let canvas = canvas::card(f, r.canvas, s);
    if std::mem::take(&mut s.home.fit_view) {
        // (back from the start page: the project fills its card)
        s.view.reset(canvas);
    }
    let mark = f.mark();
    // (where a swatch dragged from the panel lands)
    s.panel.canvas = r.canvas;
    // (the Adjust panel's keys before the canvas tools': Escape puts the adjustment back)
    adjust_ui::keys(f, s);
    canvas::overlays(f, r.canvas, s);
    shift_ui::build(f, r.canvas, s);
    adjust_ui::build(f, r.canvas, s);
    actions_ui::build(f, r.canvas, s);
    motion_ui::build(f, r.canvas, s);
    comps_ui::build(f, r.canvas, s);
    artboards_ui::build(f, r.canvas, s);
    navigator_ui::build(f, r.canvas, s);
    views_ui::window(f, whole_card, s);
    moodboard_ui::build(f, r.canvas, s);
    notes_ui::window(f, r.canvas, s);
    paint3d_ui::build(f, r.canvas, s);
    colorize_ui::build(f, r.canvas, s);
    together_ui::canvas(f, r.canvas, s);
    if r.panel.w > 0.0 {
        panel::build(f, r.panel, s);
    }
    if r.strip.h > 0.0 {
        strips::build(f, r.strip, s);
    }
    // (the regions by name, for Help's Show me)
    f.name_rect("region/canvas", r.canvas);
    f.name_rect("region/panel", r.panel);
    f.name_rect("region/strip", r.strip);
    edges(f, &r, s);
    refs::float_window(f, win, s);
    export_ui::build(f, s);
    lipsync_ui::build(f, win, s);
    film_ui::build(f, win, s);
    together_ui::build(f, s);
    tabs_ui::confirm(f, win, s);
    dialogs::build(f, win, s);
    bug_ui::window(f, win, s);
    update_ui::card(f, win, s);
    // guide mode, then Help's Show me: over everything
    guide::build(f, win, s);
    spotlight::build(f, win, s);
    tour::build(f, win, s);
    (mark, canvas)
}

/// The state for one of the app's own windows, by name (`--render home`, `new`,
/// `settings`, `about`, `licences`), as a screenshot shows it: the start page with what it
/// lists (the folders `KRAYUMI_HOME` names, for screenshots), or the studio on the
/// demo project with the window up. None for any other name.
pub fn screen_state(name: &str) -> Option<State> {
    let settings = crate::settings::load();
    let mut s = match name {
        "home" => State::start(settings),
        "new" | "settings" | "about" | "licences" | "settings-pen" | "settings-brushes"
        | "update" | "adjust" | "palettes" | "colour-flow" | "guides" | "text" | "film"
        | "lipsync" => {
            let mut s = State::demo();
            s.settings = settings;
            s
        }
        n if n.starts_with("brushes") => {
            // the Draw workspace's Brushes tab: a category, a search, Favourites
            let mut s = State::demo();
            s.settings = settings;
            s.workspace = crate::state::Workspace::Draw;
            let p = &mut s.panel.picker;
            match n {
                "brushes-paint" => p.category = "paint".into(),
                "brushes-search" => p.query = "ink".into(),
                "brushes-favourites" => {
                    p.category = "favourites".into();
                    s.settings.favourite_brushes = [
                        "deevad-2b-pencil",
                        "pencilpilot-clean-up-pen",
                        "aotz-040-marker",
                        "deevad-airbrush",
                        "pencilpilot-hair-strands",
                        "aotz-011-oilbrush",
                    ]
                    .map(String::from)
                    .into();
                }
                "brushes" => {}
                _ => return None,
            }
            s
        }
        _ => return None,
    };
    s.home.wait();
    match name {
        "new" => {
            s.dialogs.new_project.show(&s.settings);
            s.dialogs.new_project.custom = true;
        }
        "settings" => s.dialogs.settings.open = true,
        "settings-pen" | "settings-brushes" => {
            s.dialogs.settings.open = true;
            s.dialogs.settings.section = if name == "settings-pen" { 1 } else { 2 };
        }
        "about" => s.dialogs.about.open = true,
        // two palettes, the second shown; the Colour workspace's fill settings
        "palettes" | "colour-flow" => {
            crate::shell::palettes::show(&mut s);
            crate::shell::palettes::apply(&mut s, "Palette: new Hero");
            for c in [
                [0.95, 0.8, 0.7, 1.0],
                [0.8, 0.6, 0.5, 1.0],
                [0.2, 0.15, 0.1, 1.0],
            ] {
                s.colour = c;
                crate::shell::palettes::apply(&mut s, "Palette: add");
            }
            if name == "colour-flow" {
                s.workspace = crate::state::Workspace::Colour;
                s.tool = crate::state::Tool::Fill;
                s.actions
                    .push(crate::state::Action::Other("Fill settings".into()));
            }
        }
        // the Film dialog; the Lip-sync dialog (on the demo's line of dialogue)
        "film" => {
            s.film = Some(crate::shell::engine::film::FilmUi {
                kind: 1,
                format: 0,
                seconds: 15.0,
                speed: 2.0,
                half: false,
                pictures: 128,
                strokes: 42,
                drawn_seconds: 95.0,
                progress: Some((40, 120)),
                note: String::new(),
            });
        }
        "lipsync" => {
            let layer = s.sheet.tracks.first().map_or(1, |t| t.layer);
            s.lipsync = Some(crate::shell::engine::lipsync::LipSyncUi {
                clip: 0,
                layer,
                dialog: "Where did you put the fox?".into(),
                english: true,
                step: 2,
                lead: 0,
                to_end: false,
                progress: None,
                error: String::new(),
                rhubarb: true,
            });
        }
        // the Text settings
        "text" => {
            s.workspace = crate::state::Workspace::Draw;
            // (the tool the Draw workspace comes back to)
            s.tools
                .remember(crate::state::Workspace::Draw, crate::state::Tool::Text);
            s.actions
                .push(crate::state::Action::Other("Text settings".into()));
        }
        // radial symmetry of 8 about a moved centre, a 2-point perspective, thirds
        "guides" => {
            let g = &mut s.tooling.guides;
            g.symmetry.mode = "radial".into();
            g.symmetry.n = 8.0;
            g.symmetry.c = [700.0, 400.0];
            g.composition.preset = "thirds".into();
            s.tooling.guides_for = (1920, 1080);
        }
        // the Adjust panel, on Curves
        "adjust" => {
            s.adjust = Some(crate::shell::engine::adjust::AdjustUi {
                kind: 1,
                curves: [
                    vec![(0.0, 0.0), (0.3, 0.2), (0.7, 0.85), (1.0, 1.0)],
                    vec![(0.0, 0.0), (1.0, 1.0)],
                    vec![(0.0, 0.0), (1.0, 1.0)],
                    vec![(0.0, 0.0), (1.0, 1.0)],
                ],
                ..Default::default()
            });
        }
        // the update's corner card, a new version offered
        "update" => {
            s.update.can_install = true;
            s.update.notes = true;
            s.update.now = crate::update::Stage::Offered(crate::update::Offer {
                version: "0.9.0-beta.2".into(),
                notes: "Faster heavy brushes. The timeline's frame tools.".into(),
                package: Some(crate::update::Package {
                    signature: String::new(),
                    url: String::new(),
                }),
            });
        }
        "licences" => {
            s.dialogs.about.open = true;
            s.dialogs.about.licences = true;
        }
        _ => {}
    }
    Some(s)
}

/// The shell drawn off-screen at `width` × `height` (logical) and `scale`, as PNG: for
/// screenshots and checks, with no window anywhere.
pub fn render_png(
    s: &mut State,
    width: u32,
    height: u32,
    scale: f32,
    out: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let gpu = Gpu::new()?;
    let mut r = Renderer2d::new(&gpu)?;
    let mut ui = Ui::new(scale);
    let dark = dark_theme(&s.settings, None);
    krayumi_ui::theme::set_dark(dark);
    ui.theme = krayumi_ui::theme::Theme::of(dark);
    ui.text.wait_for_fonts();
    let (w, h) = (width as f32, height as f32);
    let mut mark = 0;
    let mut canvas_rect = Rect::default();
    let mut e = engine::Engine::new(s.view.doc_w, s.view.doc_h);
    // the engine sets up the layers, drawings and thumbnails on its first tick
    e.tick(s, std::time::Instant::now());
    // (a picture of a screen asks nothing: no recovery offered over it)
    if !s.home.shown {
        s.project.asking = None;
    }
    ui.pass(&mut r, w, h, |f| {
        (mark, canvas_rect) = build(f, s, w, h);
    });
    // settled: what every piece shows after the first pass's changes (and the brushes'
    // pictures, drawn off the thread, once they're in)
    let t0 = std::time::Instant::now();
    loop {
        ui.pass(&mut r, w, h, |f| {
            (mark, canvas_rect) = build(f, s, w, h);
        });
        if !engine::brushes::preview::pending() || t0.elapsed().as_secs() > 60 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    ui.pass(&mut r, w, h, |f| {
        (mark, canvas_rect) = build(f, s, w, h);
    });
    let quads = ui.shown().to_vec();
    let (fw, fh) = ((w * scale).round() as u32, (h * scale).round() as u32);
    let frame = FrameImage::offscreen(&gpu, fw, fh)?;
    // the document, as the engine shows it
    let mut canvas = Canvas::new(&gpu, s.view.doc_w, s.view.doc_h)?;
    canvas.set_p3(!e.space().is_srgb());
    match e.picture(s) {
        Some((rgba, _)) => canvas.upload_all(rgba),
        None => canvas.upload_all(e.painter.rgba()),
    }
    let _ = (mark, canvas_rect);
    r.draw_layered(&gpu, &frame, ui.theme.paper, &quads, Some(&mut canvas))?;
    let px = gpu.read_back(&frame)?;
    let rgba: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], 255])
        .collect();
    save_png(out, &rgba, fw, fh)
}

/// Straight RGBA8 as a PNG file.
fn save_png(path: &str, rgba: &[u8], w: u32, h: u32) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// The shell in a window. With `quit_after`, it closes after that many seconds; with
/// `stats`, it saves how it ran there as JSON (startup to the first frame shown, frames
/// presented): for checks on a headless display.
///
/// Pen and mouse strokes that start on the canvas card paint (with a painting tool, and no
/// menu open); everything else works the interface. A frame is drawn only when the
/// interface or the drawing changed.
/// The pixels being moved, from the engine: where they are (`s.moving`), and their picture on
/// the GPU (made once a lift). Returns whether where they are changed.
fn sync_moving(
    gpu: &Gpu,
    e: &engine::Engine,
    s: &mut State,
    tex: &mut Option<(Canvas, u64)>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let now = e.float.as_ref().map(|f| crate::shell::view::Moving {
        at: f.at,
        w: f.w,
        h: f.h,
        m: f.m,
        shape: f.shape,
    });
    let moved = now != s.moving;
    s.moving = now;
    match (&e.float, &*tex) {
        (Some(f), Some((_, lift))) if *lift == f.lift => {}
        (Some(f), _) => {
            let mut c = Canvas::new(gpu, f.w.max(1), f.h.max(1))?;
            c.set_p3(!e.space().is_srgb());
            c.upload_all(&f.rgba);
            *tex = Some((c, f.lift));
        }
        (None, Some(_)) => *tex = None,
        (None, None) => {}
    }
    Ok(moved)
}

/// The picture a dissolve holds while the whole scene plays, on the GPU (made again when
/// another is held; let go when none is).
fn sync_held(
    gpu: &Gpu,
    s: &State,
    p3: bool,
    tex: &mut Option<(Canvas, u64)>,
) -> Result<(), Box<dyn std::error::Error>> {
    // (a dissolve's held frame; else the second view's own frame)
    let own = views_ui::own_picture(s);
    let held = s
        .cuts
        .fx
        .as_ref()
        .and_then(|fx| fx.held.as_ref().map(|(h, _)| h))
        .or(own.as_ref());
    match held {
        Some(h) if tex.as_ref().is_some_and(|(_, k)| *k == h.key) => {}
        Some(h) => {
            let mut c = Canvas::new(gpu, h.w.max(1), h.h.max(1))?;
            c.set_p3(p3);
            c.upload_all(&h.rgba);
            *tex = Some((c, h.key));
        }
        None if !s.playing => *tex = None,
        None => {}
    }
    Ok(())
}

/// What the update's card (or About) asked, carried out.
fn carry_out_update(s: &mut State, u: &mut crate::update::Updater, ask: update_ui::UpdateAsk) {
    use crate::update::Stage;
    use update_ui::UpdateAsk::*;
    match ask {
        Check => {
            s.update.checked = Some("Looking…".into());
            u.check(&s.settings.skip_version, true);
        }
        Install => {
            let offer = match &s.update.now {
                Stage::Offered(o) => Some(o.clone()),
                Stage::Failed { offer, .. } => offer.clone(),
                _ => None,
            };
            if let Some(o) = offer {
                s.update.now = Stage::Downloading {
                    offer: o.clone(),
                    got: 0,
                    total: None,
                };
                u.install(o);
            }
        }
        Download => {
            // the website's page, in the browser (never in a check)
            if std::env::var_os("KRAYUMI_NO_SYSTEM_WINDOWS").is_none() {
                // (Windows: `start`, through cmd; elsewhere the desktop's opener)
                let _ = if cfg!(windows) {
                    std::process::Command::new("cmd")
                        .args(["/C", "start", "", crate::update::DOWNLOAD_PAGE])
                        .spawn()
                } else {
                    std::process::Command::new("xdg-open")
                        .arg(crate::update::DOWNLOAD_PAGE)
                        .spawn()
                };
            }
            s.update.hidden = true;
        }
        Later => s.update.hidden = true,
        Skip => {
            if let Stage::Offered(o) = &s.update.now {
                s.settings.skip_version = o.version.clone();
            }
            s.update.now = Stage::None;
        }
        Restart => {
            s.update.restarting = true;
            // "Save first?" as quitting asks; the app closes (and the new one starts) once
            // it's answered
            s.actions
                .push(crate::state::Action::File(engine::files::RESTART.into()));
        }
    }
}

/// Carries out what the tabs asked for: a new tab (on the start page, with an engine
/// `fresh` makes), another tab shown, or one closed. The project leaving is kept in
/// `others` at its place; the one showing comes out of it. Returns the engine to use.
fn switch_tab(
    ask: tabs_ui::TabAsk,
    s: &mut State,
    e: engine::Engine,
    others: &mut Vec<Option<(State, engine::Engine)>>,
    serial: &mut u32,
    fresh: impl FnOnce() -> engine::Engine,
) -> engine::Engine {
    use tabs_ui::TabAsk;
    let at = s.tabs.at.min(others.len().saturating_sub(1));
    let shown = |i: usize, others: &Vec<Option<(State, engine::Engine)>>| {
        others.get(i).is_some_and(Option::is_some)
    };
    // (what's copied goes with you)
    let clip = e.tools.clip_copy();
    let (mut ne, place) = match ask {
        TabAsk::New if others.len() < tabs_ui::MAX_TABS => {
            *serial += 1;
            let mut ns = State::start(s.settings.clone());
            // (a range of its own: recovery files and history never mix two tabs')
            ns.doc_id = *serial << 16;
            tabs_ui::carry(s, &mut ns);
            let old = std::mem::replace(s, ns);
            others[at] = Some((old, e));
            others.insert(at + 1, None);
            (fresh(), at + 1)
        }
        TabAsk::Show(i) if i != at && shown(i, others) => {
            let (mut ts, te) = others[i].take().unwrap();
            tabs_ui::carry(s, &mut ts);
            let old = std::mem::replace(s, ts);
            others[at] = Some((old, e));
            (te, i)
        }
        TabAsk::Close(i) if others.len() > 1 && i != at && shown(i, others) => {
            // another tab closed: this one stays
            others.remove(i);
            s.tabs.at = if i < at { at - 1 } else { at };
            return e;
        }
        TabAsk::Close(i) if others.len() > 1 && i == at => {
            // this one closed: the one before it (or the first) shows
            others.remove(at);
            let next = at.saturating_sub(1).min(others.len() - 1);
            let (mut ts, te) = others[next].take().unwrap();
            tabs_ui::carry(s, &mut ts);
            *s = ts;
            drop(e);
            (te, next)
        }
        _ => return e,
    };
    s.tabs.at = place;
    s.tabs.note = None;
    ne.tools.set_clip(clip);
    ne
}

/// A copy of layer `lid` (what it shows now) goes to the project in tab `t`, as a new layer
/// there (made that canvas's size: kept where it is, the rest cut off or clear).
fn send_layer(
    e: &mut engine::Engine,
    s: &mut State,
    others: &mut [Option<(State, engine::Engine)>],
    lid: u32,
    t: usize,
) -> bool {
    let Some(Some((ts, te))) = others.get_mut(t) else {
        return false;
    };
    let (w, h) = (e.painter.width(), e.painter.height());
    let rgba = e.painter.layer_rgba(lid);
    let name = e
        .painter
        .layers()
        .iter()
        .find(|l| l.id == lid)
        .map(|l| l.props.name.clone())
        .unwrap_or_default();
    let (tw, th) = (te.painter.width(), te.painter.height());
    let to = tab_title(ts);
    let ok = rgba.len() == (w * h * 4) as usize
        && engine::frames::take_layer(te, ts, &name, &tabs_ui::fit_to(&rgba, w, h, tw, th)) != 0;
    s.tabs.note = Some(if ok {
        format!("A copy of \u{201c}{name}\u{201d} went to {to}")
    } else {
        format!("Couldn’t copy that layer to {to}")
    });
    ok
}

/// The tabs' names for the strip: each project's name and whether it's saved.
fn tab_names(s: &mut State, others: &[Option<(State, engine::Engine)>]) {
    let names: Vec<tabs_ui::TabName> = others
        .iter()
        .enumerate()
        .map(|(i, o)| match o {
            Some((t, _)) => tabs_ui::TabName {
                name: tab_title(t),
                unsaved: t.project.unsaved,
            },
            None if i == s.tabs.at || others.len() == 1 => tabs_ui::TabName {
                name: tab_title(s),
                unsaved: s.project.unsaved,
            },
            None => tabs_ui::TabName::default(),
        })
        .collect();
    if s.tabs.names != names {
        s.tabs.names = names;
    }
}

fn tab_title(s: &State) -> String {
    if s.home.shown && s.project.path.is_none() && !s.project.unsaved {
        "Start page".into()
    } else {
        s.project.name.clone()
    }
}

/// The layers' compositor on the GPU for a `w` × `h` document (none if the GPU can't make
/// one: the CPU composites then). It may take up to `KRAYUMI_GPU_LAYERS_MB` of GPU memory,
/// its tiles and buffers together (920 MiB if not set: the whole app stays under 1 GiB).
fn compositor(gpu: &Gpu, w: u32, h: u32) -> Option<Compositor> {
    let mb: u64 = std::env::var("KRAYUMI_GPU_LAYERS_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(920);
    match Compositor::new(gpu, w, h, brush::srgb_table(), mb << 20) {
        Ok(c) => Some(c),
        Err(err) => {
            eprintln!("krayumi: layers composited on the CPU ({err})");
            None
        }
    }
}

/// The engine's picture to the GPU: composited there (`comp`) where it can be, otherwise what
/// changed in the painter's picture goes up; or all of it in a new GPU picture when the
/// document's size changed (a project opened, a new one; the view is fitted again). Returns
/// (something went up or is to be composited, the picture was remade).
fn upload_picture(
    gpu: &Gpu,
    e: &mut engine::Engine,
    s: &mut State,
    canvas: &mut Option<Canvas>,
    comp: &mut Option<Compositor>,
    card: Rect,
) -> Result<(bool, bool), Box<dyn std::error::Error>> {
    let Some(c) = canvas else {
        return Ok((false, false));
    };
    // a Display P3 project is shown converted to sRGB (the screen's space)
    let p3 = !e.space().is_srgb();
    let (pw, ph) = (e.painter.width(), e.painter.height());
    if (c.width, c.height) != (pw, ph) {
        (s.view.doc_w, s.view.doc_h) = (pw, ph);
        s.view.reset(card);
        let mut c = Canvas::new(gpu, pw, ph)?;
        c.set_p3(p3);
        *comp = compositor(gpu, pw, ph);
        if let Some(k) = comp.as_mut() {
            k.set_p3_display(p3);
        }
        let on_gpu = matches!(
            comp.as_mut().map(|k| e.picture_gpu(s, gpu, k)),
            Some(engine::frames::gpu::Pic::Gpu(_))
        );
        if !on_gpu {
            e.painter.flush();
            match e.picture(s) {
                // (a whole picture of the new size, or the painter's when nothing's new)
                Some((rgba, _)) if rgba.len() == (pw * ph * 4) as usize => c.upload_all(rgba),
                _ => c.upload_all(e.painter.rgba()),
            }
        }
        *canvas = Some(c);
        s.tooling.refs.picture_changes += 1;
        return Ok((true, true));
    }
    // (the same size, another space: everything shown again)
    if let Some(k) = comp.as_mut() {
        k.set_p3_display(p3);
    }
    // (also with a compositor: it may be composited on the CPU just now)
    if c.set_p3(p3) {
        e.painter.flush();
        c.upload_all(e.painter.rgba());
    }
    let pic = match comp.as_mut() {
        Some(k) => e.picture_gpu(s, gpu, k),
        None => engine::frames::gpu::Pic::Cpu(e.picture(s)),
    };
    let up = match pic {
        engine::frames::gpu::Pic::Gpu(changed) => changed,
        engine::frames::gpu::Pic::Cpu(Some((rgba, [x, y, w, h]))) => {
            c.upload(rgba, x, y, w, h);
            true
        }
        engine::frames::gpu::Pic::Cpu(None) => false,
    };
    // (the reference's "Show drawing" is made again when the picture changed)
    if up {
        s.tooling.refs.picture_changes += 1;
    }
    Ok((up, false))
}

/// For checks: the frame `KRAYUMI_SHOT_FRAME` (90 by default; 0: every frame, the file
/// always the latest) drawn into `img`, saved as the PNG `KRAYUMI_SHOT` names (BGRA read
/// back, made RGBA).
fn shot_frame(gpu: &Gpu, img: &krayumi_gpu::FrameImage, n: &mut u32) {
    let Some(path) = std::env::var_os("KRAYUMI_SHOT") else {
        return;
    };
    *n += 1;
    let want = std::env::var("KRAYUMI_SHOT_FRAME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90u32);
    // (0: every frame, the file always the latest)
    if want != 0 && *n != want {
        return;
    }
    let Ok(mut px) = gpu.read_back(img) else {
        eprintln!("KRAYUMI_SHOT: the frame couldn't be read back");
        return;
    };
    for p in px.chunks_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    let file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("KRAYUMI_SHOT: {e}");
            return;
        }
    };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    match enc.write_header().and_then(|mut w| w.write_image_data(&px)) {
        Ok(()) if want != 0 => eprintln!("KRAYUMI_SHOT: frame {want} saved"),
        Ok(()) => {}
        Err(e) => eprintln!("KRAYUMI_SHOT: {e}"),
    }
}

/// Whether the interface is dark: Settings' theme, or as the system is (`system`: what it
/// says, when known).
pub fn dark_theme(s: &crate::settings::Settings, system: Option<bool>) -> bool {
    match s.theme {
        crate::settings::Theme::Light => false,
        crate::settings::Theme::Dark => true,
        crate::settings::Theme::System => system.unwrap_or(false),
    }
}

/// Settings the interface keeps in its own places: the name others see (the Draw together
/// dialog's field), both ways. (`kept`: the settings as last kept, to tell which side
/// changed.)
pub fn sync_settings(s: &mut State, kept: &crate::settings::Settings) {
    // the file dialogs start in Settings' projects folder
    let dir = s.settings.project_folder.trim();
    dialog::set_folder((!dir.is_empty()).then(|| std::path::PathBuf::from(dir)));
    // the onion skin on or off (O) is kept as the current app keeps it
    s.settings.onion.on = s.onion;
    if s.settings.share_name != kept.share_name {
        s.together.name = s.settings.share_name.clone();
    } else {
        let name = s.together.name.trim();
        if !name.is_empty() && name != s.settings.share_name {
            s.settings.share_name = name.chars().take(40).collect();
        }
    }
}

/// The interface's quads with the brush's outline over them (none: as they are).
fn with_cursor(
    shown: &[krayumi_gpu::Quad],
    cursor: Vec<krayumi_gpu::Quad>,
) -> std::borrow::Cow<'_, [krayumi_gpu::Quad]> {
    if cursor.is_empty() {
        std::borrow::Cow::Borrowed(shown)
    } else {
        let mut v = Vec::with_capacity(shown.len() + cursor.len());
        v.extend_from_slice(shown);
        v.extend(cursor);
        std::borrow::Cow::Owned(v)
    }
}

/// What a held mouse button or pen is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    None,
    /// the engine's tool (painting, selecting…)
    Engine,
    /// moving the view: where the pointer was
    Pan(f32, f32),
    /// turning the view: the pointer's angle about the card's centre
    Rotate(f32),
    /// sizing the brush (Ctrl+Alt+drag, Alt+right-drag): where the pointer was pressed
    /// (screen, logical) and the size then
    Size(f32, f32, f32),
}

/// Ctrl+Z held: how long before it keeps undoing (so a key held a little long undoes once),
/// then how often.
const UNDO_HOLD_DELAY: std::time::Duration = std::time::Duration::from_millis(300);
/// Ctrl+Z's own wait before it keeps undoing: longer (it's pressed often, and held a little
/// long it mustn't undo twice)
const CTRL_Z_HOLD_DELAY: std::time::Duration = std::time::Duration::from_millis(500);
const UNDO_HOLD_EVERY: std::time::Duration = std::time::Duration::from_millis(80);

/// Shift, Alt and Ctrl held (in that order) after a key: a modifier's own key says it's down
/// or up; any other key pressed says which are held (one let go while the window didn't have
/// the keyboard, or whose release something else took, comes right again).
fn held_after_key(
    held: (bool, bool, bool),
    name: &str,
    pressed: bool,
    mods: krayumi_window::Mods,
) -> (bool, bool, bool) {
    let (shift, alt, ctrl) = held;
    if name.starts_with("Shift") {
        (pressed, alt, ctrl)
    } else if name.starts_with("Alt") {
        (shift, pressed, ctrl)
    } else if name.starts_with("Control") {
        (shift, alt, pressed)
    } else if pressed {
        (mods.shift, mods.alt, mods.ctrl)
    } else {
        held
    }
}

/// Whether a press on the canvas moves the view rather than using the tool.
fn moves_view(s: &State, space: bool) -> bool {
    // (Review's comment mode: a click leaves a note, the interface takes it)
    space || (!engine::Engine::takes_canvas_input(s) && !s.panel.commenting)
}

/// How to run the window (for checks: see `main.rs`).
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// close after this many seconds
    pub quit_after: Option<f64>,
    /// save how it ran here, as JSON
    pub stats: Option<String>,
    /// save the document here, as PNG, on closing
    pub save_doc: Option<String>,
    /// start in this workspace
    pub workspace: Option<crate::state::Workspace>,
    /// open this project once started
    pub open: Option<String>,
    /// host (printing the invite to stdout) or join a session once started (checks)
    pub together: Option<engine::together::net::Start>,
    /// the name others see in a session
    pub name: Option<String>,
    /// a check that starts on the start page (checks otherwise start on the demo project)
    pub start_page: bool,
}

/// A pointer event moved from the window's logical pixels into the interface's (Settings'
/// size of everything: the interface is laid out `k` times as big).
fn to_shell(ev: krayumi_window::InputEvent, k: f64) -> krayumi_window::InputEvent {
    use krayumi_window::{InputEvent, PointerEvent};
    if k == 1.0 {
        return ev;
    }
    match ev {
        InputEvent::Pointer(PointerEvent::Move { x, y, time_ms }) => {
            InputEvent::Pointer(PointerEvent::Move {
                x: x / k,
                y: y / k,
                time_ms,
            })
        }
        InputEvent::Pointer(PointerEvent::Enter { x, y }) => {
            InputEvent::Pointer(PointerEvent::Enter { x: x / k, y: y / k })
        }
        InputEvent::Pointer(PointerEvent::Button {
            button,
            pressed,
            x,
            y,
            time_ms,
        }) => InputEvent::Pointer(PointerEvent::Button {
            button,
            pressed,
            x: x / k,
            y: y / k,
            time_ms,
        }),
        InputEvent::Pointer(PointerEvent::Scroll {
            dx,
            dy,
            wheel,
            x,
            y,
            time_ms,
        }) => InputEvent::Pointer(PointerEvent::Scroll {
            dx,
            dy,
            wheel,
            x: x / k,
            y: y / k,
            time_ms,
        }),
        InputEvent::Pen(mut p) => {
            p.sample.x /= k;
            p.sample.y /= k;
            InputEvent::Pen(p)
        }
        InputEvent::Touch(mut t) => {
            t.x /= k;
            t.y /= k;
            InputEvent::Touch(t)
        }
        other => other,
    }
}

/// The state a run starts with: the start page (or the last project, if Settings says so),
/// a project named on the command line, or for checks the demo project as before.
pub fn first_state(opts: &RunOptions, check: bool) -> State {
    let settings = if check {
        // (checks run on the defaults: what's measured doesn't follow someone's settings)
        crate::settings::Settings::default()
    } else {
        crate::settings::load()
    };
    let mut s = if let Some(p) = &opts.open {
        let mut s = State::blank(settings);
        s.project.startup = Some(std::path::PathBuf::from(p));
        s
    } else if check && !opts.start_page {
        let mut s = State::demo();
        s.settings = settings;
        s
    } else if settings.reopen_last
        && !check
        && let Some(last) = files::recent::load().into_iter().next()
    {
        let mut s = State::blank(settings);
        s.project.startup = Some(last);
        s
    } else {
        State::start(settings)
    };
    // (the workspace left in use last time; checks start where they always have)
    if !check && let Some(w) = workspaces::saved(&s.settings) {
        s.workspace = w;
    }
    if let Some(w) = opts.workspace {
        s.workspace = w;
    }
    if check {
        engine::brushes::check_override(&mut s);
    }
    s
}

/// A frame drawn, for `--stats`.
struct FrameRec {
    /// `present`'s number
    frame: u64,
    /// the oldest input it shows: the event's own time (compositor ms) and when it came (ns)
    input: Option<(u32, u64)>,
    /// how many input events since the frame before
    events: u32,
    /// when it was handed over, ns
    drawn_ns: u64,
    /// the timeline frame it showed
    sheet_frame: u32,
    /// how long it took to make, from when it was meant to start to handing it over, ns;
    /// of that, the GPU's part (a buffer to draw in, drawing), ns
    work_ns: u64,
    gpu_ns: u64,
    /// of the rest: waking after its time, and the interface's pass, ns
    wake_ns: u64,
    pass_ns: u64,
    /// when the compositor asked for it, from when it was meant to start, ns (negative:
    /// before)
    asked_ns: i64,
    /// the document it showed: its size, and which one (`State::doc_id`)
    doc: (u32, u32),
    doc_gen: u32,
    /// an export running then: frames done, of how many
    export: Option<(u32, u32)>,
    /// when it reached the screen, ns
    shown_ns: Option<u64>,
    /// drawn as soon as it could be (not late, for the pen): how long such frames take to
    /// reach the screen once handed over is what playback leads by
    at_once: bool,
    /// playback: when this frame was due on screen (its place on the cut's clock), ns
    due_ns: Option<u64>,
    /// playback: how long it was held back once made, until due (not in work or GPU), ns
    held_ns: u64,
}

pub fn run_window(opts: RunOptions) -> Result<(), Box<dyn std::error::Error>> {
    let (quit_after, stats) = (opts.quit_after, opts.stats.as_deref());
    use krayumi_window::{InputEvent, PenPhase, PointerEvent, Window};

    use crate::state::Action;
    let started = std::time::Instant::now();
    let mut first_shown: Option<f64> = None;
    let (mut presented, mut drawn) = (0u64, 0u64);
    let check = quit_after.is_some() || stats.is_some();
    let mut s = first_state(&opts, check);
    // (the start page's lists are read meanwhile, off this thread)
    // (shared with the engine, which paints strokes on it)
    let gpu = std::rc::Rc::new(Gpu::new()?);
    // the window's size as it last closed (checks: the default, as before)
    let place = (!check)
        .then(crate::settings::WindowPlace::load)
        .flatten()
        .unwrap_or_default();
    // (frames drawn, for KRAYUMI_SHOT)
    let mut shots = 0u32;
    let mut win = Window::open(
        &gpu,
        krayumi_window::Options {
            title: "Krayumi".into(),
            app_id: crate::paths::APP_ID.into(),
            size: (place.width, place.height),
            maximized: place.maximized,
        },
    )?;
    // the close button asks (unsaved changes): the app closes when it's ready
    win.ask_before_closing();
    // updates from the website (not a development build, not a check; KRAYUMI_UPDATES_URL
    // points it at another site)
    let mut updater = {
        let url = std::env::var("KRAYUMI_UPDATES_URL").ok();
        (!check && (crate::update::Updater::wanted() || url.is_some())).then(|| {
            crate::update::Updater::start(url.unwrap_or(crate::update::CHANNEL_URL.into()))
        })
    };
    s.update.can_install = crate::update::updatable().is_some();
    // bug reports that couldn't go last time: sent again in a little while
    if !check {
        crate::bug_report::send_kept_later();
    }
    let mut r = Renderer2d::new(&gpu)?;
    let mut ui = Ui::new(win.scale() as f32 * s.settings.ui_scale);
    // the theme: as Settings says, or as the system is (asked off this thread; light
    // until it answers)
    let system_dark = engine::files::listing::Pending::start(dialog::prefers_dark);
    let mut system: Option<bool> = None;
    let mut dark = dark_theme(&s.settings, system);
    krayumi_ui::theme::set_dark(dark);
    ui.theme = krayumi_ui::theme::Theme::of(dark);
    // the settings as last kept (a change is kept, and applied, at once)
    let mut kept = s.settings.clone();
    let mut full_screen = false;
    let mut canvas: Option<Canvas> = None;
    // how long the last frames playback moved on took to make, ns
    let mut play_work: std::collections::VecDeque<u64> = std::collections::VecDeque::new();
    // how long the last frames drawn at once took from being handed over to being shown, ns
    let mut shown_delay: std::collections::VecDeque<u64> = std::collections::VecDeque::new();
    // the timeline frame last handed over; when input last came
    let mut last_sheet_frame = u32::MAX;
    let mut last_input = std::time::Instant::now();
    // the layers composited on the GPU (made with the canvas; the engine paints strokes into
    // them, so it's shared: each use borrows it for that use only)
    let comp_cell: std::rc::Rc<std::cell::RefCell<Option<Compositor>>> = Default::default();
    let mut recs: Vec<FrameRec> = Vec::new();
    // the document's GPU picture was remade (another size) since the last frame
    let mut resized_now = false;
    // what the input since the last frame did: moved the view / reached the engine
    let (mut view_moved, mut drew) = (false, false);
    let mut pacer = krayumi_window::pace::Pacer::new(std::env::var_os("PP_DRAW_AT_ONCE").is_some());
    let mut plan: Option<krayumi_window::pace::Plan> = None;
    // the moving pixels' picture, and which lift it holds
    let mut float_tex: Option<(Canvas, u64)> = None;
    // the picture a dissolve holds while the whole scene plays (the second picture then)
    let mut held_tex: Option<(Canvas, u64)> = None;
    let (mut oldest_input, mut events): (Option<(u32, u64)>, u32) = (None, 0);
    let mut eng: Option<engine::Engine> = None;
    // the projects open in other tabs (this one's place left empty: `s.tabs.at`)
    let mut others: Vec<Option<(State, engine::Engine)>> = vec![None];
    let mut tab_serial: u32 = 0;
    let mut mark = 0;
    let mut canvas_rect = Rect::default();
    // the interface may look different (input came) / the drawing changed
    let (mut dirty, mut canvas_dirty) = (true, false);
    // what a held button or pen is doing; Space and Shift held
    let mut drag = Drag::None;
    // the pen's side buttons as last read (a press while hovering opens the quick ring; let
    // go away from its middle, it picks what's there)
    let mut pen_buttons = 0u32;
    let mut ring_by_button: Option<(f32, f32)> = None;
    // the touch screen's fingers
    let mut touches = touch::Touches::default();
    let (mut space, mut shift, mut alt, mut ctrl) = (false, false, false, false);
    // Ctrl+Z held: when it went down and the last undo (after a moment it keeps undoing)
    let mut undo_hold: Option<(std::time::Instant, std::time::Instant)> = None;
    // the brush's outline was in the last frame (the pointer leaving the canvas clears it)
    let mut outline_shown = false;
    // ] or [ held: bigger or smaller, when it went down and the last step (as Ctrl+Z)
    let mut size_hold: Option<(bool, std::time::Instant, std::time::Instant)> = None;
    // R held: flipping (let go: back)
    let mut flip_held = false;
    // where the pointer (or the pen) is over the window, for the brush's outline: drawn in
    // the frame with the newest input; moved since the last frame
    let mut cursor_at: Option<(f32, f32)> = None;
    let mut cursor_moved = false;
    let deadline = quit_after.map(|s| started + std::time::Duration::from_secs_f64(s));
    // when the last frame was handed over, and the planned start last slept until
    let mut handed_at = 0u64;
    let mut slept_for: Option<u64> = None;
    while win.is_open() && deadline.is_none_or(|d| std::time::Instant::now() < d) {
        // playback goes by when frames are shown: a frame started now shows after about
        // `show_delay`; half a refresh more picks the refresh nearest each frame's time.
        // While playing, frames are made a little ahead (as long as the slowest recent one
        // took) and handed over when due (`hold`), so how long one takes doesn't move it.
        // (playing, frames are drawn at once and handed over when due: a frame handed over
        // at a moment shows at the first refresh after the compositor's own delay, on
        // average that delay and half a refresh later, which is what's measured; handed
        // over that long before its time it shows on the refresh nearest its time)
        // (the lead for playing or not: worked out again in the pass Play starts in, so the
        // play's clock and its first frame go by the lead its frames are made with)
        let leads = |playing: bool| {
            let lead_ns = match (playing, shown_delay.len()) {
                (true, n) if n > 0 => shown_delay.iter().sum::<u64>() / n as u64,
                // (nothing measured yet: half a refresh, the delay with no compositor latency)
                (true, _) => pacer.refresh_ns() / 2,
                (false, _) => {
                    pacer.show_delay_ns(krayumi_window::clock::now_ns()) + pacer.refresh_ns() / 2
                }
            };
            let lead_shown = std::time::Duration::from_nanos(lead_ns);
            let ahead = if playing {
                // (the slowest recent one and half again: a busy GPU makes some slower; at
                // most 20 ms, half a frame of a 24 fps cut)
                // (the 90th percentile of the recent ones: one hitch mustn't hold every frame
                // after it back by 20 ms)
                let mut w: Vec<u64> = play_work.iter().copied().collect();
                w.sort_unstable();
                let most = w.get(w.len() * 9 / 10).copied().unwrap_or(2_000_000);
                std::time::Duration::from_nanos((most * 3 / 2 + 500_000).min(20_000_000))
            } else {
                std::time::Duration::ZERO
            };
            (lead_shown, lead_shown + ahead)
        };
        let was_playing = s.playing;
        let (mut lead_shown, mut lead) = leads(s.playing);
        if !win.wants_frame() || !(dirty || canvas_dirty) {
            // nothing to draw: the drawings of the frames around go up to the GPU meanwhile
            // (not while input comes in: scrubbing, drawing; playing, until the next frame)
            if let (Some(e), Some(k)) = (&mut eng, comp_cell.borrow_mut().as_mut())
                && last_input.elapsed() > std::time::Duration::from_millis(100)
                // (not while the session's thread waits on the canvas: joining asks hundreds)
                && !e.together.busy()
            {
                let room = match e.next_tick_at(&s) {
                    Some(t) if s.playing => t
                        .checked_sub(lead)
                        .unwrap_or(t)
                        .saturating_duration_since(std::time::Instant::now())
                        .saturating_sub(std::time::Duration::from_millis(3)),
                    _ => std::time::Duration::from_millis(3),
                };
                if !room.is_zero() {
                    e.gpu_ahead(&s, &gpu, k, room.min(std::time::Duration::from_millis(8)));
                }
            }
            // (playing, early by the frames' lead; otherwise when due: with the lead, work
            // due within it, a store's poll or a live stroke's next datagram, would wake the
            // loop at once again and again, a spin taking the processor from the pen)
            let tick = eng.as_ref().and_then(|e| e.next_tick_at(&s)).map(|t| {
                if s.playing {
                    t.checked_sub(lead).unwrap_or(t)
                } else {
                    t
                }
            });
            // (the updater's look or download under way: its answer read soon)
            let updates = updater.as_ref().and_then(|u| {
                if u.waiting() {
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(250))
                } else {
                    u.next_at()
                }
            });
            // (Ctrl+Z held: the next undo)
            let undo_next = undo_hold
                .map(|(since, last)| (since + CTRL_Z_HOLD_DELAY).max(last + UNDO_HOLD_EVERY));
            let size_next = size_hold
                .map(|(_, since, last)| (since + UNDO_HOLD_DELAY).max(last + UNDO_HOLD_EVERY));
            let next = [
                ui.next_pass_at(),
                deadline,
                tick,
                updates,
                undo_next,
                size_next,
            ]
            .into_iter()
            .flatten()
            .min();
            match next {
                Some(at) => {
                    let ns = at
                        .saturating_duration_since(std::time::Instant::now())
                        .as_nanos() as u64;
                    win.wait_until(krayumi_window::clock::now_ns() + ns)?;
                    dirty = true;
                }
                None => win.wait()?,
            }
        }
        let cr = canvas_rect;
        // the input since the last read: to the engine (strokes), the view or the interface
        // (a macro: it's read again just before drawing, below)
        macro_rules! read_input {
            () => {
                // (a touch screen's fingers: one is the pointer, two the view, taps undo)
                let mut items: Vec<Result<InputEvent, touch::Out>> = Vec::new();
                for ev in win.take_input() {
                    match to_shell(ev, s.settings.ui_scale as f64) {
                        InputEvent::Touch(t) => {
                            let fingers = touch::Fingers::of(&s.settings.fingers);
                            for o in touches.feed(t, fingers, s.settings.tap_gestures) {
                                items.push(match o {
                                    touch::Out::Pointer(p) => Ok(InputEvent::Pointer(p)),
                                    other => Err(other),
                                });
                            }
                        }
                        ev => {
                            if matches!(ev, InputEvent::Pen(_)) {
                                touches.pen_seen = true;
                            }
                            items.push(Ok(ev));
                        }
                    }
                }
                for item in items {
                    let ev = match item {
                        Ok(ev) => ev,
                        Err(g) => {
                            dirty = true;
                            last_input = std::time::Instant::now();
                            ui.active();
                            match g {
                                touch::Out::View {
                                    at,
                                    pan,
                                    zoom,
                                    turn,
                                } => {
                                    s.view.pan_by(pan.0, pan.1);
                                    s.view.zoom_at(cr, at, zoom);
                                    s.view.rotate_about(cr, at, turn);
                                    view_moved = true;
                                }
                                touch::Out::Drop => {
                                    if matches!(drag, Drag::Engine) {
                                        if let Some(e) = &mut eng {
                                            e.abandon_stroke();
                                        }
                                        drag = Drag::None;
                                    } else {
                                        ui.pointer_left();
                                    }
                                }
                                touch::Out::Undo => s.actions.push(Action::Undo),
                                touch::Out::Redo => s.actions.push(Action::Redo),
                                touch::Out::Pointer(_) => {}
                            }
                            continue;
                        }
                    };
                    dirty = true;
                    let t = match &ev {
                        InputEvent::Pointer(
                            PointerEvent::Move { time_ms, .. }
                            | PointerEvent::Button { time_ms, .. }
                            | PointerEvent::Scroll { time_ms, .. },
                        ) => Some(*time_ms),
                        InputEvent::Pen(p) => Some(p.time_ms),
                        InputEvent::Key(k) => Some(k.time_ms),
                        _ => None,
                    };
                    if let Some(t) = t {
                        last_input = std::time::Instant::now();
                        ui.active();
                        events += 1;
                        oldest_input.get_or_insert((t, krayumi_window::clock::now_ns()));
                    }
                    // a press here goes to the engine (its tool), not the interface
                    // (or on the reference with "Draw on it": the canvas at that place of it)
                    let ref_here = |x: f64, y: f64, s: &State, ui: &Ui| {
                        refs::press_on(s, ui, x as f32, y as f32).is_some()
                    };
                    let ref_area = |x: f64, y: f64, s: &State, ui: &Ui| {
                        refs::press_on(s, ui, x as f32, y as f32)
                    };
                    // a press on the 3D view's model paints through it
                    let model_here = |x: f64, y: f64, s: &State, ui: &Ui| {
                        if ui.overlay_open() {
                            return None;
                        }
                        engine::paint3d::press_on(s, x as f32, y as f32)
                    };
                    let engine_here = |x: f64, y: f64, s: &State, ui: &Ui| {
                        model_here(x, y, s, ui).is_some()
                            || (engine::Engine::takes_canvas_input(s)
                                && !ui.overlay_open()
                                && !ui.over_overlay(x as f32, y as f32)
                                && !s.canvas_ui.iter().any(|r| r.contains(x as f32, y as f32))
                                && cr.contains(x as f32, y as f32))
                            || ref_here(x, y, s, ui)
                    };
                    // the buttons and pins on the canvas card (Review's Comment, note pins):
                    // a press there is theirs, not the view's
                    let on_canvas_ui = |s: &State, x: f64, y: f64| {
                        s.canvas_ui.iter().any(|r| r.contains(x as f32, y as f32))
                    };
                    // a press here moves the view (the Hand, Space held, the middle button, Review)
                    let view_here = |x: f64, y: f64, ui: &Ui| {
                        !ui.overlay_open()
                            && !ui.over_overlay(x as f32, y as f32)
                            && cr.contains(x as f32, y as f32)
                    };
                    // drawing together: where the pointer is over the document, for the
                    // others' cursors
                    let pointer_at = |s: &mut State, x: f64, y: f64| {
                        if s.together.live() {
                            s.together.pointer = cr
                                .contains(x as f32, y as f32)
                                .then(|| s.view.to_doc(cr, x as f32, y as f32));
                        }
                    };
                    let sample =
                        |s: &State, x: f64, y: f64, pressure: f32, tilt: (f32, f32), ms: u32| {
                            let (dx, dy) = refs::doc_point(s, cr, x as f32, y as f32);
                            engine::Sample {
                                x: dx,
                                y: dy,
                                pressure,
                                tilt,
                                ms,
                            }
                        };
                    match ev {
                        InputEvent::Pointer(PointerEvent::Move { x, y, time_ms }) => {
                            pointer_at(&mut s, x, y);
                            cursor_at = Some((x as f32, y as f32));
                            cursor_moved = true;
                            match drag {
                                Drag::Size(x0, _, from) => {
                                    s.brush_scale = engine::brushes::size_dragged(
                                        from,
                                        x as f32 - x0,
                                        s.settings.max_brush_size,
                                    );
                                }
                                Drag::Engine => {
                                    if let Some(e) = &mut eng {
                                        let p = sample(&s, x, y, 0.5, (0.0, 0.0), time_ms);
                                        // (Shift pressed during a stroke straightens it too)
                                        s.tooling.shift = shift;
                                        // (through the 3D view: off the model it waits; over
                                        // a seam the stroke starts again across it)
                                        engine::paint3d::pointer(
                                            e,
                                            &mut s,
                                            engine::Phase::Move,
                                            p,
                                            (x as f32, y as f32),
                                        );
                                        drew = true;
                                    }
                                }
                                Drag::Pan(lx, ly) => {
                                    s.view.pan_by(x as f32 - lx, y as f32 - ly);
                                    view_moved = true;
                                    drag = Drag::Pan(x as f32, y as f32);
                                }
                                Drag::Rotate(a) => {
                                    let c = (cr.x + cr.w / 2.0, cr.y + cr.h / 2.0);
                                    let now = (y as f32 - c.1).atan2(x as f32 - c.0);
                                    s.view.rotate_about(cr, c, now - a);
                                    view_moved = true;
                                    drag = Drag::Rotate(now);
                                }
                                Drag::None => ui.pointer_moved(x as f32, y as f32),
                            }
                        }
                        InputEvent::Pointer(PointerEvent::Enter { x, y }) => {
                            cursor_at = Some((x as f32, y as f32));
                            cursor_moved = true;
                            ui.pointer_moved(x as f32, y as f32)
                        }
                        InputEvent::Pointer(PointerEvent::Leave) => {
                            s.together.pointer = None;
                            cursor_at = None;
                            cursor_moved = true;
                            ui.pointer_left()
                        }
                        InputEvent::Pointer(PointerEvent::Button {
                            button: button @ (0x110 | 0x112),
                            pressed,
                            x,
                            y,
                            time_ms,
                        }) => {
                            let middle = button == 0x112;
                            if !middle && guide::catches(&mut s, &ui, x as f32, y as f32, pressed) {
                                // (guide mode: the press shows the control's card instead)
                                dirty = true;
                            } else if pressed
                                && !middle
                                && ctrl
                                && alt
                                && engine::Engine::paints(&s)
                                && engine_here(x, y, &s, &ui)
                            {
                                // Ctrl+Alt+drag: the brush's size, watching its outline
                                drag = Drag::Size(x as f32, y as f32, s.brush_scale);
                            } else if pressed
                                && view_here(x, y, &ui)
                                && (middle || (moves_view(&s, space) && !on_canvas_ui(&s, x, y)))
                            {
                                drag = if shift && !middle {
                                    let c = (cr.x + cr.w / 2.0, cr.y + cr.h / 2.0);
                                    Drag::Rotate((y as f32 - c.1).atan2(x as f32 - c.0))
                                } else {
                                    Drag::Pan(x as f32, y as f32)
                                };
                            } else if pressed && !middle && engine_here(x, y, &s, &ui) {
                                s.paint3d.pen_on = model_here(x, y, &s, &ui);
                                s.paint3d.last = s.paint3d.pen_on.and_then(|a| {
                                    engine::paint3d::canvas_point(&s, a, x as f32, y as f32)
                                });
                                s.tooling.refs.pen_on = if s.paint3d.pen_on.is_some() {
                                    None
                                } else {
                                    ref_area(x, y, &s, &ui)
                                };
                                if let Some(e) = &mut eng {
                                    let p = sample(&s, x, y, 0.5, (0.0, 0.0), time_ms);
                                    (s.tooling.shift, s.tooling.alt, s.tooling.ctrl) =
                                        (shift, alt, ctrl);
                                    e.pointer(&mut s, engine::Phase::Down, p);
                                    drew = true;
                                    drag = Drag::Engine;
                                }
                            } else if !pressed && drag != Drag::None {
                                if drag == Drag::Engine
                                    && let Some(e) = &mut eng
                                {
                                    let p = sample(&s, x, y, 0.5, (0.0, 0.0), time_ms);
                                    e.pointer(&mut s, engine::Phase::Up, p);
                                }
                                drag = Drag::None;
                            } else if !middle {
                                ui.pointer_moved(x as f32, y as f32);
                                ui.pointer_button(pressed);
                            }
                        }
                        InputEvent::Pointer(PointerEvent::Button {
                            button: 0x111,
                            pressed,
                            x,
                            y,
                            ..
                        }) => {
                            if pressed
                                && alt
                                && engine::Engine::paints(&s)
                                && engine_here(x, y, &s, &ui)
                            {
                                // Alt + right-drag: the brush's size, as Ctrl+Alt + drag
                                drag = Drag::Size(x as f32, y as f32, s.brush_scale);
                            } else if !pressed && matches!(drag, Drag::Size(..)) {
                                drag = Drag::None;
                            } else if pressed {
                                ui.pointer_moved(x as f32, y as f32);
                                ui.pointer_context();
                            }
                        }
                        InputEvent::Pointer(PointerEvent::Scroll {
                            dx,
                            dy,
                            x,
                            y,
                            wheel,
                            ..
                        }) => {
                            // over the drawing the wheel moves the view, or zooms (Settings;
                            // Ctrl zooms either way: a touchpad's pinch too); the interface's
                            // scroll areas take it everywhere else
                            if view_here(x, y, &ui) {
                                let set = &s.settings;
                                if set.wheel == crate::settings::Wheel::Zoom || ctrl {
                                    let steps = if wheel { dy / 10.0 } else { dy / 40.0 };
                                    let factor = 1.2f32.powf(-steps as f32 * set.zoom_speed);
                                    let at = if set.zoom_to_pointer {
                                        (x as f32, y as f32)
                                    } else {
                                        (cr.x + cr.w / 2.0, cr.y + cr.h / 2.0)
                                    };
                                    // (a mouse wheel's steps glide with smooth zoom; a
                                    // touchpad's pinch follows the fingers)
                                    if set.smooth_zoom && wheel {
                                        s.view.zoom_glide(cr, at, factor);
                                    } else {
                                        s.view.glide = None;
                                        s.view.zoom_at(cr, at, factor);
                                    }
                                } else {
                                    s.view.pan_by(-dx as f32, -dy as f32);
                                }
                                view_moved = true;
                            } else {
                                ui.pointer_moved(x as f32, y as f32);
                                // (a wheel's notch is 15 px: lists move four times that,
                                // gliding; a touchpad's own distance as it is)
                                ui.scrolled(dy as f32 * if wheel { 4.0 } else { 1.0 });
                            }
                        }
                        InputEvent::Pen(p) => {
                            // (the Pen test, while it's up, reads every reading)
                            if let Some(t) = &mut s.pen_test {
                                let now = (krayumi_window::clock::now_ns() / 1_000_000) as u32;
                                t.record(&p, now);
                                dirty = true;
                            }
                            let (x, y) = (p.sample.x, p.sample.y);
                            pointer_at(&mut s, x, y);
                            cursor_at =
                                (p.phase != PenPhase::Leave).then_some((x as f32, y as f32));
                            cursor_moved = true;
                            // (Settings: the pen's pressure and tilt can be left out)
                            // (through Pen feel's curve, as the current app's `pressureOf`)
                            let (tilt, pressure) = if s.settings.pen_pressure {
                                (
                                    (p.sample.tilt_x / 90.0, p.sample.tilt_y / 90.0),
                                    engine::brushes::pressure_curve(
                                        p.sample.pressure,
                                        s.settings.pressure_firmness,
                                    ),
                                )
                            } else {
                                ((0.0, 0.0), 0.5)
                            };
                            // the side buttons while hovering: a press opens the quick ring at
                            // the pen (over the canvas); let go after moving out to a button
                            // or a brush, that's picked (a flick), else the ring stays to tap
                            let newly = p.buttons & !pen_buttons;
                            let let_go = pen_buttons & !p.buttons;
                            pen_buttons = p.buttons;
                            if matches!(p.phase, PenPhase::Hover | PenPhase::Enter) {
                                let (fx, fy) = (x as f32, y as f32);
                                if newly & 3 != 0 && cr.contains(fx, fy) && !ui.overlay_open() {
                                    ui.pointer_moved(fx, fy);
                                    ui.pointer_context();
                                    ring_by_button = Some((fx, fy));
                                    dirty = true;
                                } else if let_go & 3 != 0
                                    && let Some(o) = ring_by_button.take()
                                    && (fx - o.0).hypot(fy - o.1) > 40.0
                                {
                                    s.ring_flick = Some((fx, fy));
                                    dirty = true;
                                }
                            }
                            if p.phase == PenPhase::Leave {
                                ring_by_button = None;
                            }
                            let down = p.phase == PenPhase::Down && p.buttons == 0;
                            let up = matches!(p.phase, PenPhase::Up | PenPhase::Leave);
                            if (down || up)
                                && drag == Drag::None
                                && guide::catches(&mut s, &ui, x as f32, y as f32, down)
                            {
                                // (guide mode: the pen's press shows the control's card)
                                dirty = true;
                                continue;
                            }
                            if down
                                && ctrl
                                && alt
                                && engine::Engine::paints(&s)
                                && engine_here(x, y, &s, &ui)
                            {
                                drag = Drag::Size(x as f32, y as f32, s.brush_scale);
                            } else if down
                                && view_here(x, y, &ui)
                                && moves_view(&s, space)
                                && !on_canvas_ui(&s, x, y)
                            {
                                drag = Drag::Pan(x as f32, y as f32);
                            } else if down && engine_here(x, y, &s, &ui) {
                                s.paint3d.pen_on = model_here(x, y, &s, &ui);
                                s.paint3d.last = s.paint3d.pen_on.and_then(|a| {
                                    engine::paint3d::canvas_point(&s, a, x as f32, y as f32)
                                });
                                s.tooling.refs.pen_on = if s.paint3d.pen_on.is_some() {
                                    None
                                } else {
                                    ref_area(x, y, &s, &ui)
                                };
                                drag = Drag::Engine;
                            }
                            match (drag, p.phase) {
                                (
                                    Drag::Engine,
                                    PenPhase::Down
                                    | PenPhase::Move
                                    | PenPhase::Up
                                    | PenPhase::Leave,
                                ) => {
                                    if let Some(e) = &mut eng {
                                        let phase = match p.phase {
                                            PenPhase::Down => engine::Phase::Down,
                                            PenPhase::Move => engine::Phase::Move,
                                            _ => engine::Phase::Up,
                                        };
                                        let smp = sample(&s, x, y, pressure, tilt, p.time_ms);
                                        if phase == engine::Phase::Down {
                                            (s.tooling.shift, s.tooling.alt, s.tooling.ctrl) =
                                                (shift, alt, ctrl);
                                        } else {
                                            // (Shift pressed during a stroke straightens it)
                                            s.tooling.shift = shift;
                                        }
                                        engine::paint3d::pointer(
                                            e,
                                            &mut s,
                                            phase,
                                            smp,
                                            (x as f32, y as f32),
                                        );
                                        drew = true;
                                    }
                                    if matches!(p.phase, PenPhase::Up | PenPhase::Leave) {
                                        drag = Drag::None;
                                    }
                                }
                                (Drag::Pan(lx, ly), PenPhase::Move) => {
                                    s.view.pan_by(x as f32 - lx, y as f32 - ly);
                                    view_moved = true;
                                    drag = Drag::Pan(x as f32, y as f32);
                                }
                                (Drag::Pan(..), PenPhase::Up | PenPhase::Leave) => {
                                    drag = Drag::None
                                }
                                (Drag::Pan(..), PenPhase::Down) => {}
                                (Drag::Size(x0, _, from), PenPhase::Move) => {
                                    s.brush_scale = engine::brushes::size_dragged(
                                        from,
                                        x as f32 - x0,
                                        s.settings.max_brush_size,
                                    );
                                }
                                (Drag::Size(..), PenPhase::Up | PenPhase::Leave) => {
                                    drag = Drag::None
                                }
                                (Drag::Size(..), PenPhase::Down) => {}
                                _ => {
                                    // the interface: the pen's side button right-clicks
                                    ui.pointer_moved(x as f32, y as f32);
                                    match p.phase {
                                        PenPhase::Down if p.buttons & 1 != 0 => {
                                            ui.pointer_context()
                                        }
                                        PenPhase::Down => ui.pointer_button(true),
                                        PenPhase::Up => ui.pointer_button(false),
                                        PenPhase::Leave => ui.pointer_left(),
                                        _ => {}
                                    }
                                }
                            }
                        }
                        InputEvent::Key(mut k) => {
                            // the modifiers held, before anything can take the key (Settings
                            // waiting for a shortcut took Shift's release, and Shift stayed
                            // held: every stroke a straight line from the last one)
                            (shift, alt, ctrl) =
                                held_after_key((shift, alt, ctrl), &k.name, k.pressed, k.mods);
                            // (a selection tool's +/− badge follows the keys: a frame for it)
                            if canvas::selecting(&s) {
                                cursor_moved = true;
                            }
                            if !ctrl {
                                undo_hold = None;
                            }
                            // (Shift pressed or let go with the pen held still: the stroke
                            // knows now, not at its next move; a snapped shape goes perfect)
                            if s.tooling.shift != shift {
                                s.tooling.shift = shift;
                                if let Some(e) = &mut eng
                                    && e.shift_changed(&mut s)
                                {
                                    dirty = true;
                                }
                            }
                            // Settings' shortcut being changed, and the keymap
                            match shortcuts::route(
                                &mut s,
                                ui.typing(),
                                &k.name,
                                k.pressed,
                                (k.mods.ctrl, k.mods.shift, k.mods.alt),
                            ) {
                                shortcuts::Routed::Gone => continue,
                                shortcuts::Routed::As(e) => {
                                    k.name = e.name.into();
                                    k.mods.ctrl = e.ctrl;
                                    k.mods.shift = e.shift;
                                    k.mods.alt = e.alt;
                                    k.text = None;
                                }
                                shortcuts::Routed::Same => {}
                            }
                            if k.name == "space" && !ui.typing() && !(k.pressed && k.mods.shift) {
                                space = k.pressed;
                            }
                            // flipping, as animators flip paper: R held (Shift+R: the keys and
                            // breakdowns); let go, back (not while typing, not with Ctrl or Alt)
                            if k.name.eq_ignore_ascii_case("r")
                                && !ui.typing()
                                && !k.mods.ctrl
                                && !k.mods.alt
                            {
                                if k.pressed && !flip_held {
                                    flip_held = true;
                                    s.actions.push(Action::Other(
                                        if k.mods.shift {
                                            engine::frames::ops::FLIP_KEYS
                                        } else {
                                            engine::frames::ops::FLIP
                                        }
                                        .into(),
                                    ));
                                } else if !k.pressed && flip_held {
                                    flip_held = false;
                                    s.actions
                                        .push(Action::Other(engine::frames::ops::FLIP_END.into()));
                                }
                                continue;
                            }
                            // Ctrl+Z: undo; held, after a moment it keeps undoing (let go: it
                            // stops; Ctrl+Shift+Z is Redo)
                            if k.name.eq_ignore_ascii_case("z")
                                && !ui.typing()
                                && k.mods.ctrl
                                && !k.mods.shift
                                && !k.mods.alt
                            {
                                if k.pressed {
                                    if undo_hold.is_none() {
                                        s.actions.push(Action::Undo);
                                        let now = std::time::Instant::now();
                                        undo_hold = Some((now, now));
                                    }
                                    continue;
                                }
                                undo_hold = None;
                                continue;
                            }
                            if k.name.eq_ignore_ascii_case("z") && !k.pressed {
                                undo_hold = None;
                            }
                            // ] and [: the brush (or eraser) bigger or smaller; held, after a
                            // moment it keeps going (let go: it stops)
                            if (k.name == "bracketright" || k.name == "bracketleft")
                                && !ui.typing()
                                && !k.mods.ctrl
                                && !k.mods.alt
                            {
                                let bigger = k.name == "bracketright";
                                if k.pressed {
                                    if size_hold.is_none_or(|h| h.0 != bigger) {
                                        s.brush_scale = engine::brushes::size_step(
                                            s.brush_scale,
                                            bigger,
                                            s.settings.max_brush_size,
                                        );
                                        let now = std::time::Instant::now();
                                        size_hold = Some((bigger, now, now));
                                        dirty = true;
                                    }
                                } else if size_hold.is_some_and(|h| h.0 == bigger) {
                                    size_hold = None;
                                }
                                continue;
                            }
                            if !k.pressed {
                                continue;
                            }
                            // pasting into a text field: the system's clipboard (it comes as
                            // a paste a moment later)
                            if k.mods.ctrl && k.name.eq_ignore_ascii_case("v") && ui.typing() {
                                win.request_paste();
                                continue;
                            }
                            // Ctrl+V with another app's picture on the clipboard: it's pasted
                            // as a new layer (as the current app's paste)
                            if k.mods.ctrl
                                && !k.mods.shift
                                && k.name.eq_ignore_ascii_case("v")
                                && win.clipboard_has_picture()
                                && win.request_picture()
                            {
                                continue;
                            }
                            if k.mods.ctrl && k.name.eq_ignore_ascii_case("z") {
                                s.actions.push(if k.mods.shift {
                                    Action::Redo
                                } else {
                                    Action::Undo
                                });
                            }
                            ui.key(krayumi_ui::ui::Key {
                                name: k.name.clone(),
                                text: k.text.clone(),
                                ctrl: k.mods.ctrl,
                                shift: k.mods.shift,
                                alt: k.mods.alt,
                            });
                        }
                        InputEvent::PastePicture(bytes) if s.board.open => {
                            if let Err(why) =
                                moodboard_ui::take_picture(&mut s, "Pasted picture.png", bytes)
                            {
                                s.project.note = why;
                            }
                        }
                        InputEvent::PastePicture(bytes) => {
                            if let Some(e) = &mut eng {
                                engine::files::import_bytes(e, bytes);
                            }
                        }
                        InputEvent::Dropped { paths, .. }
                            if moodboard_ui::dropped(&mut s, &paths) => {}
                        InputEvent::Dropped { paths, .. } => {
                            if let Some(e) = &mut eng
                                && !engine::files::dropped(e, &mut s, paths)
                            {
                                s.project.note =
                                    "Drop a picture, a project or brush files here.".into();
                            }
                        }
                        // the modifiers as the compositor has them (after a modifier key,
                        // and on getting the keyboard back): the word that counts
                        InputEvent::Mods(m) => {
                            (shift, alt, ctrl) = (m.shift, m.alt, m.ctrl);
                            if !ctrl {
                                undo_hold = None;
                            }
                            if s.tooling.shift != shift {
                                s.tooling.shift = shift;
                                if let Some(e) = &mut eng
                                    && e.shift_changed(&mut s)
                                {
                                    dirty = true;
                                }
                            }
                        }
                        // the window lost the keyboard: keys let go elsewhere (Alt+Tab) never
                        // come here, so none counts as held any more (a stuck Alt made every
                        // eraser press pick the paper's white instead of erasing)
                        InputEvent::Focus(false) => {
                            (shift, alt, ctrl, space) = (false, false, false, false);
                            undo_hold = None;
                            size_hold = None;
                            (s.tooling.shift, s.tooling.alt, s.tooling.ctrl) =
                                (false, false, false);
                        }
                        InputEvent::Paste(text) => {
                            // (one line: a code or a name)
                            let line = text.lines().map(str::trim).find(|l| !l.is_empty());
                            if let Some(line) = line {
                                ui.key(krayumi_ui::ui::Key {
                                    name: "paste".into(),
                                    text: Some(line.to_string()),
                                    ctrl: false,
                                    shift: false,
                                    alt: false,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            };
        }
        read_input!();
        // pixels being moved: the GPU shows them where they are now
        if let Some(e) = &eng {
            dirty |= sync_moving(&gpu, e, &mut s, &mut float_tex)?;
        }
        // time: playback
        if s.playing != was_playing {
            (lead_shown, lead) = leads(s.playing);
        }
        if let Some(e) = &mut eng
            && e.tick(&mut s, std::time::Instant::now() + lead)
        {
            dirty = true;
        }
        // the picture's changes go up to the GPU
        if let Some(e) = &mut eng {
            let (up, re) = upload_picture(
                &gpu,
                e,
                &mut s,
                &mut canvas,
                &mut comp_cell.borrow_mut(),
                canvas_rect,
            )?;
            canvas_dirty |= up;
            resized_now |= re;
        }
        for p in win.take_presented() {
            pacer.shown(&p);
            if let Some(r) = recs.iter_mut().rev().find(|r| r.frame == p.frame) {
                r.shown_ns = Some(p.at_ns);
                // (the sound follows the frames as they reach the screen)
                if let Some(e) = &mut eng {
                    e.sound.shown(r.sheet_frame, p.at_ns);
                }
                let delay = p.at_ns.saturating_sub(r.drawn_ns);
                // (one that missed a refresh or two says nothing about the compositor's delay)
                if r.at_once && delay < 2 * pacer.refresh_ns().max(1) {
                    shown_delay.push_back(delay);
                    if shown_delay.len() > 64 {
                        shown_delay.pop_front();
                    }
                }
            }
            presented += 1;
            first_shown.get_or_insert(started.elapsed().as_secs_f64() * 1e3);
        }
        // Ctrl+Z held: past the first moment, an undo every so often
        if let Some((since, last)) = undo_hold {
            let now = std::time::Instant::now();
            if now >= since + CTRL_Z_HOLD_DELAY && now >= last + UNDO_HOLD_EVERY {
                s.actions.push(Action::Undo);
                undo_hold = Some((since, now));
                dirty = true;
            }
        }
        // ] or [ held: past the first moment, a step every so often
        if let Some((bigger, since, last)) = size_hold {
            let now = std::time::Instant::now();
            if now >= since + UNDO_HOLD_DELAY && now >= last + UNDO_HOLD_EVERY {
                s.brush_scale =
                    engine::brushes::size_step(s.brush_scale, bigger, s.settings.max_brush_size);
                size_hold = Some((bigger, since, now));
                dirty = true;
            }
        }
        // Snap to ink and Shift+click: their marks where the pointer is (only worked out
        // with one of them in use; a change shows)
        if let Some(e) = &mut eng
            && (s.settings.ink_snap
                || s.tooling.shift
                || s.tooling.ink_mark.is_some()
                || s.tooling.line_hover.is_some())
        {
            let before = (s.tooling.ink_mark, s.tooling.line_hover);
            let at = cursor_at
                .filter(|&(x, y)| canvas_rect.contains(x, y))
                .map(|(x, y)| s.view.to_doc(canvas_rect, x, y));
            e.ink_hover(&mut s, at);
            if (s.tooling.ink_mark, s.tooling.line_hover) != before {
                dirty = true;
            }
        }
        if !win.wants_frame() || !(dirty || canvas_dirty) {
            continue;
        }
        // drawn late: just before the refresh it's for, with the newest input
        let now = krayumi_window::clock::now_ns();
        if (view_moved && !drew) || s.playing {
            // only the view moved: drawn at once (drawing late is for the pen's newest
            // sample; for zooming it only risks a missed refresh); playing, the same (frames
            // are made ahead and handed over when due)
            plan = None;
        } else if plan.is_none_or(|p| now > p.target) {
            plan = pacer.plan(now);
        }
        if let Some(p) = plan
            && now < p.draw_at
        {
            win.wait_until(p.draw_at)?;
            slept_for = Some(p.draw_at);
            continue;
        }
        // (from when it was meant to start, if it slept till then: waking late under load counts
        // too; a frame drawn because input came after its planned start counts from now: from
        // the planned start, scrubbing at 60 Hz (keys at any moment) had counted most of a
        // refresh, the margin had grown to it, and the pen's first strokes after were drawn a
        // refresh early)
        let woke = krayumi_window::clock::now_ns();
        let asked = win.frame_asked_at();
        let work_from = match plan {
            // (slept until it was due: waking late counts)
            Some(p) if slept_for == Some(p.draw_at) => p.draw_at.max(handed_at).min(woke),
            // (drawn now because input came after the planned start: from now)
            _ => woke,
        };
        slept_for = None;
        let (lw, lh) = win.logical_size();
        // (Settings' size of everything: laid out smaller, drawn bigger)
        let k = s.settings.ui_scale;
        ui.scale = win.scale() as f32 * k;
        ui.tooltips = s.settings.tooltips;
        if let Some(d) = system_dark.take() {
            system = d;
        }
        // Settings' accent and surround, over the theme
        let own = |c: &str| (!c.is_empty()).then(|| crate::settings::Onion::rgb(c, 0));
        let recoloured =
            krayumi_ui::theme::set_colours(own(&s.settings.accent), own(&s.settings.surround));
        if dark_theme(&s.settings, system) != dark || recoloured {
            dark = dark_theme(&s.settings, system);
            krayumi_ui::theme::set_dark(dark);
            ui.theme = krayumi_ui::theme::Theme::of(dark);
        }
        let (w, h) = (lw as f32 / k, lh as f32 / k);
        // playing counts as busy: the system's fonts joining (every text laid out and drawn
        // again, ~70 ms at 4K × 20 layers) waits until it stops
        if s.playing {
            ui.active();
        }
        // (the modifier keys held, for clicks: Shift+click picks a range of frames…)
        ui.set_mods(krayumi_ui::ui::Held { shift, ctrl, alt });
        let pass_from = krayumi_window::clock::now_ns();
        let first = ui.pass(&mut r, w, h, |f| {
            (mark, canvas_rect) = build(f, &mut s, w, h);
        });
        let mut changed = first;
        let pass_ns = krayumi_window::clock::now_ns().saturating_sub(pass_from);
        dirty = false;
        // what the interface asked for
        if win.take_close_request() {
            s.actions.push(Action::File("Quit".into()));
        }
        // Quit with another tab's project unsaved: that tab first (each asks in turn)
        if s.actions.iter().any(|a| *a == Action::File("Quit".into()))
            && let Some(i) = others
                .iter()
                .position(|o| o.as_ref().is_some_and(|(t, _)| t.project.unsaved))
        {
            s.actions.retain(|a| *a != Action::File("Quit".into()));
            s.tabs.ask = Some(tabs_ui::TabAsk::Show(i));
            s.tabs.note = Some("This project has unsaved changes: save or close it first".into());
        }
        let acted = !s.actions.is_empty();
        for a in std::mem::take(&mut s.actions) {
            if a == Action::Other(header::FULL_SCREEN.into()) {
                full_screen = !(full_screen || win.fullscreen());
                win.set_fullscreen(full_screen.then_some(None));
                continue;
            }
            let quit = a == Action::File("Quit".into());
            let handled = match &mut eng {
                Some(e) => e.apply(&mut s, &a),
                None => false,
            };
            if handled {
                canvas_dirty = true;
                dirty = true;
            } else if quit {
                // (nothing asks first: close)
                s.quit_now = true;
            }
        }
        // a layer let go on another tab: a copy of what it shows goes to that project
        if let Some((lid, t)) = s.tabs.send.take()
            && let Some(e) = &mut eng
        {
            send_layer(e, &mut s, &mut others, lid, t);
            dirty = true;
        }
        // a tab asked for (between strokes and moves only)
        if let Some(ask) = s.tabs.ask.take()
            && let Some(e) = eng.take()
        {
            let busy = drag != Drag::None || s.moving.is_some() || s.together.info.is_some();
            let e = if busy {
                if s.together.info.is_some() {
                    s.tabs.note = Some("Tabs wait while drawing together".into());
                }
                e
            } else {
                let made = switch_tab(ask, &mut s, e, &mut others, &mut tab_serial, || {
                    let mut n = engine::Engine::new(view::DOC_W, view::DOC_H);
                    n.together.waker = Some(win.waker());
                    n.together.offline = quit_after.is_some() || stats.is_some();
                    n.together.stats_on = stats.is_some();
                    n.gpu_link = Some(engine::GpuLink {
                        gpu: gpu.clone(),
                        comp: comp_cell.clone(),
                    });
                    n
                });
                if let Some(k) = comp_cell.borrow_mut().as_mut() {
                    k.forget_all();
                }
                let mut e = made;
                engine::frames::shown_again(&mut e);
                e.tick(&mut s, std::time::Instant::now());
                if let Some(c) = canvas.as_mut()
                    && (c.width, c.height) == (e.painter.width(), e.painter.height())
                {
                    c.upload_all(e.painter.rgba());
                }
                (s.view.doc_w, s.view.doc_h) = (e.painter.width(), e.painter.height());
                canvas_dirty = true;
                dirty = true;
                e
            };
            eng = Some(e);
        }
        tab_names(&mut s, &others);
        if let Some(text) = s.together.copy_out.take() {
            win.set_clipboard(&text);
        }
        if let Some(text) = s.copy_text.take() {
            win.set_clipboard(&text);
        }
        // updates: the timer's look, what the updater's thread found, what the card asked
        if let Some(u) = &mut updater {
            u.tick(s.settings.check_updates, &s.settings.skip_version);
            for h in u.heard() {
                update_ui::heard(&mut s, h);
                dirty = true;
            }
            for ask in std::mem::take(&mut s.update.asks) {
                dirty = true;
                carry_out_update(&mut s, u, ask);
            }
        } else {
            for ask in std::mem::take(&mut s.update.asks) {
                if ask == update_ui::UpdateAsk::Check {
                    s.update.checked = Some("This build doesn't look for updates.".into());
                }
            }
        }
        // the settings: what the interface keeps in its own places follows them, and a
        // change is kept (checks never write them)
        sync_settings(&mut s, &kept);
        if s.settings != kept {
            if !check {
                crate::settings::save(&s.settings);
            }
            kept = s.settings.clone();
            dirty = true;
        }
        if std::mem::take(&mut s.quit_now) {
            eprintln!("krayumi: quitting");
            win.close();
            // (closing to start the new version: it starts as this one leaves)
            if s.update.restarting {
                crate::update::start_new();
            }
            break;
        }
        if let Some(e) = &mut eng {
            let (up, re) = upload_picture(
                &gpu,
                e,
                &mut s,
                &mut canvas,
                &mut comp_cell.borrow_mut(),
                canvas_rect,
            )?;
            canvas_dirty |= up;
            resized_now |= re;
        }
        let mut undo_changed = false;
        if let Some(e) = &eng {
            let now = (e.painter.can_undo(), e.painter.can_redo());
            if now != (s.can_undo, s.can_redo) {
                (s.can_undo, s.can_redo) = now;
                undo_changed = true;
            }
        }
        // what the actions changed shows in this frame, not the next: the interface again
        // (a tool's box, Undo greyed…), and pixels just lifted
        if acted || undo_changed {
            if let Some(e) = &eng {
                sync_moving(&gpu, e, &mut s, &mut float_tex)?;
            }
            let again = ui.pass(&mut r, w, h, |f| {
                (mark, canvas_rect) = build(f, &mut s, w, h);
            });
            changed = again.or(changed);
            // (the actions this pass asked for wait for the next frame)
            dirty |= !s.actions.is_empty();
        }
        let (cw, ch) = (s.view.doc_w, s.view.doc_h);
        // the document, made once the card's size is known (the view fits it there)
        let new_canvas = canvas.is_none();
        if new_canvas {
            s.view.reset(canvas_rect);
            let mut e = engine::Engine::new(cw, ch);
            // drawing together: woken by the session's thread; a check never uses a relay
            e.together.waker = Some(win.waker());
            e.together.offline = quit_after.is_some() || stats.is_some();
            e.together.stats_on = stats.is_some();
            e.together.print_invite = true;
            e.together.auto = opts.together.clone();
            if let Some(n) = &opts.name {
                s.together.name = n.clone();
            }
            // set up (layers, drawings) before the first input reaches it; this may open a
            // project (the file named at start), so the picture takes the painter's size
            e.tick(&mut s, std::time::Instant::now());
            let (pw, ph) = (e.painter.width(), e.painter.height());
            if (pw, ph) != (cw, ch) {
                (s.view.doc_w, s.view.doc_h) = (pw, ph);
                s.view.reset(canvas_rect);
            }
            let mut c = Canvas::new(&gpu, pw, ph)?;
            c.set_p3(!e.space().is_srgb());
            c.upload_all(e.painter.rgba());
            canvas = Some(c);
            *comp_cell.borrow_mut() = compositor(&gpu, pw, ph);
            if let Some(k) = comp_cell.borrow_mut().as_mut() {
                k.set_p3_display(!e.space().is_srgb());
            }
            e.gpu_link = Some(engine::GpuLink {
                gpu: gpu.clone(),
                comp: comp_cell.clone(),
            });
            eng = Some(e);
        }
        // a document of another size (a project opened, a new one) whose picture hasn't
        // changed since (no upload went through the check above)
        if let Some(e) = &mut eng {
            let (up, re) = upload_picture(
                &gpu,
                e,
                &mut s,
                &mut canvas,
                &mut comp_cell.borrow_mut(),
                canvas_rect,
            )?;
            canvas_dirty |= up;
            resized_now |= re;
        }
        let resized = std::mem::take(&mut resized_now);
        if resized {
            // the interface (the view's quad) catches up next pass
            dirty = true;
        }
        // (the brush's outline moving is something to show)
        // (the pointer gone off the canvas onto a bar that doesn't change on hover: a frame
        // anyway, or the outline stays at the edge and the system's arrow stays hidden)
        let outline = std::mem::take(&mut cursor_moved)
            && (canvas::wants_cursor(&s, canvas_rect, cursor_at)
                || outline_shown
                || canvas::selecting(&s));
        if changed.is_none() && !new_canvas && !canvas_dirty && !resized && !outline {
            // input that had nothing to show (the pointer moving over the canvas before a
            // stroke) is done with: the next frame's input is what it shows (not counted
            // from the hover before the press, nor making the pacer think it came late)
            if drag == Drag::None {
                (oldest_input, events) = (None, 0);
            }
            continue;
        }
        canvas_dirty = false;
        // a stroke's samples that came while this frame was being made go in it too (they'd
        // wait a whole refresh otherwise); anything else they did shows next frame
        if drag == Drag::Engine {
            win.poll()?;
            // (what it notes for pacing is for the next frame, and reset at present)
            #[allow(unused_assignments)]
            {
                read_input!();
            }
            if let Some(e) = &mut eng {
                let (_, re) = upload_picture(
                    &gpu,
                    e,
                    &mut s,
                    &mut canvas,
                    &mut comp_cell.borrow_mut(),
                    canvas_rect,
                )?;
                resized_now |= re;
            }
        }
        // the brush's outline where the pointer is now (the newest input), and the system's
        // arrow hidden while it shows
        let outline_at = match drag {
            Drag::Size(x, y, _) => Some((x, y)),
            _ => cursor_at,
        };
        let over_ui = cursor_at.is_some_and(|(x, y)| ui.over_overlay(x, y));
        let mut outline_quads = canvas::cursor_quads(
            &s,
            canvas_rect,
            outline_at,
            drag == Drag::Engine,
            space || over_ui,
            ui.scale,
        );
        let select_badge = canvas::select_badge_quads(
            &s,
            canvas_rect,
            cursor_at,
            (shift, alt),
            space || over_ui,
            ui.scale,
        );
        // (the selection badge isn't the brush's outline: the system's arrow stays)
        let badge_only = outline_quads.is_empty();
        outline_quads.extend(select_badge);
        // (the left-right arrows over a timeline cel's edge)
        win.set_cursor_resize(ui.resize_cursor());
        win.set_cursor_hidden(
            !badge_only
                || (drag == Drag::Engine && canvas::wants_cursor(&s, canvas_rect, outline_at)),
        );
        outline_shown = !outline_quads.is_empty();
        let gpu_from = krayumi_window::clock::now_ns();
        let img = win.acquire(&gpu)?;
        let on_gpu = eng.as_ref().is_some_and(|e| e.frames.gpu.on);
        let p3 = eng.as_ref().is_some_and(|e| !e.space().is_srgb());
        sync_held(&gpu, &s, p3, &mut held_tex)?;
        let second = match float_tex.as_mut() {
            Some((c, _)) => Some(c),
            None => held_tex.as_mut().map(|(c, _)| c),
        };
        r.draw_composited(
            &gpu,
            img,
            ui.theme.paper,
            &with_cursor(ui.shown(), outline_quads),
            canvas.as_mut(),
            second,
            comp_cell.borrow_mut().as_mut().filter(|_| on_gpu),
        )?;
        // (checks: `KRAYUMI_SHOT=<file.png>` keeps the 90th frame as it was drawn, the window
        // seen or not; `KRAYUMI_SHOT_FRAME` picks another)
        shot_frame(&gpu, img, &mut shots);
        // playback: a new frame drawn at once is handed over when due (it was made ahead)
        // (the frame as playback's clock counts it: the scene's while the whole scene plays)
        let play_frame = eng
            .as_ref()
            .map_or(s.frame, |e| engine::frames::play_frame(e, &s));
        let moved_on = s.playing && play_frame != last_sheet_frame;
        let at_once = plan.is_none();
        let mut due_ns = None;
        // how long the frame was held back once made (not part of making it)
        let mut held_ns = 0u64;
        if moved_on && plan.is_none() {
            let made = krayumi_window::clock::now_ns().saturating_sub(work_from);
            play_work.push_back(made);
            if play_work.len() > 48 {
                play_work.pop_front();
            }
            if let Some(due) = eng.as_ref().and_then(engine::frames::play_due) {
                let now = std::time::Instant::now();
                due_ns = Some(if due >= now {
                    krayumi_window::clock::now_ns() + (due - now).as_nanos() as u64
                } else {
                    krayumi_window::clock::now_ns().saturating_sub((now - due).as_nanos() as u64)
                });
                let hold = due.checked_sub(lead_shown).unwrap_or(due);
                let wait = hold.saturating_duration_since(std::time::Instant::now());
                if !wait.is_zero() && wait < std::time::Duration::from_millis(50) {
                    held_ns = wait.as_nanos() as u64;
                    std::thread::sleep(wait);
                }
            }
        }
        if !s.playing {
            play_work.clear();
        }
        last_sheet_frame = play_frame;
        let frame = win.present()?;
        handed_at = krayumi_window::clock::now_ns();
        (view_moved, drew) = (false, false);

        let work_ns = krayumi_window::clock::now_ns()
            .saturating_sub(work_from)
            .saturating_sub(held_ns);
        pacer.drawn(
            frame,
            plan.take(),
            // (only frames input asked for: the startup's say nothing about drawing)
            (events > 0).then_some(work_ns),
        );
        drawn += 1;
        recs.push(FrameRec {
            frame,
            input: oldest_input.take(),
            events: std::mem::take(&mut events),
            drawn_ns: krayumi_window::clock::now_ns(),
            sheet_frame: play_frame,
            work_ns,
            gpu_ns: krayumi_window::clock::now_ns()
                .saturating_sub(gpu_from)
                .saturating_sub(held_ns),
            held_ns,
            wake_ns: woke.saturating_sub(work_from),
            pass_ns,
            asked_ns: asked as i64 - work_from as i64,
            doc: (s.view.doc_w, s.view.doc_h),
            doc_gen: s.doc_id,
            export: s.export_progress,
            shown_ns: None,
            at_once,
            due_ns,
        });
    }
    // the window's size, for the next start; the settings, written
    if !check {
        let (lw, lh) = win.logical_size();
        if !win.fullscreen() {
            crate::settings::WindowPlace {
                width: lw,
                height: lh,
                maximized: win.maximized(),
            }
            .save();
        }
        crate::settings::flush();
    }
    // (a session in progress ends: the others see this app leave)
    // (each remote edit's shown time: the first frame drawn after it went in)
    let shown_after = |ns: u64| {
        recs.iter()
            .find(|r| r.drawn_ns >= ns)
            .and_then(|r| r.shown_ns)
    };
    let together_stats = eng.as_ref().map_or_else(
        || "null".to_string(),
        |e| engine::together::stats_json(e, &s, &shown_after),
    );
    if let Some(e) = &mut eng {
        engine::together::leave(e, &mut s, None);
    }
    if let (Some(path), Some(e)) = (&opts.save_doc, &mut eng) {
        // (the painter's own picture catches up with what the GPU composited)
        engine::frames::catch_up(e, &s);
        e.painter.flush();
        save_png(path, e.painter.rgba(), s.view.doc_w, s.view.doc_h)?;
    }
    if let Some(path) = stats {
        let v = s.view;
        let opt = |v: Option<u64>| v.map_or("null".into(), |v| v.to_string());
        let frames: Vec<String> = recs
            .iter()
            .map(|r| {
                format!(
                    "{{\"frame\": {}, \"inputMs\": {}, \"receivedNs\": {}, \"events\": {}, \"drawnNs\": {}, \"shownNs\": {}, \"sheetFrame\": {}, \"workNs\": {}, \"gpuNs\": {}, \"wakeNs\": {}, \"passNs\": {}, \"askedNs\": {}, \"doc\": [{}, {}], \"docGen\": {}, \"export\": {}, \"dueNs\": {}, \"heldNs\": {}}}",
                    r.frame,
                    opt(r.input.map(|i| i.0 as u64)),
                    opt(r.input.map(|i| i.1)),
                    r.events,
                    r.drawn_ns,
                    opt(r.shown_ns),
                    r.sheet_frame,
                    r.work_ns,
                    r.gpu_ns,
                    r.wake_ns,
                    r.pass_ns,
                    r.asked_ns,
                    r.doc.0,
                    r.doc.1,
                    r.doc_gen,
                    r.export
                        .map_or("null".to_string(), |(d, n)| format!("[{d}, {n}]")),
                    opt(r.due_ns),
                    r.held_ns
                )
            })
            .collect();
        let layers: Vec<String> = s
            .layers
            .iter()
            .map(|l| {
                format!(
                    "{{\"name\": {:?}, \"visible\": {}, \"locked\": {}}}",
                    l.name, l.visible, l.locked
                )
            })
            .collect();
        let c = canvas_rect;
        // what the sound played (the silent output's buffers, in checks)
        let sound = eng.as_mut().map_or_else(
            || "null".to_string(),
            |e| e.sound.stats_json(s.sound.cut_start, s.fps),
        );
        let gpu_layers = comp_cell.borrow().as_ref().map_or("null".to_string(), |k| {
            format!(
                "{{\"on\": {}, \"gpuMiB\": {:.1}, \"tiles\": {}, \"sources\": {}, \"uploads\": {}}}",
                eng.as_ref().is_some_and(|e| e.frames.gpu.on),
                k.gpu_bytes() as f64 / (1 << 20) as f64,
                k.tiles_held(),
                k.sources_held(),
                k.uploads
            )
        });
        let fonts_joined = ui.fonts_joined.map_or("null".to_string(), |t| {
            format!(
                "{:.1}",
                t.saturating_duration_since(started).as_secs_f64() * 1e3
            )
        });
        let json = format!(
            "{{\"seconds\": {:.3}, \"fontsJoinedMs\": {fonts_joined}, \"gpuLayers\": {gpu_layers}, \"together\": {together_stats}, \"startupToFirstFrameMs\": {}, \"framesDrawn\": {drawn}, \"framesPresented\": {presented}, \"drawingLate\": {}, \"marginMs\": {:.2}, \"framesLate\": {}, \"coolDowns\": {},\n \"view\": {{\"zoom\": {}, \"angle\": {}, \"flip\": {}, \"pan\": [{}, {}], \"docSize\": [{}, {}]}},\n \"canvasRect\": [{}, {}, {}, {}],\n \"state\": {{\"workspace\": {:?}, \"tool\": \"{:?}\", \"activeLayer\": {}, \"frame\": {}, \"playing\": {}, \"colour\": {:?}, \"layers\": [{}]}},\n \"sound\": {},\n \"frames\": [\n  {}\n ]}}\n",
            started.elapsed().as_secs_f64(),
            first_shown.map_or("null".into(), |v| format!("{v:.1}")),
            pacer.drawing_late(),
            pacer.margin_ms(),
            pacer.late,
            pacer.cool_downs,
            v.zoom,
            v.angle,
            v.flip,
            v.pan.0,
            v.pan.1,
            v.doc_w,
            v.doc_h,
            c.x,
            c.y,
            c.w,
            c.h,
            s.workspace.name(),
            s.tool,
            s.active_layer,
            s.frame,
            s.playing,
            s.colour,
            layers.join(", "),
            sound,
            frames.join(",\n  ")
        );
        std::fs::write(path, json)?;
    }
    Ok(())
}

#[cfg(test)]
mod held_keys_tests {
    use super::held_after_key;
    use krayumi_window::Mods;

    fn mods(shift: bool, alt: bool, ctrl: bool) -> Mods {
        Mods {
            shift,
            alt,
            ctrl,
            ..Default::default()
        }
    }

    /// Shift, Alt and Ctrl held: their own keys say so; any other key pressed puts right one
    /// whose release never came (let go in another window, or taken by Settings waiting for
    /// a shortcut); a key let go says nothing.
    #[test]
    fn modifiers_held_come_right_again() {
        let none = mods(false, false, false);
        let mut held = (false, false, false);
        held = held_after_key(held, "Shift_L", true, none);
        assert_eq!(
            held,
            (true, false, false),
            "(its own mods are from before it)"
        );
        held = held_after_key(held, "Alt_L", true, mods(true, false, false));
        held = held_after_key(held, "Control_R", true, mods(true, true, false));
        assert_eq!(held, (true, true, true));
        held = held_after_key(held, "Shift_R", false, mods(true, true, true));
        assert_eq!(held, (false, true, true));
        // the releases of Alt and Ctrl lost: the next key says what's held
        held = held_after_key(held, "b", false, none);
        assert_eq!(held, (false, true, true), "a key let go says nothing");
        held = held_after_key(held, "b", true, none);
        assert_eq!(held, (false, false, false));
        // Shift held while a key is pressed: Shift held
        held = held_after_key(held, "z", true, mods(true, false, false));
        assert_eq!(held, (true, false, false));
    }
}

#[cfg(test)]
mod tab_tests {
    use super::*;
    use crate::shell::engine::{Phase, Sample};
    use tabs_ui::TabAsk;

    fn stroke(e: &mut engine::Engine, s: &mut State, y: f32) {
        let at = |e: &mut engine::Engine, s: &mut State, phase, x: f32, ms| {
            e.pointer(
                s,
                phase,
                Sample {
                    x,
                    y,
                    pressure: 0.8,
                    tilt: (0.0, 0.0),
                    ms,
                },
            )
        };
        at(e, s, Phase::Down, 40.0, 0);
        for i in 1..30 {
            at(e, s, Phase::Move, 40.0 + i as f32 * 8.0, i * 8);
        }
        at(e, s, Phase::Up, 280.0, 240);
        e.tick(s, std::time::Instant::now());
    }

    fn painted(e: &mut engine::Engine) -> usize {
        e.painter.flush();
        e.painter.rgba().chunks(4).filter(|p| p[0] < 200).count()
    }

    #[test]
    fn two_projects_keep_their_own_drawing_and_undo() {
        let mut s = State::blank(Default::default());
        s.workspace = crate::state::Workspace::Draw;
        let mut e = engine::Engine::new(400, 300);
        e.tick(&mut s, std::time::Instant::now());
        stroke(&mut e, &mut s, 100.0);
        let first = painted(&mut e);
        assert!(first > 0);
        let mut others = vec![None];
        let mut serial = 0;
        // a new tab: the start page, an empty engine; the first project kept aside
        let mut e = switch_tab(TabAsk::New, &mut s, e, &mut others, &mut serial, || {
            engine::Engine::new(400, 300)
        });
        e.tick(&mut s, std::time::Instant::now());
        assert_eq!(s.tabs.at, 1);
        assert_eq!(others.len(), 2);
        assert!(others[0].is_some() && others[1].is_none());
        assert!(s.home.shown, "a new tab starts on the start page");
        assert_ne!(s.doc_id, others[0].as_ref().unwrap().0.doc_id);
        assert_eq!(painted(&mut e), 0, "nothing of the first project");
        // draw in the second, then back to the first: its own picture
        s.home.shown = false;
        s.workspace = crate::state::Workspace::Draw;
        stroke(&mut e, &mut s, 200.0);
        stroke(&mut e, &mut s, 220.0);
        let second = painted(&mut e);
        assert!(second > first);
        let mut e = switch_tab(
            TabAsk::Show(0),
            &mut s,
            e,
            &mut others,
            &mut serial,
            || unreachable!(),
        );
        engine::frames::shown_again(&mut e);
        e.tick(&mut s, std::time::Instant::now());
        assert_eq!(s.tabs.at, 0);
        assert_eq!(painted(&mut e), first, "the first project as it was");
        // its own undo: one stroke to take back, and then none left
        e.apply(&mut s, &crate::state::Action::Undo);
        e.tick(&mut s, std::time::Instant::now());
        assert_eq!(painted(&mut e), 0);
        // the second still has both its strokes
        let mut e = switch_tab(
            TabAsk::Show(1),
            &mut s,
            e,
            &mut others,
            &mut serial,
            || unreachable!(),
        );
        engine::frames::shown_again(&mut e);
        e.tick(&mut s, std::time::Instant::now());
        assert_eq!(painted(&mut e), second);
        // closing it: the first shows again
        let e = switch_tab(
            TabAsk::Close(1),
            &mut s,
            e,
            &mut others,
            &mut serial,
            || unreachable!(),
        );
        assert_eq!(others.len(), 1);
        assert_eq!(s.tabs.at, 0);
        drop(e);
    }

    #[test]
    fn a_layer_dropped_on_another_tab_is_copied_there() {
        let mut s = State::blank(Default::default());
        s.workspace = crate::state::Workspace::Draw;
        let mut e = engine::Engine::new(400, 300);
        e.tick(&mut s, std::time::Instant::now());
        let mut others = vec![None];
        let mut serial = 0;
        // a second project (300 × 200), then back to the first and draw there
        let mut e = switch_tab(TabAsk::New, &mut s, e, &mut others, &mut serial, || {
            engine::Engine::new(300, 200)
        });
        e.tick(&mut s, std::time::Instant::now());
        let mut e = switch_tab(
            TabAsk::Show(0),
            &mut s,
            e,
            &mut others,
            &mut serial,
            || unreachable!(),
        );
        engine::frames::shown_again(&mut e);
        e.tick(&mut s, std::time::Instant::now());
        stroke(&mut e, &mut s, 100.0);
        let lid = e.painter.active_layer();
        let theirs = |o: &mut Vec<Option<(State, engine::Engine)>>| {
            let (_, te) = o[1].as_mut().unwrap();
            te.painter.layers().len()
        };
        let before = theirs(&mut others);
        assert!(send_layer(&mut e, &mut s, &mut others, lid, 1));
        assert_eq!(theirs(&mut others), before + 1, "a new layer there");
        assert!(others[1].as_ref().unwrap().0.project.unsaved);
        assert!(s.tabs.note.as_deref().unwrap().contains("went to"));
        // its pixels came (cut to the smaller canvas: the stroke at y 100 is inside it)
        let (_, te) = others[1].as_mut().unwrap();
        te.painter.flush();
        let id = te.painter.active_layer();
        assert!(te.painter.layer_rgba(id).chunks(4).any(|p| p[3] > 0));
        // here: nothing changed
        assert_eq!(e.painter.active_layer(), lid);
    }

    #[test]
    fn a_layer_is_fitted_to_another_canvas() {
        let rgba: Vec<u8> = (0..4 * 3 * 4).map(|i| i as u8).collect();
        let out = tabs_ui::fit_to(&rgba, 4, 3, 2, 5);
        assert_eq!(out.len(), 2 * 5 * 4);
        assert_eq!(&out[..8], &rgba[..8], "the top-left kept");
        assert!(out[3 * 2 * 4..].iter().all(|&b| b == 0), "below it: clear");
    }

    #[test]
    fn the_names_follow_each_project() {
        let mut s = State::blank(Default::default());
        s.project.name = "River".into();
        let mut b = State::blank(Default::default());
        b.project.name = "Forest".into();
        b.project.unsaved = true;
        let others = vec![Some((b, engine::Engine::new(64, 64))), None];
        s.tabs.at = 1;
        tab_names(&mut s, &others);
        let n: Vec<_> = s
            .tabs
            .names
            .iter()
            .map(|t| (t.name.as_str(), t.unsaved))
            .collect();
        assert_eq!(n, [("Forest", true), ("River", false)]);
    }
}
