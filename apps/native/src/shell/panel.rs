//! The side panel: a white card whose tabs and content change with the workspace.
//!
//! - Animate: Colour (the saturation/value field and the palette as round swatches),
//!   Brushes, Layer.
//! - Draw: Brushes (the brush list, size, opacity and steady lines), Colour, Layer.
//! - Colour: Colour (the palette as named swatches and the fill options), Brushes, Layer.
//! - Review: no tabs; the review notes and a field to add one.
//!
//! Brushes, palette colours and notes have right-click menus.

use krayumi_gpu::Quad;
use krayumi_ui::text::{Laid, Style};
use krayumi_ui::theme::{alpha, hex};
use krayumi_ui::ui::{Frame, Rect, id};

use crate::shell::engine::frames::Thumb;
use crate::state::{Action, Note, State, Workspace};

// (the theme's colours: light or dark, as Settings says)
fn tab_fg() -> [f32; 4] {
    krayumi_ui::theme::current().label
}
fn note() -> [f32; 4] {
    krayumi_ui::theme::current().note
}
fn paper() -> [f32; 4] {
    krayumi_ui::theme::current().paper
}
fn subtle() -> [f32; 4] {
    krayumi_ui::theme::current().subtle
}
fn tablist() -> [f32; 4] {
    krayumi_ui::theme::current().tablist
}

/// The card's padding and the gap between its parts.
const PAD: f32 = 16.0;
const GAP: f32 = 14.0;
/// a picked row's fill (a brush, a named colour, a layer, a note)
const RING: [f32; 4] = hex(0xFFD84D);
const CHECK_OFF: [f32; 4] = hex(0x8C8B92);
const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const LOCK: &str = "M6 11h12v9H6Z M8.5 11V8a3.5 3.5 0 0 1 7 0v3";

/// The right-click menus' names.
const COLOUR_MENU: &str = "panel/colour-menu";
const NOTE_MENU: &str = "panel/note-menu";
const LAYER_MENU: &str = "panel/layer-menu";
const GROUP_MENU: &str = "panel/group-menu";
const BLEND_MENU: &str = "panel/blend-menu";
/// A layer's menu: make it the reference (its lines keep colouring inside them), or not.
const REFERENCE_ITEM: &str = "Reference: colour inside its lines";
/// the blend modes the brush paints in (the Brushes panel's Mode)
const PAINT_BLEND_MENU: &str = "panel/paint-blend-menu";
const STAGE_MENU: &str = "panel/stage-menu";
const PALETTE_MENU: &str = "panel/palette-menu";

/// Where something was drawn this pass, for tests to aim at (nothing outside tests).
macro_rules! hit {
    ($s:expr, $r:expr, $($name:tt)*) => {{
        #[cfg(test)]
        $s.panel.hits.push((format!($($name)*), $r));
        #[cfg(not(test))]
        let _ = (&$s, $r);
    }};
}

/// This piece's own state (anything it needs that the rest of the app doesn't).
#[derive(Debug, Clone)]
pub struct PanelState {
    /// the brush's opacity, percent
    pub opacity: f32,
    /// the blend mode the brush paints in (each stroke laid over the layer as it was)
    pub paint_blend: brush::Blend,
    /// the palettes picked lately (up to ten), the one shown first (the Colour panel shows these)
    pub palette_recent: Vec<(usize, String)>,
    /// a tab being dragged to another place: its index (as `tabs_for` has it), where the
    /// press was, whether it has moved yet
    tab_drag: Option<(usize, f32, bool)>,
    /// the kind of brushes the quick ring's "Brush type" pop-up shows (its own: the
    /// Brushes tab's category and search stay as they are)
    pub ring_kind: String,
    /// the pop-up lists the kinds (its title clicked) instead of their brushes
    pub ring_kinds_open: bool,
    /// the brush library's picker (`shell/brushes_ui.rs`)
    pub picker: crate::shell::brushes_ui::Picker,
    /// the hex field's text (the colour's own while it isn't being typed in)
    pub hex: String,
    /// a drag on the panel's or the timeline's edge: where it began, and the size then
    pub edge: Option<(f32, f32)>,
    /// the colour field's hue, degrees (kept while the colour is a grey, which has none)
    pub hue: f32,
    /// the colour panel's harmony (of `palettes::HARMONIES`)
    pub harmony: usize,
    /// the canvas's card this pass, and a swatch being dragged out to it (its index, where
    /// the press was): let go over the drawing, it fills there (a colour drop)
    pub canvas: Rect,
    pub swatch_drag: Option<(usize, f32, f32)>,
    /// the Colour workspace's fill options
    pub close_gaps: bool,
    pub fill_under: bool,
    /// the picked review note (None: the first on the current frame)
    pub note: Option<usize>,
    /// the note being typed
    pub draft: String,
    /// layers picked together with Ctrl+click (their painter ids; the active one too)
    pub layer_picks: Vec<u32>,
    /// Review's comment mode (its button on the drawing): a click on the drawing leaves a
    /// note right there
    pub commenting: bool,
    /// where a note is being written on the drawing (document pixels), and its text
    pub comment_at: Option<(f32, f32)>,
    pub comment_draft: String,
    /// the exposure sheet (Animate's Sheet tab)
    pub sheet: Sheet,
    /// what the open right-click menu is for (a brush, colour, note or layer index, a
    /// group's id)
    menu_for: usize,
    /// the group picked in the layer list (its opacity shows instead of the layer's)
    pub group: Option<u32>,
    /// groups folded in the layer list
    pub collapsed: Vec<u32>,
    /// what's being renamed, the name typed so far, and whether the field is to take the
    /// keyboard when next drawn
    pub renaming: Option<Renaming>,
    rename_draft: String,
    rename_focus: bool,
    /// the last click on a layer row (its painter id; a group's header: minus its id, less
    /// one) and when, for double-clicks
    last_click: Option<(i64, std::time::Instant)>,
    /// a layer being dragged in the list, where it would land, and a drag that just ended
    drag: Option<LayerDrag>,
    drop_slot: Option<usize>,
    drag_ended: bool,
    /// the window (logical), to keep menus inside it
    pub screen: Rect,
    /// where the last right-click menu opened (tests aim at its items)
    #[cfg(test)]
    menu_at: Rect,
    #[cfg(test)]
    pub(crate) hits: Vec<(String, Rect)>,
}

impl Default for PanelState {
    fn default() -> Self {
        PanelState {
            opacity: 100.0,
            paint_blend: brush::Blend::Normal,
            palette_recent: Vec::new(),
            tab_drag: None,
            ring_kind: String::new(),
            ring_kinds_open: false,
            picker: Default::default(),
            hex: String::new(),
            edge: None,
            // the coral of the design's field
            hue: rgb_to_hsv(hex(0xE8492F))[0],
            harmony: 0,
            canvas: Rect::default(),
            swatch_drag: None,
            close_gaps: true,
            fill_under: true,
            note: None,
            draft: String::new(),
            layer_picks: Vec::new(),
            commenting: false,
            comment_at: None,
            comment_draft: String::new(),
            sheet: Sheet::default(),
            menu_for: 0,
            group: None,
            collapsed: Vec::new(),
            renaming: None,
            rename_draft: String::new(),
            rename_focus: false,
            last_click: None,
            drag: None,
            drop_slot: None,
            drag_ended: false,
            screen: Rect::default(),
            #[cfg(test)]
            menu_at: Rect::default(),
            #[cfg(test)]
            hits: Vec::new(),
        }
    }
}

/// What a tab shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Colour,
    Brushes,
    Layers,
    Notes,
    /// the exposure sheet
    Sheet,
    /// every step, to go back to
    History,
}

/// The exposure sheet's column picked: the action or dialogue notes, or a layer (its index).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetCol {
    #[default]
    Action,
    Dialogue,
    Layer(usize),
}

/// The exposure sheet's own state.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    /// the column picked (the row is the current frame); None until a cell is clicked
    pub col: Option<SheetCol>,
    /// a drawing number being typed
    pub typed: String,
    /// the first row shown
    pub top: u32,
    /// the note being written in the picked note cell
    pub note: String,
    /// what the sheet says (a number it doesn't know)
    pub message: String,
}

/// The panel's tabs in a workspace (none in Review).
pub fn tabs_for(w: Workspace) -> &'static [(&'static str, Content)] {
    match w {
        Workspace::Draw => &[
            ("Brushes", Content::Brushes),
            ("Colour", Content::Colour),
            ("Layer", Content::Layers),
            ("History", Content::History),
        ],
        Workspace::Animate => &[
            ("Colour", Content::Colour),
            ("Brushes", Content::Brushes),
            ("Layer", Content::Layers),
            ("Sheet", Content::Sheet),
            ("History", Content::History),
        ],
        Workspace::Colour => &[
            ("Colour", Content::Colour),
            ("Brushes", Content::Brushes),
            ("Layer", Content::Layers),
            ("History", Content::History),
        ],
        // (every tab)
        Workspace::Everything => &[
            ("Brushes", Content::Brushes),
            ("Colour", Content::Colour),
            ("Layer", Content::Layers),
            ("Sheet", Content::Sheet),
            ("History", Content::History),
        ],
        Workspace::Review => &[],
    }
}

/// The order the tabs show in (indices of `tabs_for`): as they were dragged to (Settings
/// keeps it), else the usual one.
pub fn tab_order(s: &State) -> Vec<usize> {
    let tabs = tabs_for(s.workspace);
    let mut order: Vec<usize> = Vec::new();
    for n in s
        .settings
        .panel_tabs
        .get(&format!("{:?}", s.workspace))
        .into_iter()
        .flatten()
    {
        if let Some(i) = tabs.iter().position(|t| t.0 == n)
            && !order.contains(&i)
        {
            order.push(i);
        }
    }
    for i in 0..tabs.len() {
        if !order.contains(&i) {
            order.push(i);
        }
    }
    order
}

/// What the panel shows now.
pub fn content(s: &State) -> Content {
    let tabs = tabs_for(s.workspace);
    if tabs.is_empty() {
        return Content::Notes;
    }
    tabs[s.panel_tab[s.workspace.index()].min(tabs.len() - 1)].1
}

pub fn build(f: &mut Frame, r: Rect, s: &mut State) {
    // (the reference beside the canvas is drawn before the panel: its own are kept)
    #[cfg(test)]
    s.panel.hits.retain(|(n, _)| n.starts_with("refs/side/"));
    // (the panel is built at the top level: what's left of it is the window)
    s.panel.screen = f.remaining();
    let t = f.theme();
    f.put(Quad::rect(r.x, r.y, r.w, r.h, t.card).radius(24.0));
    let inner = r.inset(PAD);
    let mut y = inner.y;
    let tabs = tabs_for(s.workspace);
    // the reference at the top, above the tabs ("corner": the current app's dock top)
    let refs = &s.settings.reference;
    if refs.shown && refs.place == "corner" {
        let h = crate::shell::refs::corner_height(s.panel.screen.h, inner.h);
        crate::shell::refs::corner(f, Rect::new(inner.x, y, inner.w, h), s);
        y += h + GAP;
    }
    if !tabs.is_empty() {
        let ws = s.workspace.index();
        let mut tab = s.panel_tab[ws].min(tabs.len() - 1);
        let order = tab_order(s);
        tab_bar(
            f,
            Rect::new(inner.x, y, inner.w, 44.0),
            tabs,
            &order,
            &mut tab,
            s,
        );
        s.panel_tab[ws] = tab;
        y += 44.0 + GAP;
    }
    let body = Rect::new(inner.x, y, inner.w, (inner.bottom() - y).max(0.0));
    match content(s) {
        Content::Colour if s.workspace == Workspace::Colour => named_palette(f, body, s),
        Content::Colour => colour_field(f, body, s),
        Content::Brushes => brushes(f, body, s),
        Content::Layers => layers(f, body, s),
        Content::Notes => notes(f, body, s),
        Content::Sheet => sheet(f, body, s),
        Content::History => crate::shell::history_ui::panel(f, body, s),
    }
    menus(f, s);
}

// ---- the tabs ----

fn tab_bar(
    f: &mut Frame,
    r: Rect,
    tabs: &[(&str, Content)],
    order: &[usize],
    picked: &mut usize,
    s: &mut State,
) {
    let t = f.theme();
    f.put(Quad::rect(r.x, r.y, r.w, r.h, tablist()).radius(14.0));
    let n = tabs.len() as f32;
    let room = r.w - 8.0 - 4.0 * (n - 1.0);
    // each tab as wide as its name and an equal share of what's left; smaller type when
    // the names don't fit at 13 px (six tabs in a narrow panel)
    let pad = 12.0;
    let widths = |f: &mut Frame, size: f32| -> Vec<f32> {
        tabs.iter()
            .map(|(l, _)| {
                f.lay_out(l, &Style::body(size, t.ink).weight(600), None)
                    .width
            })
            .collect()
    };
    let mut size = 13.0;
    let mut text = widths(f, size);
    let sum: f32 = text.iter().sum();
    if sum + pad * n > room {
        size = (13.0 * (room - pad * n) / sum).clamp(10.0, 13.0);
        text = widths(f, size);
    }
    let sum: f32 = text.iter().sum();
    let extra = ((room - sum) / n).max(0.0);
    // where each shows, in its order
    let mut rects = vec![Rect::default(); tabs.len()];
    let mut x = r.x + 4.0;
    for &i in order {
        let w = text[i] + extra;
        rects[i] = Rect::new(x, r.y + 4.0, w, 36.0);
        x += w + 4.0;
    }
    // a tab dragged along the bar goes where it's let go (Settings keeps the order)
    let p = f.pointer();
    let mut slot = None;
    if let Some((i, from, moved)) = s.panel.tab_drag {
        let moved = moved || (p.x - from).abs() > 6.0;
        if p.down {
            s.panel.tab_drag = Some((i, from, moved));
            if moved {
                // the place among the others: how many of their middles are left of it
                let k = order
                    .iter()
                    .filter(|&&j| j != i)
                    .filter(|&&j| rects[j].x + rects[j].w / 2.0 < p.x)
                    .count();
                slot = Some(k);
            }
        } else {
            s.panel.tab_drag = None;
            if moved {
                let k = order
                    .iter()
                    .filter(|&&j| j != i)
                    .filter(|&&j| rects[j].x + rects[j].w / 2.0 < p.x)
                    .count();
                let mut o: Vec<usize> = order.iter().copied().filter(|&j| j != i).collect();
                o.insert(k.min(o.len()), i);
                s.settings.panel_tabs.insert(
                    format!("{:?}", s.workspace),
                    o.iter().map(|&j| tabs[j].0.to_string()).collect(),
                );
                *picked = i;
            }
        }
    }
    let dragging = s.panel.tab_drag.filter(|d| d.2).map(|d| d.0);
    for &i in order {
        let label = tabs[i].0;
        let tr = rects[i];
        hit!(s, tr, "tab/{i}");
        let res = f.interact(id(&format!("panel/tab/{i}")), tr);
        if res.held && p.pressed {
            s.panel.tab_drag = Some((i, p.x, false));
        }
        if res.clicked {
            *picked = i;
        }
        let on = *picked == i;
        let faded = dragging == Some(i);
        if on {
            f.put(Quad::rect(tr.x, tr.y, tr.w, tr.h, t.card).radius(10.0));
        } else if res.hovered {
            f.put(Quad::rect(tr.x, tr.y, tr.w, tr.h, alpha(t.card, 0.5)).radius(10.0));
        }
        let fg = if on { t.ink } else { tab_fg() };
        let fg = if faded { alpha(fg, 0.4) } else { fg };
        let laid = f.lay_out(label, &Style::body(size, fg).weight(600), None);
        f.put_text(
            &laid,
            tr.x + (tr.w - laid.width) / 2.0,
            tr.y + (tr.h - laid.height) / 2.0,
        );
    }
    // where it would go: a coral line between two tabs
    if let (Some(k), Some(i)) = (slot, dragging) {
        let others: Vec<usize> = order.iter().copied().filter(|&j| j != i).collect();
        let lx = match others.get(k) {
            Some(&j) => rects[j].x - 2.0,
            None => others.last().map_or(r.x + 4.0, |&j| rects[j].right() + 2.0),
        };
        f.put(Quad::rect(lx - 1.5, r.y + 6.0, 3.0, 32.0, t.coral).radius(1.5));
    }
}

// ---- shared parts ----

/// A heading (the display face, 17 px) with a quiet note on its right; returns its height.
fn heading(f: &mut Frame, x: f32, y: f32, w: f32, text: &str, note: &str) -> f32 {
    let t = f.theme();
    let h = f.lay_out(text, &Style::display(17.0, t.ink), None);
    let n = f.lay_out(note, &Style::body(12.0, subtle()).weight(600), None);
    let height = h.height.max(n.height);
    f.put_text(&h, x, y + height - h.height);
    // the note's baseline near the heading's
    f.put_text(&n, x + w - n.width, y + height - n.height - 1.0);
    height
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// A quiet line at the foot of the panel; returns where it starts.
fn footer(f: &mut Frame, body: Rect, text: &str) -> f32 {
    let mut st = Style::body(12.0, subtle());
    st.line_height = 1.5;
    let laid = f.lay_out(text, &st, Some(body.w));
    let y = body.bottom() - laid.height;
    f.put_text(&laid, body.x, y);
    y
}

/// A list in `area`, `content_h(width)` tall: drawn as is when it fits, in a scroll area
/// when not. `draw` gets the list's rectangle (moved by the scroll).
fn list(
    f: &mut Frame,
    name: &str,
    area: Rect,
    content_h: impl Fn(&mut Frame, f32) -> f32,
    draw: impl FnOnce(&mut Frame, Rect),
) {
    let h = content_h(f, area.w);
    if h <= area.h + 0.5 {
        draw(f, Rect::new(area.x, area.y, area.w, h));
        return;
    }
    // the scroll area keeps 10 px on the right for its bar
    let h = content_h(f, area.w - 10.0);
    f.column_in(area, 0.0, |f| {
        f.scroll_area(name, area.h, h, |f| {
            let r = f.alloc(0.0, h);
            draw(f, r);
        })
    });
}

/// A slider as the design's: a label and its value above a coral track. Returns whether
/// the value changed.
#[allow(clippy::too_many_arguments)]
fn slider(
    f: &mut Frame,
    name: &str,
    r: Rect,
    label: &str,
    shown: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
) -> bool {
    let t = f.theme();
    let l = f.lay_out(label, &Style::body(13.0, t.ink).weight(600), None);
    let v = f.lay_out(shown, &Style::body(13.0, subtle()).weight(600), None);
    f.put_text(&l, r.x, r.y);
    f.put_text(&v, r.right() - v.width, r.y);
    let track = Rect::new(r.x, r.y + l.height + 6.0, r.w, 20.0);
    let res = f.interact(id(name), track);
    let mut changed = false;
    let k = 16.0;
    if res.held {
        let u = ((f.pointer().x - track.x - k / 2.0) / (track.w - k)).clamp(0.0, 1.0);
        let nv = ((min + u * (max - min)) / step).round() * step;
        if nv != *value {
            *value = nv;
            changed = true;
        }
    }
    let u = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let cy = track.y + track.h / 2.0;
    let kx = track.x + k / 2.0 + (track.w - k) * u;
    f.put(Quad::rect(track.x, cy - 2.5, track.w, 5.0, t.line).radius(2.5));
    f.put(Quad::rect(track.x, cy - 2.5, kx - track.x, 5.0, t.coral).radius(2.5));
    let k = if res.held || res.hovered { 18.0 } else { k };
    f.put(Quad::rect(kx - k / 2.0, cy - k / 2.0, k, k, t.coral).radius(k / 2.0));
    changed
}

/// The height of a slider with its label.
fn slider_height(f: &mut Frame) -> f32 {
    let t = f.theme();
    f.lay_out("Size", &Style::body(13.0, t.ink).weight(600), None)
        .height
        + 6.0
        + 20.0
}

/// A label with a checkbox on its right; clicking the row flips it.
fn checkbox(f: &mut Frame, name: &str, r: Rect, label: &str, on: &mut bool) -> bool {
    let t = f.theme();
    let res = f.interact(id(name), r);
    if res.clicked {
        *on = !*on;
    }
    let l = f.lay_out(label, &Style::body(13.0, t.ink).weight(600), None);
    f.put_text(&l, r.x, r.y + (r.h - l.height) / 2.0);
    let b = Rect::new(r.right() - 20.0, r.y + (r.h - 20.0) / 2.0, 20.0, 20.0);
    if *on {
        f.put(Quad::rect(b.x, b.y, b.w, b.h, t.coral).radius(4.0));
        f.icon(CHECK, b.x + 2.0, b.y + 2.0, 16.0, t.card);
    } else {
        let border = if res.hovered { t.ink } else { CHECK_OFF };
        f.put(
            Quad::rect(b.x, b.y, b.w, b.h, t.card)
                .radius(4.0)
                .border(1.5, border),
        );
    }
    res.clicked
}

/// A dark button (Post, New layer); returns whether it was clicked.
fn dark_button(f: &mut Frame, name: &str, r: Rect, text: &str) -> bool {
    let t = f.theme();
    let res = f.interact(id(name), r);
    let fill = if res.held {
        mix(t.ink, t.card, 0.25)
    } else if res.hovered {
        mix(t.ink, t.card, 0.12)
    } else {
        t.ink
    };
    f.put(Quad::rect(r.x, r.y, r.w, r.h, fill).radius(10.0));
    let l = f.lay_out(text, &Style::body(13.0, t.on_ink).weight(600), None);
    f.put_text(
        &l,
        r.x + (r.w - l.width) / 2.0,
        r.y + (r.h - l.height) / 2.0,
    );
    res.clicked
}

// ---- Colour ----

/// The colour field (saturation across, value up) and the palette as round swatches.
fn colour_field(f: &mut Frame, body: Rect, s: &mut State) {
    let t = f.theme();
    // Square / Wheel, and the wheel's gamut mask
    let top = body.y + crate::shell::gamut_ui::mode_row(f, body.x, body.y, body.w, s) + GAP;
    if s.settings.colour_wheel {
        // (room left for the hex code, the harmony and a row of the palette under it)
        let room = body.bottom() - top - 200.0;
        let h = crate::shell::gamut_ui::wheel(f, body.x, top, body.w, room, s);
        colour_rest(f, body, top + h + GAP, s);
        return;
    }
    let field = Rect::new(body.x, top, body.w, 120.0);
    hit!(s, field, "field");
    let res = f.interact(id("panel/field"), field);
    let [h0, sat0, val0] = rgb_to_hsv(s.colour);
    if sat0 > 0.25 && val0 > 0.2 {
        s.panel.hue = h0;
    }
    if res.held {
        let p = f.pointer();
        let sat = ((p.x - field.x) / field.w).clamp(0.0, 1.0);
        let val = 1.0 - ((p.y - field.y) / field.h).clamp(0.0, 1.0);
        let c = hsv_to_rgb(s.panel.hue, sat, val);
        if c != s.colour {
            s.colour = c;
            s.colour_name = hex_name(c);
        }
    }
    draw_field(f, field, s.panel.hue);
    // where the colour is in the field
    let [_, sat, val] = rgb_to_hsv(s.colour);
    let (kx, ky) = (field.x + sat * field.w, field.y + (1.0 - val) * field.h);
    let (kx, ky) = (
        kx.clamp(field.x + 9.0, field.right() - 9.0),
        ky.clamp(field.y + 9.0, field.bottom() - 9.0),
    );
    let k = 16.0;
    f.put(
        Quad::rect(kx - k / 2.0, ky - k / 2.0, k, k, s.colour)
            .radius(k / 2.0)
            .border(3.0, t.card),
    );
    f.put(
        Quad::rect(
            kx - k / 2.0 - 1.0,
            ky - k / 2.0 - 1.0,
            k + 2.0,
            k + 2.0,
            [0.0; 4],
        )
        .radius(k / 2.0 + 1.0)
        .border(1.0, alpha(t.ink, 0.3)),
    );

    colour_rest(f, body, field.bottom() + GAP, s);
}

/// The Colour tab under its field or wheel: the hex code, the harmony, the palettes.
fn colour_rest(f: &mut Frame, body: Rect, y: f32, s: &mut State) {
    let t = f.theme();
    let mut y = y;
    y += hex_row(f, body.x, y, body.w, s) + GAP;
    y += harmony_row(f, body.x, y, body.w, s) + GAP;
    let n = s.palette.len();
    y += palette_heading(f, body.x, y, body.w, s) + GAP;
    // six to a row, 8 apart, round
    let gap = 8.0;
    let rows = n.div_ceil(6);
    let area = Rect::new(body.x, y, body.w, (body.bottom() - y).max(0.0));
    let side = move |w: f32| (w - 5.0 * gap) / 6.0;
    // then the palettes picked before it (Settings' count in all), the oldest going first
    let others = recent_palettes(s);
    let counts: Vec<usize> = others.iter().map(|&i| s.palettes[i].1.len()).collect();
    let (small_d, small_gap, head_h) = (24.0f32, 6.0f32, 24.0f32);
    let per_row = move |w: f32| (((w + small_gap) / (small_d + small_gap)).floor() as usize).max(1);
    let others_h = move |w: f32| -> f32 {
        counts
            .iter()
            .map(|&c| {
                let r = c.div_ceil(per_row(w)).max(1) as f32;
                GAP + head_h + 4.0 + r * (small_d + small_gap) - small_gap
            })
            .sum()
    };
    list(
        f,
        "panel/swatches",
        area,
        |_, w| (rows as f32 * (side(w) + gap) - gap).max(0.0) + others_h(w),
        |f, r| {
            let d = side(r.w);
            for i in 0..n {
                let (col, row) = ((i % 6) as f32, (i / 6) as f32);
                let sr = Rect::new(r.x + col * (d + gap), r.y + row * (d + gap), d, d);
                swatch_round(f, sr, i, s);
            }
            let mut y = r.y + (rows as f32 * (d + gap) - gap).max(0.0);
            for &pi in &others {
                y += GAP;
                other_palette(f, Rect::new(r.x, y, r.w, head_h), pi, s);
                y += head_h + 4.0;
                let k = per_row(r.w);
                let cols: Vec<(String, [f32; 4])> = s.palettes[pi].1.clone();
                for (ci, (cname, col)) in cols.iter().enumerate() {
                    let (cx, cy) = ((ci % k) as f32, (ci / k) as f32);
                    let sr = Rect::new(
                        r.x + cx * (small_d + small_gap),
                        y + cy * (small_d + small_gap),
                        small_d,
                        small_d,
                    );
                    let wid = id(&format!("panel/other/{pi}/{ci}"));
                    let res = f.interact(wid, sr);
                    f.put(
                        Quad::rect(sr.x, sr.y, sr.w, sr.h, *col)
                            .radius(small_d / 2.0)
                            .border(if res.hovered { 2.0 } else { 1.0 }, alpha(t.ink, 0.25)),
                    );
                    if res.hovered {
                        f.tooltip(wid, cname, sr);
                    }
                    if res.clicked {
                        s.colour = *col;
                        s.colour_name = cname.clone();
                    }
                }
                let rws = cols.len().div_ceil(k).max(1) as f32;
                y += rws * (small_d + small_gap) - small_gap;
            }
        },
    );
}

/// The palettes the Colour panel shows under the one picked: those picked before it, the
/// latest first, up to Settings' count in all (another picked: the oldest goes).
fn recent_palettes(s: &mut State) -> Vec<usize> {
    let n = s.palettes.len();
    let at = s.palette_at;
    let keep = s.settings.palettes_shown.clamp(1, 10) as usize;
    // (each kept with its name: one deleted, or another project's, no longer matches)
    let names: Vec<String> = s.palettes.iter().map(|p| p.0.clone()).collect();
    let rec = &mut s.panel.palette_recent;
    // a palette deleted: those after it moved down one
    if rec.iter().any(|(i, nm)| names.get(*i) != Some(nm)) {
        for e in rec.iter_mut() {
            if names.get(e.0) != Some(&e.1) && e.0 > 0 && names.get(e.0 - 1) == Some(&e.1) {
                e.0 -= 1;
            }
        }
    }
    rec.retain(|(i, nm)| *i < n && *i != at && names.get(*i) == Some(nm));
    if n > 0 {
        let a = at.min(n - 1);
        rec.insert(0, (a, names[a].clone()));
    }
    rec.truncate(keep);
    rec.iter().skip(1).map(|e| e.0).collect()
}

/// An earlier palette's name: a click shows it as the one picked (its colours to change).
fn other_palette(f: &mut Frame, r: Rect, pi: usize, s: &mut State) {
    let t = f.theme();
    let wid = id(&format!("panel/other/{pi}"));
    let res = f.interact(wid, r);
    let name = s.palettes[pi].0.clone();
    let (_, l) = crate::shell::header::fit_text(
        f,
        &name,
        &Style::body(13.0, if res.hovered { t.coral } else { t.ink }).weight(700),
        r.w - 90.0,
    );
    f.put_text(&l, r.x, r.y + (r.h - l.height) / 2.0);
    let c = f.lay_out(
        &count(s.palettes[pi].1.len(), "colour"),
        &Style::body(12.0, subtle()).weight(600),
        None,
    );
    f.put_text(&c, r.right() - c.width, r.y + (r.h - c.height) / 2.0);
    if res.hovered {
        f.tooltip(wid, "Show this palette", r);
    }
    if res.clicked {
        s.actions.push(Action::Other(format!("Palette: pick {pi}")));
    }
}

/// The palette's heading: its name (a field while it's renamed), ‹ › to the other palettes,
/// and its menu (⋯, or a right-click): add the colour, a new palette, rename, one from a
/// picture, delete.
fn palette_heading(f: &mut Frame, x: f32, y: f32, w: f32, s: &mut State) -> f32 {
    let t = f.theme();
    let h = 30.0;
    let row = Rect::new(x, y, w, h);
    let bw = 30.0;
    let menu = Rect::new(row.right() - bw, y, bw, h);
    let many = s.palettes.len() > 1;
    let arrows = if many { 2.0 * bw + 4.0 } else { 0.0 };
    let name_r = Rect::new(x, y, w - bw - arrows - 8.0, h);
    // (a colour of it is renamed here too: the swatches are small)
    if let Some(what @ (Renaming::Palette | Renaming::Colour(_))) = s.panel.renaming {
        rename_field(f, s, what, name_r);
    } else {
        let res = f.interact(id("panel/palette-name"), name_r);
        context_menu(f, s, PALETTE_MENU, name_r, 0, res.context);
        let l = f.lay_out(
            &s.palette_name,
            &Style::display(17.0, t.ink),
            Some(name_r.w),
        );
        f.put_text(&l, x, y + (h - l.height) / 2.0);
    }
    let small = |f: &mut Frame, name: &str, r: Rect, text: &str| -> (bool, bool) {
        let res = f.interact(id(name), r);
        let bg = if res.hovered {
            alpha(t.ink, 0.1)
        } else {
            alpha(t.ink, 0.05)
        };
        f.put(Quad::rect(r.x, r.y, r.w, r.h, bg).radius(8.0));
        let l = f.lay_out(text, &Style::body(15.0, t.ink).weight(700), None);
        f.put_text(
            &l,
            r.x + (r.w - l.width) / 2.0,
            r.y + (r.h - l.height) / 2.0,
        );
        (res.clicked, res.context)
    };
    if many {
        let prev = Rect::new(menu.x - 2.0 * bw - 4.0, y, bw, h);
        let next = Rect::new(menu.x - bw - 2.0, y, bw, h);
        hit!(s, prev, "palette-previous");
        hit!(s, next, "palette-next");
        if small(f, "panel/palette-prev", prev, "‹").0 {
            s.actions.push(Action::Other("Palette: previous".into()));
        }
        if small(f, "panel/palette-next", next, "›").0 {
            s.actions.push(Action::Other("Palette: next".into()));
        }
    }
    hit!(s, menu, "palette-menu");
    let (clicked, ctx) = small(f, "panel/palette-menu-button", menu, "⋯");
    context_menu(f, s, PALETTE_MENU, menu, 0, clicked || ctx);
    // which of how many, and how many colours
    let note = format!(
        "{}{}",
        count(s.palette.len(), "colour"),
        if many {
            format!(" · {} of {}", s.palette_at + 1, s.palettes.len())
        } else {
            String::new()
        }
    );
    let n = f.lay_out(&note, &Style::body(12.0, subtle()).weight(600), None);
    f.put_text(&n, x, y + h + 2.0);
    h + 2.0 + n.height
}

/// The colour as hex (typed: it's the colour as soon as it's six digits, as the current
/// app's), and the colours painted with lately (a click paints with one). Returns its height.
fn hex_row(f: &mut Frame, x: f32, y: f32, w: f32, s: &mut State) -> f32 {
    let t = f.theme();
    let h = t.control_height;
    // the colour now
    let chip = Rect::new(x, y + (h - 28.0) / 2.0, 28.0, 28.0);
    f.put(
        Quad::rect(chip.x, chip.y, chip.w, chip.h, s.colour)
            .radius(14.0)
            .border(1.0, alpha(t.ink, 0.25)),
    );
    let name = "panel/hex";
    if !f.has_focus(name) {
        s.panel.hex = hex_name(s.colour);
    }
    let mut v = std::mem::take(&mut s.panel.hex);
    let fw = 100.0;
    let fr = Rect::new(chip.right() + 8.0, y, fw, h);
    hit!(s, fr, "hex");
    let mut changed = false;
    f.row_in(fr, 0.0, |f| {
        changed = f.text_field(name, &mut v, "#rrggbb", fw).changed;
    });
    if v.chars().count() > 7 {
        v = v.chars().take(7).collect();
    }
    if changed && let Some(c) = crate::settings::parse_hex(&v) {
        let c = [c[0], c[1], c[2], 1.0];
        if c != s.colour {
            s.colour = c;
            s.colour_name = hex_name(c);
        }
    }
    if f.has_focus(name) && (f.take_key("Return", false) || f.take_key("KP_Enter", false)) {
        f.unfocus();
    }
    s.panel.hex = v;
    // Pick from screen: a colour from anywhere, other apps' windows too
    let pr = Rect::new(fr.right() + 8.0, y + (h - 34.0) / 2.0, 34.0, 34.0);
    hit!(s, pr, "pick-screen");
    let picking = s.screen_pick.is_some();
    let mut pressed = false;
    f.row_in(pr, 0.0, |f| {
        pressed = f
            .icon_button(
                "panel/pick-screen",
                crate::shell::tools::EYEDROPPER,
                "Pick from screen (Shift+I): a colour from anywhere, other apps too",
                picking,
                false,
            )
            .clicked;
    });
    if pressed {
        crate::shell::engine::pick_from_screen(s);
    }
    // the recent colours, after it
    let recent = s.settings.recent_colours.clone();
    let mut sx = pr.right() + 10.0;
    let d = 24.0;
    if !recent.is_empty() {
        let l = f.lay_out("Recent", &Style::body(11.0, subtle()).weight(600), None);
        // (the label only where it leaves room for the colours: they come first)
        let dots = recent.len().min(3) as f32 * (d + 6.0);
        if sx + l.width + 8.0 + dots <= x + w {
            f.put_text(&l, sx, y + (h - l.height) / 2.0);
            sx += l.width + 8.0;
        }
    }
    for (k, c) in recent.iter().enumerate() {
        if sx + d > x + w {
            break;
        }
        let Some(rgb) = crate::settings::parse_hex(c) else {
            continue;
        };
        let col = [rgb[0], rgb[1], rgb[2], 1.0];
        let r = Rect::new(sx, y + (h - d) / 2.0, d, d);
        hit!(s, r, "recent/{k}");
        let res = f.interact(id(&format!("panel/recent/{k}")), r);
        f.put(
            Quad::rect(r.x, r.y, r.w, r.h, col)
                .radius(d / 2.0)
                .border(if res.hovered { 2.0 } else { 1.0 }, alpha(t.ink, 0.25)),
        );
        if res.hovered {
            f.tooltip(id(&format!("panel/recent/{k}")), c, r);
        }
        if res.clicked {
            s.colour = col;
            s.colour_name = hex_name(col);
        }
        sx += d + 5.0;
    }
    h
}

/// The colours that go with the one painted with (the current app's harmonies): the kind
/// (a click: the next one), then the colours, a click paints with one.
fn harmony_row(f: &mut Frame, x: f32, y: f32, w: f32, s: &mut State) -> f32 {
    use crate::shell::palettes::{HARMONIES, harmony};
    let t = f.theme();
    let h = 28.0;
    let (_, name, _) = HARMONIES[s.panel.harmony % HARMONIES.len()];
    let label = format!("{name} ›");
    let l = f.lay_out(&label, &Style::body(12.0, t.ink).weight(600), None);
    let kr = Rect::new(x, y, l.width + 16.0, h);
    hit!(s, kr, "harmony-kind");
    let res = f.interact(id("panel/harmony-kind"), kr);
    let bg = if res.hovered {
        alpha(t.ink, 0.1)
    } else {
        alpha(t.ink, 0.05)
    };
    f.put(Quad::rect(kr.x, kr.y, kr.w, kr.h, bg).radius(8.0));
    f.put_text(&l, kr.x + 8.0, kr.y + (h - l.height) / 2.0);
    if res.clicked {
        s.panel.harmony = (s.panel.harmony + 1) % HARMONIES.len();
    }
    let c = s.colour.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let kind = HARMONIES[s.panel.harmony % HARMONIES.len()].0;
    let mut sx = kr.right() + 8.0;
    for (k, hc) in harmony([c[0], c[1], c[2]], kind).into_iter().enumerate() {
        if sx + h > x + w {
            break;
        }
        let r = Rect::new(sx, y, h, h);
        hit!(s, r, "harmony/{k}");
        let col = [
            hc[0] as f32 / 255.0,
            hc[1] as f32 / 255.0,
            hc[2] as f32 / 255.0,
            1.0,
        ];
        let res = f.interact(id(&format!("panel/harmony/{k}")), r);
        f.put(
            Quad::rect(r.x, r.y, r.w, r.h, col)
                .radius(h / 2.0)
                .border(if res.hovered { 2.0 } else { 1.0 }, alpha(t.ink, 0.25)),
        );
        if res.clicked {
            s.colour = col;
            s.colour_name = hex_name(col);
        }
        sx += h + 6.0;
    }
    h
}

/// The saturation/value field at `hue`: white to the hue left to right, then clear to black
/// top to bottom (two gradients, as the design's CSS), with rounded corners.
fn draw_field(f: &mut Frame, r: Rect, hue: f32) {
    let radius = 18.0;
    let pure = hsv_to_rgb(hue, 1.0, 1.0);
    f.put(Quad::gradient(r.x, r.y, r.w, r.h, hex(0xFFFFFF), pure, (1.0, 0.0)).radius(radius));
    f.put(
        Quad::gradient(
            r.x,
            r.y,
            r.w,
            r.h,
            alpha(hex(0x000000), 0.0),
            hex(0x000000),
            (0.0, 1.0),
        )
        .radius(radius),
    );
}

/// A round palette swatch; the picked one ringed.
fn swatch_round(f: &mut Frame, r: Rect, i: usize, s: &mut State) {
    let t = f.theme();
    hit!(s, r, "swatch/{i}");
    let res = f.interact(id(&format!("panel/swatch/{i}")), r);
    context_menu(f, s, COLOUR_MENU, r, i, res.context);
    if res.clicked {
        pick_colour(s, i);
    }
    swatch_dragged(f, s, i, res.held);
    let (cname, c) = &s.palette[i];
    let on = *cname == s.colour_name && *c == s.colour;
    let q = Quad::rect(r.x, r.y, r.w, r.h, *c).radius(r.w / 2.0);
    if on {
        f.put(q.border(3.0, RING));
    } else {
        f.put(q.border(1.0, alpha(t.ink, 0.15)));
        if res.hovered {
            f.put(
                Quad::rect(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, [0.0; 4])
                    .radius(r.w / 2.0 + 2.0)
                    .border(2.0, alpha(t.ink, 0.2)),
            );
        }
    }
}

/// A swatch dragged out of the panel: it follows the pointer, and let go over the drawing
/// the colour fills there (the current app's ColorDrop).
fn swatch_dragged(f: &mut Frame, s: &mut State, i: usize, held: bool) {
    let p = f.pointer();
    match s.panel.swatch_drag {
        None if held && p.pressed => s.panel.swatch_drag = Some((i, p.x, p.y)),
        Some((k, x0, y0)) if k == i => {
            let far = (p.x - x0).hypot(p.y - y0) > 8.0;
            if held {
                if far && i < s.palette.len() {
                    let c = s.palette[i].1;
                    f.overlay(|f| {
                        let t = f.theme();
                        f.put(
                            Quad::rect(p.x - 14.0, p.y - 14.0, 28.0, 28.0, c)
                                .radius(14.0)
                                .border(2.0, t.card)
                                .shadow(8.0),
                        );
                    });
                }
            } else {
                s.panel.swatch_drag = None;
                let card = s.panel.canvas;
                if far && card.contains(p.x, p.y) && i < s.palette.len() {
                    let (dx, dy) = s.view.to_doc(card.inset(12.0), p.x, p.y);
                    let [r, g, b, a] = s.palette[i].1;
                    s.actions.push(Action::Other(format!(
                        "Colour drop: {r} {g} {b} {a} {dx} {dy}"
                    )));
                }
            }
        }
        _ => {}
    }
}

fn pick_colour(s: &mut State, i: usize) {
    let (name, c) = s.palette[i].clone();
    s.colour = c;
    s.colour_name = name;
}

/// The Colour workspace's palette: named swatches two to a row, the fill options, a hint.
fn named_palette(f: &mut Frame, body: Rect, s: &mut State) {
    let t = f.theme();
    let n = s.palette.len();
    let mut y = body.y;
    y += palette_heading(f, body.x, y, body.w, s) + GAP;
    // from the foot: the hint, then the two options above it
    let foot = footer(
        f,
        body,
        "Right-click a colour to rename it, change it or delete it; ⋯ for the palettes.",
    );
    let opt_h = 24.0;
    let (gap, row_h) = (6.0, 44.0);
    let rows = n.div_ceil(2);
    let grid_h = rows as f32 * (row_h + gap) - gap;
    // the options right under the grid (the grid scrolls when they'd meet the hint)
    let room = foot - GAP - 2.0 * opt_h - GAP - GAP - y;
    let list_h = grid_h.min(room).max(0.0);
    let opts_y = y + list_h + GAP;
    let o1 = Rect::new(body.x, opts_y, body.w, opt_h);
    hit!(s, o1, "close-gaps");
    let mut close = s.panel.close_gaps;
    if checkbox(f, "panel/close-gaps", o1, "Close small gaps", &mut close) {
        s.actions
            .push(Action::Other(format!("Close small gaps: {close}")));
    }
    s.panel.close_gaps = close;
    let o2 = Rect::new(body.x, opts_y + opt_h + GAP, body.w, opt_h);
    let mut under = s.panel.fill_under;
    if checkbox(
        f,
        "panel/fill-under",
        o2,
        "Fill under the lines",
        &mut under,
    ) {
        s.actions
            .push(Action::Other(format!("Fill under the lines: {under}")));
    }
    s.panel.fill_under = under;

    let area = Rect::new(body.x, y, body.w, list_h);
    list(
        f,
        "panel/named",
        area,
        |_, _| rows as f32 * (row_h + gap) - gap,
        |f, r| {
            let w = (r.w - gap) / 2.0;
            for i in 0..n {
                let (col, row) = ((i % 2) as f32, (i / 2) as f32);
                let sr = Rect::new(r.x + col * (w + gap), r.y + row * (row_h + gap), w, row_h);
                hit!(s, sr, "named/{i}");
                let res = f.interact(id(&format!("panel/named/{i}")), sr);
                context_menu(f, s, COLOUR_MENU, sr, i, res.context);
                swatch_dragged(f, s, i, res.held);
                if res.clicked {
                    pick_colour(s, i);
                }
                let (cname, c) = &s.palette[i];
                let on = *cname == s.colour_name && *c == s.colour;
                if on {
                    f.put(Quad::rect(sr.x, sr.y, sr.w, sr.h, paper()).radius(12.0));
                } else if res.hovered {
                    f.put(Quad::rect(sr.x, sr.y, sr.w, sr.h, alpha(paper(), 0.6)).radius(12.0));
                }
                let d = 26.0;
                f.put(
                    Quad::rect(sr.x + 8.0, sr.y + (row_h - d) / 2.0, d, d, *c)
                        .radius(d / 2.0)
                        .border(1.0, alpha(t.ink, 0.15)),
                );
                let l = f.lay_out(
                    cname,
                    &Style::body(12.0, t.ink).weight(600),
                    Some(sr.w - 50.0),
                );
                f.put_text(&l, sr.x + 8.0 + d + 8.0, sr.y + (row_h - l.height) / 2.0);
            }
        },
    );
}

// ---- Brushes ----

fn brushes(f: &mut Frame, body: Rect, s: &mut State) {
    // (a short panel, as Everything's above the timeline: the library would have no room
    // left above the sliders, which were drawn over it; the tab scrolls instead, the
    // library keeping room for its search, a row of brushes and its buttons)
    let need = BRUSHES_LIBRARY_MIN + 3.0 * slider_height(f) + 4.0 * GAP + 40.0;
    if body.h >= need {
        brushes_in(f, body, s);
        return;
    }
    list(
        f,
        "panel/brushes-tab",
        body,
        |_, _| need,
        |f, r| brushes_in(f, r, s),
    );
}

/// The least room the brush library takes (its search, a row of brushes, its buttons: in
/// two rows where a narrow panel has no room for four side by side).
const BRUSHES_LIBRARY_MIN: f32 = 238.0;

fn brushes_in(f: &mut Frame, body: Rect, s: &mut State) {
    use crate::shell::engine::brushes as br;
    // from the foot: the hint, then the three sliders, then the library above them
    let foot = footer(
        f,
        body,
        "Guides, symmetry and snapping are a right-click on the canvas away.",
    );
    let sh = slider_height(f);
    let sliders_y = foot - GAP - 3.0 * sh - 2.0 * GAP;
    let at = |k: f32| Rect::new(body.x, sliders_y + k * (sh + GAP), body.w, sh);
    // the brush's blend mode, above the sliders
    let mode_h = 32.0;
    let mode_y = sliders_y - GAP - mode_h;
    crate::shell::brushes_ui::library(f, body, mode_y - GAP, s);
    paint_blend_row(f, s, Rect::new(body.x, mode_y, body.w, mode_h));
    hit!(s, at(0.0), "size");
    // the size: log2 of a multiple of the brush's own, shown in pixels (the current app's)
    let mut v = br::slider_of(s);
    let top = s.settings.max_brush_size.log2();
    if slider(
        f,
        "panel/size",
        at(0.0),
        "Size",
        &br::size_text(s.brush_px()),
        &mut v,
        br::SIZE_MIN.log2(),
        top,
        0.05,
    ) {
        br::set_from_slider(s, v);
    }
    let mut op = s.panel.opacity;
    let shown = format!("{}%", op.round());
    slider(
        f,
        "panel/opacity",
        at(1.0),
        "Opacity",
        &shown,
        &mut op,
        br::OPACITY_MIN * 100.0,
        100.0,
        5.0,
    );
    s.panel.opacity = op;
    let mut st = br::smoothing_of(s) * 100.0;
    let shown = format!("{}%", st.round());
    if slider(
        f,
        "panel/steady",
        at(2.0),
        if s.tool == crate::state::Tool::Eraser {
            "Steady lines (eraser)"
        } else {
            "Steady lines"
        },
        &shown,
        &mut st,
        0.0,
        100.0,
        5.0,
    ) {
        br::set_smoothing(s, st / 100.0);
    }
}

/// The brush's Mode: "Mode" and a button with the blend mode it paints in, which opens
/// the modes (grouped as the layers' are). Not for the eraser (it erases).
fn paint_blend_row(f: &mut Frame, s: &mut State, r: Rect) {
    let t = f.theme();
    let eraser = s.tool == crate::state::Tool::Eraser;
    let l = f.lay_out("Mode", &Style::body(13.0, t.ink).weight(600), None);
    f.put_text(&l, r.x, r.y + (r.h - l.height) / 2.0);
    let bx = r.x + l.width + 12.0;
    let b = Rect::new(bx, r.y, (r.right() - bx).max(60.0), r.h);
    hit!(s, b, "paint-blend");
    let shown = if eraser {
        "Erases (no mode)".to_string()
    } else {
        format!("{} ▾", s.panel.paint_blend.label())
    };
    if crate::shell::kit::pill(
        f,
        "panel/paint-blend",
        b,
        &shown,
        krayumi_ui::ui::Kind::Secondary,
        !eraser,
    ) {
        let sc = s.panel.screen;
        let full = 12.0 + 26.0 + 32.0 * brush::Blend::ALL.len() as f32 + 9.0 * 5.0;
        let (w, h) = (220.0, full.min(sc.h - 16.0));
        let x = b.x.min(sc.right() - 8.0 - w).max(sc.x);
        let y = (b.bottom() - h).min(sc.bottom() - 8.0 - h).max(sc.y);
        f.open(PAINT_BLEND_MENU, x, y);
        #[cfg(test)]
        {
            s.panel.menu_at = Rect::new(x, y, w, h);
        }
    }
}

// ---- Layers ----

const EYE: &str = "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z M12 9a3 3 0 1 0 0.01 0Z";
const EYE_OFF: &str = "M3 3l18 18 M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.1 M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 4.4-1";
const UNLOCKED: &str = "M6 11h12v9H6Z M8.5 11V8a3.5 3.5 0 0 1 6.8-1.2";
const DUPLICATE: &str = "M9 9h11v11H9Z M5 15V4h11";
const TRASH: &str = "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13";
const UP: &str = "M12 19V5 M6 11l6-6 6 6";
const DOWN: &str = "M12 5v14 M6 13l6 6 6-6";

/// A small light icon button (the layer's eye and lock, the layer buttons).
fn layer_icon(f: &mut Frame, name: &str, r: Rect, path: &str, on: bool, tip: &str) -> bool {
    let t = f.theme();
    let wid = id(name);
    let res = f.interact(wid, r);
    if res.hovered {
        f.put(Quad::rect(r.x, r.y, r.w, r.h, t.line).radius(8.0));
        f.tooltip(wid, tip, r);
    }
    let size = 16.0;
    f.icon(
        path,
        r.x + (r.w - size) / 2.0,
        r.y + (r.h - size) / 2.0,
        size,
        if on { t.ink } else { CHECK_OFF },
    );
    res.clicked
}

/// A row of the layer list, top to bottom: a group's header (before its first layer),
/// or a layer (by its index in [`State::layers`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Row {
    Group(u32),
    Layer(usize),
}

/// The layer list's rows: each group's header above its layers (left out when collapsed).
fn layer_rows(s: &State) -> Vec<Row> {
    let mut rows = Vec::new();
    for (i, l) in s.layers.iter().enumerate() {
        let g = l.group;
        let known = g != 0 && s.groups.iter().any(|x| x.id == g);
        if known && (i == 0 || s.layers[i - 1].group != g) {
            rows.push(Row::Group(g));
        }
        if !(known && s.panel.collapsed.contains(&g)) {
            rows.push(Row::Layer(i));
        }
    }
    rows
}

/// What's being renamed in the list: a layer (its painter id) or a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renaming {
    Layer(u32),
    Group(u32),
    /// a colour of the palette shown, and the palette itself
    Colour(usize),
    Palette,
}

/// A layer being dragged in the list: which (its painter id), where the press was, whether
/// it has moved far enough to be a drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerDrag {
    layer: u32,
    y0: f32,
    moving: bool,
}

/// Whether a layer is being dragged in the list now.
pub fn dragging_layer(s: &State) -> bool {
    s.panel.drag.is_some_and(|d| d.moving)
}

/// A blend mode's name as menus show it (Photoshop's names).
fn blend_name(b: brush::Blend) -> &'static str {
    b.label()
}

const MERGE: &str = "M12 4v12 M6 10l6 6 6-6 M5 20h14";
const MASK: &str = "M4 4h16v16H4Z M12 8a4 4 0 1 0 0.01 0Z";
const CHEVRON_DOWN: &str = "M6 9l6 6 6-6";
const CHEVRON_RIGHT: &str = "M9 6l6 6-6 6";
const ADJUST: &str = "M12 4a8 8 0 1 0 0.01 0Z M12 4v16";
/// How long between two clicks on a row makes a double-click (rename).
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);

/// A small picture in a row: white behind it (the paper), the picture fitted in.
fn row_picture(f: &mut Frame, key: &str, t: Option<&Thumb>, r: Rect, ring: bool) {
    row_picture_on(f, key, t, r, ring, None);
}

/// As [`row_picture`], on a checkerboard of `checker` (square size, colour) with white, as
/// see-through shows in the current app's layer pictures.
fn row_picture_on(
    f: &mut Frame,
    key: &str,
    t: Option<&Thumb>,
    r: Rect,
    ring: bool,
    checker: Option<(f32, [f32; 4])>,
) {
    let th = f.theme();
    f.put(Quad::rect(r.x, r.y, r.w, r.h, hex(0xFFFFFF)).radius(5.0));
    if let Some((size, c)) = checker {
        let size = size.max(2.0);
        let clip = [r.x + 1.0, r.y + 1.0, r.right() - 1.0, r.bottom() - 1.0];
        let (cols, rows) = ((r.w / size).ceil() as i32, (r.h / size).ceil() as i32);
        for j in 0..rows {
            for i in (j % 2..cols).step_by(2) {
                f.put(
                    Quad::rect(r.x + i as f32 * size, r.y + j as f32 * size, size, size, c)
                        .clip(clip),
                );
            }
        }
    }
    if let Some(t) = t {
        let k = (r.w / t.w as f32).min(r.h / t.h as f32);
        let (w, h) = (k * t.w as f32, k * t.h as f32);
        let at = Rect::new(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h);
        f.picture(key, t.w, t.h, &t.px, at);
    }
    let (bw, bc) = if ring {
        (2.0, t_ring())
    } else {
        (1.0, th.line)
    };
    f.put(
        Quad::rect(r.x, r.y, r.w, r.h, [0.0; 4])
            .radius(5.0)
            .border(bw, bc),
    );
}

fn t_ring() -> [f32; 4] {
    hex(0xE8492F)
}

/// Starts renaming (the field takes the keyboard when it's drawn).
fn start_rename(s: &mut State, what: Renaming) {
    s.panel.rename_draft = match what {
        Renaming::Layer(id) => s
            .sheet
            .tracks
            .iter()
            .position(|t| t.layer == id)
            .and_then(|i| s.layers.get(i))
            .map_or_else(String::new, |l| l.name.clone()),
        Renaming::Group(g) => s
            .groups
            .iter()
            .find(|x| x.id == g)
            .map_or_else(String::new, |x| x.name.clone()),
        Renaming::Colour(j) => s.palette.get(j).map_or_else(String::new, |c| c.0.clone()),
        Renaming::Palette => s.palette_name.clone(),
    };
    s.panel.renaming = Some(what);
    s.panel.rename_focus = true;
}

/// The rename field in `r`, while `what` is renamed: Return or a click elsewhere keeps the
/// name, Escape lets it go (an empty name changes nothing).
fn rename_field(f: &mut Frame, s: &mut State, what: Renaming, r: Rect) {
    let name = "panel/rename";
    if std::mem::take(&mut s.panel.rename_focus) {
        let n = s.panel.rename_draft.len();
        f.focus(name, n);
    }
    let mut draft = std::mem::take(&mut s.panel.rename_draft);
    f.row_in(r, 0.0, |f| {
        f.text_field(name, &mut draft, "Name", r.w);
    });
    let done = f.typing() && f.take_key("Return", false);
    let left = !f.typing();
    if done || left {
        f.unfocus();
        s.panel.renaming = None;
        let keep = done || !f.escaped();
        let v: String = draft.trim().chars().take(60).collect();
        if keep && !v.is_empty() {
            match what {
                Renaming::Layer(id) => {
                    if let Some(i) = s.sheet.tracks.iter().position(|t| t.layer == id)
                        && let Some(l) = s.layers.get_mut(i)
                    {
                        l.name = v;
                    }
                }
                Renaming::Group(g) => {
                    if let Some(x) = s.groups.iter_mut().find(|x| x.id == g) {
                        x.name = v;
                    }
                }
                Renaming::Colour(j) => s
                    .actions
                    .push(Action::Other(format!("Palette: rename {j} {v}"))),
                Renaming::Palette => s
                    .actions
                    .push(Action::Other(format!("Palette: rename-palette {v}"))),
            }
        }
    } else {
        s.panel.rename_draft = draft;
    }
}

/// A row's second line: what the layer is, and what's set on it.
fn layer_note(s: &State, i: usize) -> String {
    let l = &s.layers[i];
    let what = if l.adjust {
        "Adjustment layer"
    } else if l.text {
        "Text layer"
    } else if l.lines {
        "Line layer"
    } else if l.kind == 'S' {
        "Static layer"
    } else {
        "Cel layer"
    };
    // drawing together: whose it is
    let shared = s.together.access.get(i).cloned().flatten();
    let mut parts = vec![match &shared {
        Some(a) if a.other.is_some() => a.other.unwrap_or_default().to_string(),
        Some(a) if a.group.is_some() => format!(
            "{} · in {}",
            if a.mine {
                "Yours".to_string()
            } else {
                format!("{}’s", a.owner)
            },
            a.group.clone().unwrap_or_default()
        ),
        Some(a) if a.mine => format!("Yours · {what}"),
        Some(a) => format!("{}’s · {what}", a.owner),
        None => what.to_string(),
    }];
    if l.blend != brush::Blend::Normal {
        parts.push(blend_name(l.blend).to_string());
    }
    let o = s.sheet.tracks.get(i).map_or(1.0, |t| t.opacity);
    if o < 0.995 {
        parts.push(format!("{}%", (o * 100.0).round()));
    }
    if l.alpha_lock {
        parts.push("Alpha lock".into());
    }
    if s.tooling.paint_inside != 0
        && s.sheet.tracks.get(i).map(|t| t.layer) == Some(s.tooling.paint_inside)
    {
        parts.push("Reference".into());
    }
    if l.styled {
        parts.push("Style".into());
    }
    if l.editing_mask {
        parts.push("Painting the mask".into());
    }
    parts.join(" · ")
}

/// The layers picked together (Ctrl+click), while there are two or more still there.
pub fn picked_layers(s: &State) -> Vec<u32> {
    let there: Vec<u32> = s
        .panel
        .layer_picks
        .iter()
        .copied()
        .filter(|l| s.sheet.tracks.iter().any(|t| t.layer == *l))
        .collect();
    if there.len() > 1 { there } else { Vec::new() }
}

/// With layers picked together: show or hide, lock or unlock, delete them all, or Done.
fn picked_bar(f: &mut Frame, s: &mut State, r: Rect) {
    let picks = picked_layers(s);
    let rows: Vec<usize> = s
        .sheet
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| picks.contains(&t.layer))
        .map(|(i, _)| i)
        .collect();
    let hidden = rows
        .iter()
        .any(|&i| s.layers.get(i).is_some_and(|l| !l.visible));
    let locked = rows
        .iter()
        .all(|&i| s.layers.get(i).is_some_and(|l| l.locked));
    let labels = [
        if hidden { "Show all" } else { "Hide all" },
        if locked { "Unlock all" } else { "Lock all" },
        "Align",
        "Delete",
        "Done",
    ];
    let w = (r.w - 4.0 * 6.0) / 5.0;
    for (k, label) in labels.iter().enumerate() {
        let br = Rect::new(r.x + k as f32 * (w + 6.0), r.y, w, r.h);
        hit!(s, br, "picked/{k}");
        if dark_button(f, &format!("panel/picked/{k}"), br, label) {
            match k {
                0 => rows.iter().for_each(|&i| s.layers[i].visible = hidden),
                1 => rows.iter().for_each(|&i| s.layers[i].locked = !locked),
                2 => s.dialogs.align.show(true),
                3 => {
                    let ids: Vec<String> = picks.iter().map(|l| l.to_string()).collect();
                    s.actions.push(Action::Other(format!(
                        "{}{}",
                        crate::shell::engine::frames::ops::DELETE_LAYERS,
                        ids.join(" ")
                    )));
                    s.panel.layer_picks.clear();
                }
                _ => s.panel.layer_picks.clear(),
            }
        }
    }
}

fn layers(f: &mut Frame, body: Rect, s: &mut State) {
    use crate::shell::engine::frames::ops;
    let t = f.theme();
    let n = s.layers.len();
    // a group picked that's gone: the layer's settings again
    if let Some(g) = s.panel.group
        && !s.groups.iter().any(|x| x.id == g)
    {
        s.panel.group = None;
    }
    // F2 renames the active layer
    if s.panel.renaming.is_none()
        && !f.typing()
        && f.take_key("F2", false)
        && let Some(tr) = s.sheet.tracks.get(s.active_layer)
    {
        let id = tr.layer;
        start_rename(s, Renaming::Layer(id));
    }
    let mut y = body.y;
    let picks = picked_layers(s).len();
    let tally = if picks > 1 {
        format!("{picks} picked")
    } else {
        count(n, "layer")
    };
    y += heading(f, body.x, y, body.w, "Layers", &tally) + GAP;
    let b = Rect::new(body.x, body.bottom() - 40.0, body.w, 40.0);
    if picks > 1 {
        picked_bar(f, s, b);
    } else {
        hit!(s, b, "new-layer");
        if dark_button(f, "panel/new-layer", b, "New layer") {
            s.actions.push(Action::NewLayer);
        }
    }
    // the active layer: duplicate, delete, move up and down, merge down, its mask
    let active = s.active_layer;
    let al = s.layers.get(active).cloned().unwrap_or_default();
    let bottom = active + 1 >= n;
    let mask_op = if al.mask {
        ops::EDIT_MASK
    } else {
        ops::ADD_MASK
    };
    // (seven of them: smaller in a narrow panel, so the last never peeks past its edge)
    let bw = ((body.w - 6.0 * 4.0) / 7.0).clamp(24.0, 36.0);
    let step = ((body.w - bw) / 6.0).min(bw + 6.0);
    let by = b.y - 8.0 - 36.0;
    let buttons = [
        ("duplicate-layer", DUPLICATE, ops::DUPLICATE_LAYER, true),
        ("delete-layer", TRASH, ops::DELETE_LAYER, n > 1),
        ("layer-up", UP, ops::LAYER_UP, active > 0),
        ("layer-down", DOWN, ops::LAYER_DOWN, !bottom),
        (
            "merge-down",
            MERGE,
            ops::MERGE_DOWN,
            !bottom && !s.layers.get(active + 1).is_some_and(|l| l.adjust),
        ),
        ("mask", MASK, mask_op, true),
        (
            "adjustment-layer",
            ADJUST,
            crate::shell::engine::adjust::NEW_LAYER,
            true,
        ),
    ];
    for (k, (name, path, op, can)) in buttons.into_iter().enumerate() {
        let r = Rect::new(body.x + k as f32 * step, by + (36.0 - bw) / 2.0, bw, bw);
        hit!(s, r, "{name}");
        let tip = if op == ops::EDIT_MASK && al.editing_mask {
            "Paint on the layer again"
        } else {
            op
        };
        if layer_icon(f, &format!("panel/{name}"), r, path, can, tip) && can {
            s.actions.push(Action::Other(op.to_string()));
        }
        if op == ops::EDIT_MASK && al.editing_mask {
            f.put(
                Quad::rect(r.x, r.y, r.w, r.h, [0.0; 4])
                    .radius(8.0)
                    .border(2.0, t_ring()),
            );
        }
    }
    // the opacity: the picked group's, else the active layer's
    let sh = slider_height(f);
    let sr = Rect::new(body.x, by - GAP - sh, body.w, sh);
    let picked_group = s
        .panel
        .group
        .and_then(|g| s.groups.iter().position(|x| x.id == g));
    if let Some(gi) = picked_group {
        hit!(s, sr, "group-opacity");
        let mut v = (s.groups[gi].opacity * 100.0).round();
        let shown = format!("{v}%");
        if slider(
            f,
            "panel/group-opacity",
            sr,
            &format!("Group opacity · {}", s.groups[gi].name),
            &shown,
            &mut v,
            0.0,
            100.0,
            1.0,
        ) {
            s.groups[gi].opacity = v / 100.0;
        }
    } else if let Some(o) = s.sheet.tracks.get(active).map(|t| t.opacity) {
        hit!(s, sr, "layer-opacity");
        let mut v = (o * 100.0).round();
        let shown = format!("{v}%");
        if slider(
            f,
            "panel/layer-opacity",
            sr,
            "Opacity",
            &shown,
            &mut v,
            0.0,
            100.0,
            1.0,
        ) && let Some(tr) = s.sheet.tracks.get_mut(active)
        {
            tr.opacity = v / 100.0;
        }
    }

    let area = Rect::new(body.x, y, body.w, (sr.y - GAP - y).max(0.0));
    let (row_h, group_h, gap) = (48.0, 36.0, 4.0);
    let rows = layer_rows(s);
    let content: f32 = rows
        .iter()
        .map(|r| match r {
            Row::Group(_) => group_h + gap,
            Row::Layer(_) => row_h + gap,
        })
        .sum::<f32>()
        - gap;
    let p = f.pointer();
    // a drag that ended: the layer goes where it was let go (on another tab: a copy goes
    // to that project instead)
    if let Some(d) = s.panel.drag
        && !p.down
    {
        s.panel.drag = None;
        s.panel.drag_ended = d.moving;
        let to_tab = crate::shell::tabs_ui::drop_target(s, p.x, p.y).filter(|_| d.moving);
        if let Some(t) = to_tab {
            s.tabs.send = Some((d.layer, t));
            s.panel.drop_slot = None;
        } else if d.moving
            && let Some(slot) = s.panel.drop_slot.take()
            && let Some(from) = s.sheet.tracks.iter().position(|t| t.layer == d.layer)
        {
            let at = if slot > from { slot - 1 } else { slot };
            // dropped next to a layer: it joins that layer's group
            let by = s
                .layers
                .get(slot)
                .or_else(|| s.layers.get(slot.wrapping_sub(1)));
            let group = by.map_or(0, |l| l.group);
            if at != from || group != s.layers[from].group {
                s.actions.push(Action::Other(format!(
                    "{}{} {} {}",
                    ops::MOVE_LAYER_TO,
                    d.layer,
                    n - 1 - at,
                    group
                )));
            }
        }
    }
    let mut slot: Option<usize> = None;
    list(
        f,
        "panel/layers",
        area,
        |_, _| content.max(0.0),
        |f, r| {
            let mut ry = r.y;
            for row in &rows {
                match *row {
                    Row::Group(g) => {
                        let gr = Rect::new(r.x, ry, r.w, group_h);
                        ry += group_h + gap;
                        group_row(f, s, g, gr);
                    }
                    Row::Layer(i) => {
                        let lr = Rect::new(r.x, ry, r.w, row_h);
                        ry += row_h + gap;
                        if slot.is_none() && p.y < lr.y + lr.h / 2.0 {
                            slot = Some(i);
                        }
                        layer_row(f, s, i, lr);
                    }
                }
            }
            // where a dragged layer would land
            if let Some(d) = s.panel.drag
                && d.moving
            {
                let at = slot.unwrap_or(n);
                s.panel.drop_slot = Some(at);
                let mut ly = r.y;
                for row in &rows {
                    let h = match row {
                        Row::Group(_) => group_h,
                        Row::Layer(i) => {
                            if *i >= at {
                                break;
                            }
                            row_h
                        }
                    };
                    ly += h + gap;
                }
                let ly = (ly - gap / 2.0).min(r.y + content);
                f.put(Quad::rect(r.x, ly - 1.5, r.w, 3.0, t.coral).radius(1.5));
            }
        },
    );
    // (the click a drag ends with isn't a click on a row)
    s.panel.drag_ended = false;
}

/// A group's header: fold, name (double-click renames), its opacity, its eye. A click picks
/// it (the slider is its opacity then); a right-click opens its menu.
fn group_row(f: &mut Frame, s: &mut State, g: u32, gr: Rect) {
    let t = f.theme();
    let Some(gi) = s.groups.iter().position(|x| x.id == g) else {
        return;
    };
    hit!(s, gr, "group/{g}");
    let res = f.interact(id(&format!("panel/group/{g}")), gr);
    context_menu(f, s, GROUP_MENU, gr, g as usize, res.context);
    let picked = s.panel.group == Some(g);
    if picked {
        f.put(Quad::rect(gr.x, gr.y, gr.w, gr.h, paper()).radius(10.0));
    } else if res.hovered {
        f.put(Quad::rect(gr.x, gr.y, gr.w, gr.h, alpha(paper(), 0.6)).radius(10.0));
    }
    let grp = s.groups[gi].clone();
    // the fold
    let fr = Rect::new(gr.x + 4.0, gr.y + (gr.h - 28.0) / 2.0, 28.0, 28.0);
    hit!(s, fr, "fold/{g}");
    let folded = s.panel.collapsed.contains(&g);
    let (path, tip) = if folded {
        (CHEVRON_RIGHT, "Show the group's layers")
    } else {
        (CHEVRON_DOWN, "Fold the group")
    };
    if layer_icon(f, &format!("panel/fold/{g}"), fr, path, true, tip) {
        if folded {
            s.panel.collapsed.retain(|x| *x != g);
        } else {
            s.panel.collapsed.push(g);
        }
    } else if res.clicked {
        let again = s
            .panel
            .last_click
            .is_some_and(|(k, at)| k == -(g as i64) - 1 && at.elapsed() < DOUBLE_CLICK);
        s.panel.last_click = Some((-(g as i64) - 1, std::time::Instant::now()));
        s.panel.group = Some(g);
        if again {
            start_rename(s, Renaming::Group(g));
        }
    }
    let eye = Rect::new(
        gr.right() - 8.0 - 30.0,
        gr.y + (gr.h - 30.0) / 2.0,
        30.0,
        30.0,
    );
    hit!(s, eye, "group-eye/{g}");
    let (path, tip) = if grp.visible {
        (EYE, "Hide group")
    } else {
        (EYE_OFF, "Show group")
    };
    if layer_icon(
        f,
        &format!("panel/group-eye/{g}"),
        eye,
        path,
        grp.visible,
        tip,
    ) {
        s.groups[gi].visible = !grp.visible;
    }
    let tx = fr.right() + 6.0;
    let name_r = Rect::new(tx, gr.y + (gr.h - 30.0) / 2.0, eye.x - 8.0 - tx, 30.0);
    if s.panel.renaming == Some(Renaming::Group(g)) {
        rename_field(f, s, Renaming::Group(g), name_r);
        return;
    }
    let ink = if grp.visible { t.ink } else { subtle() };
    let name = f.lay_out(&grp.name, &Style::body(13.0, ink).weight(700), None);
    f.put_text(&name, tx, gr.y + (gr.h - name.height) / 2.0);
    if grp.opacity < 0.995 {
        let o = f.lay_out(
            &format!("{}%", (grp.opacity * 100.0).round()),
            &Style::body(12.0, subtle()),
            None,
        );
        f.put_text(&o, eye.x - 6.0 - o.width, gr.y + (gr.h - o.height) / 2.0);
    }
}

/// A layer's row: its picture (and its mask's), name and what's set on it, eye and lock. A
/// click makes it active (a double-click renames it), a press and move drags it, a
/// right-click opens its menu.
fn layer_row(f: &mut Frame, s: &mut State, i: usize, lr: Rect) {
    use crate::shell::engine::frames::ops;
    let t = f.theme();
    let layer = s.layers[i].clone();
    let lid = s.sheet.tracks.get(i).map_or(0, |t| t.layer);
    // a group's layers sit in from its header; a clipped one further, with an arrow
    let member = layer.group != 0 && s.groups.iter().any(|g| g.id == layer.group);
    let inset = if member { 12.0 } else { 0.0 };
    let lr = Rect::new(lr.x + inset, lr.y, lr.w - inset, lr.h);
    hit!(s, lr, "layer/{i}");
    let res = f.interact(id(&format!("panel/layer/{i}")), lr);
    context_menu(f, s, LAYER_MENU, lr, i, res.context);
    let p = f.pointer();
    // a press starts a drag (once it moves); a click picks
    if res.held && p.pressed && s.panel.drag.is_none() && lid != 0 {
        s.panel.drag = Some(LayerDrag {
            layer: lid,
            y0: p.y,
            moving: false,
        });
    }
    if let Some(d) = &mut s.panel.drag
        && d.layer == lid
        && (p.y - d.y0).abs() > 6.0
    {
        d.moving = true;
    }
    let moved = s.panel.drag.is_some_and(|d| d.layer == lid && d.moving) || s.panel.drag_ended;
    // Ctrl+click on the picture: what's on the layer selected (as Photoshop's), the active
    // layer kept; on the rest of the row: the layer picked with the others (or not)
    let clip_w = if layer.clip { 16.0 } else { 0.0 };
    let on_picture = f.pointer().x < lr.x + 8.0 + clip_w + 46.0;
    if res.clicked && !moved && f.mods().ctrl && on_picture {
        s.actions
            .push(Action::Other(format!("Select layer contents: {i}")));
    } else if res.clicked && !moved && f.mods().ctrl && lid != 0 {
        let active = s.sheet.tracks.get(s.active_layer).map_or(0, |t| t.layer);
        let mut picks = picked_layers(s);
        if picks.is_empty() && active != 0 {
            picks.push(active);
        }
        if let Some(k) = picks.iter().position(|&l| l == lid) {
            picks.remove(k);
            // (the current one taken out: another picked one is current)
            if lid == active
                && let Some(&next) = picks.first()
                && let Some(j) = s.sheet.tracks.iter().position(|t| t.layer == next)
            {
                s.active_layer = j;
            }
        } else {
            picks.push(lid);
            s.active_layer = i;
        }
        s.panel.layer_picks = picks;
        s.panel.group = None;
    } else if res.clicked && !moved {
        s.panel.layer_picks.clear();
        let again = s
            .panel
            .last_click
            .is_some_and(|(k, at)| k == lid as i64 && at.elapsed() < DOUBLE_CLICK);
        s.panel.last_click = Some((lid as i64, std::time::Instant::now()));
        s.panel.group = None;
        // (a click on the layer whose mask is painted: back to its colour)
        if layer.editing_mask && s.active_layer == i {
            s.actions.push(Action::Other(ops::EDIT_MASK.into()));
        }
        s.active_layer = i;
        if again {
            start_rename(s, Renaming::Layer(lid));
        }
    }
    let on = s.active_layer == i && s.panel.group.is_none();
    let picked = picked_layers(s).contains(&lid);
    let fill = if on {
        paper()
    } else if picked || res.hovered {
        alpha(paper(), 0.6)
    } else {
        [0.0; 4]
    };
    if fill[3] > 0.0 {
        f.put(Quad::rect(lr.x, lr.y, lr.w, lr.h, fill).radius(12.0));
    }
    // picked with others (Ctrl+click): a blue outline
    if picked {
        f.put(
            Quad::rect(lr.x, lr.y, lr.w, lr.h, [0.0; 4])
                .radius(12.0)
                .border(2.0, hex(0x6F9BFF)),
        );
    }
    if s.panel.drag.is_some_and(|d| d.layer == lid && d.moving) {
        f.put(
            Quad::rect(lr.x, lr.y, lr.w, lr.h, [0.0; 4])
                .radius(12.0)
                .border(1.5, t.coral),
        );
    }
    let mut x = lr.x + 8.0;
    if layer.clip {
        let a = f.lay_out("↳", &Style::body(14.0, subtle()).weight(700), None);
        f.put_text(&a, x, lr.y + (lr.h - a.height) / 2.0);
        x += 16.0;
    }
    // the picture: the drawing on this frame (an adjustment layer has none: its sign)
    let (pw, ph) = (46.0, 30.0);
    let pr = Rect::new(x, lr.y + (lr.h - ph) / 2.0, pw, ph);
    hit!(s, pr, "thumb/{i}");
    if layer.adjust {
        // (a click: the Adjust panel on it, to change it)
        let res = f.interact(id(&format!("panel/adjust-sign/{i}")), pr);
        if res.clicked {
            s.active_layer = i;
            s.actions.push(Action::Other(
                crate::shell::engine::adjust::CHANGE_LAYER.into(),
            ));
        }
        if res.hovered {
            f.tooltip(
                id(&format!("panel/adjust-sign/{i}")),
                "Adjustment layer: changes everything below it. Click to change it.",
                pr,
            );
        }
        f.put(
            Quad::rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                if res.hovered { t.ink } else { t.line },
            )
            .radius(5.0),
        );
        f.icon(
            ADJUST,
            pr.x + (pw - 18.0) / 2.0,
            pr.y + (ph - 18.0) / 2.0,
            18.0,
            if res.hovered { t.card } else { t.ink },
        );
    } else {
        let d = s.sheet.tracks.get(i).map_or(0, |tr| tr.drawing_at(s.frame));
        let th = s.sheet.thumbs.get(&d).filter(|_| d != 0);
        let checker = Some((s.settings.checker_size as f32, {
            let n = crate::settings::Onion::rgb(&s.settings.checker_colour, 0xE9E6DE);
            let k = |sh: u32| ((n >> sh) & 255) as f32 / 255.0;
            [k(16), k(8), k(0), 1.0]
        }));
        row_picture_on(
            f,
            &format!("panel/thumb/{d}"),
            th,
            pr,
            on && !layer.editing_mask && layer.mask,
            checker,
        );
    }
    x = pr.right() + 4.0;
    // its mask: a click paints on it (or on the colour again)
    if layer.mask {
        let mr = Rect::new(x, pr.y, pw, ph);
        hit!(s, mr, "mask/{i}");
        let mres = f.interact(id(&format!("panel/mask/{i}")), mr);
        row_picture(
            f,
            &format!("panel/mask/{lid}"),
            s.mask_thumbs.get(&lid),
            mr,
            layer.editing_mask,
        );
        if mres.hovered {
            f.tooltip(
                id(&format!("panel/mask/{i}")),
                if layer.editing_mask {
                    "Painting the mask: click to paint the layer"
                } else {
                    "Mask: click to paint on it (black hides, white shows)"
                },
                mr,
            );
        }
        if mres.clicked {
            s.active_layer = i;
            s.panel.group = None;
            s.actions.push(Action::Other(ops::EDIT_MASK.into()));
        }
        x = mr.right() + 4.0;
    }
    let tx = x + 6.0;
    // the eye and the lock (after the row, so a press on them is theirs)
    let eye = Rect::new(lr.right() - 8.0 - 30.0, lr.y + 9.0, 30.0, 30.0);
    let lock = Rect::new(eye.x - 4.0 - 30.0, eye.y, 30.0, 30.0);
    let text_w = (lock.x - 4.0 - tx).max(0.0);
    if s.panel.renaming == Some(Renaming::Layer(lid)) {
        rename_field(
            f,
            s,
            Renaming::Layer(lid),
            Rect::new(tx, lr.y + (lr.h - 34.0) / 2.0, text_w, 34.0),
        );
    } else {
        let ink = if layer.visible { t.ink } else { subtle() };
        // (one line each, cut at the lock)
        let name = f.lay_out(&layer.name, &Style::body(13.0, ink).weight(600), None);
        let sub = f.lay_out(&layer_note(s, i), &Style::body(12.0, subtle()), None);
        let ty = lr.y + (lr.h - name.height - sub.height) / 2.0;
        let first = f.here();
        f.put_text(&name, tx, ty);
        f.put_text(&sub, tx, ty + name.height);
        f.clip_from(first, Rect::new(tx, lr.y, text_w, lr.h));
    }
    hit!(s, eye, "eye/{i}");
    hit!(s, lock, "lock/{i}");
    let (path, tip) = if layer.visible {
        (EYE, "Hide layer")
    } else {
        (EYE_OFF, "Show layer")
    };
    if layer_icon(f, &format!("panel/eye/{i}"), eye, path, layer.visible, tip) {
        s.layers[i].visible = !layer.visible;
    }
    let shared = s.together.access.get(i).cloned().flatten();
    match shared {
        // someone else's shared layer: the lock asks to draw on it
        Some(a) if !a.can_draw => {
            let tip = if a.asked {
                "Asked: it's theirs to say yes"
            } else {
                "Ask to draw here"
            };
            if layer_icon(f, &format!("panel/lock/{i}"), lock, LOCK, true, tip) && !a.asked {
                s.actions.push(Action::Other(format!(
                    "{}{}",
                    crate::shell::engine::together::ops::ASK,
                    a.lid
                )));
            }
        }
        // a shared layer this app may draw on: open (the lock shows access)
        Some(_) => {}
        None => {
            let (path, tip) = if layer.locked {
                (LOCK, "Unlock layer")
            } else {
                (UNLOCKED, "Lock layer")
            };
            if layer_icon(f, &format!("panel/lock/{i}"), lock, path, layer.locked, tip) {
                s.layers[i].locked = !layer.locked;
            }
        }
    }
}

// ---- Review notes ----

/// A note card's text for a card `w` wide: its author, its frame, the note.
fn note_text(f: &mut Frame, n: &Note, w: f32) -> (Laid, Laid, Laid) {
    let t = f.theme();
    let tw = w - 10.0 - 30.0 - 10.0 - 10.0;
    let who = f.lay_out(&n.author, &Style::body(12.0, t.ink).weight(700), None);
    let at = f.lay_out(
        &format!(" · frame {}", n.frame + 1),
        &Style::body(12.0, subtle()).weight(600),
        None,
    );
    let mut st = Style::body(13.0, t.ink);
    st.line_height = 1.4;
    let text = f.lay_out(&n.text, &st, Some(tw));
    (who, at, text)
}

fn note_height(who: &Laid, text: &Laid) -> f32 {
    (10.0 + who.height + 3.0 + text.height + 10.0).max(50.0)
}

/// The picked note: the one picked, else the first on the current frame.
fn picked_note(s: &State) -> Option<usize> {
    s.panel
        .note
        .filter(|&i| i < s.notes.len())
        .or_else(|| s.notes.iter().position(|n| n.frame == s.frame))
}

// ---- the exposure sheet (Animate's Sheet tab) ----

const SHEET_ROW: f32 = 22.0;

/// The exposure sheet, as the current app's `XSheet`: the cut read down the page, a row a
/// frame, the action and dialogue notes, then each layer (top first); a drawing's number
/// where it starts, a line while it's held, × an empty cel. Click a cell; type a drawing
/// number (Enter or ↓ on to the next frame; the layer's next number: a new drawing), X or
/// Delete for an empty cel; the arrows move. A note cell's text goes in at the foot.
fn sheet(f: &mut Frame, body: Rect, s: &mut State) {
    use crate::shell::engine::frames::ops;
    let t = f.theme();
    let mut y = body.y;
    let len = s.frames;
    let rows = (len + 24).max(48);
    y += heading(
        f,
        body.x,
        y,
        body.w,
        "Exposure sheet",
        &format!("{len} frames"),
    ) + 8.0;

    // the columns: frame number, action, dialogue, each drawn layer top first
    let layers: Vec<usize> = (0..s.sheet.tracks.len())
        .filter(|&i| s.layers.get(i).is_none_or(|l| !l.adjust))
        .collect();
    let fw = 34.0;
    let lw = 40.0;
    let note_w = ((body.w - fw - lw * layers.len() as f32) / 2.0).max(48.0);
    let mut cols: Vec<(SheetCol, f32, String)> = vec![
        (SheetCol::Action, note_w, "Action".into()),
        (SheetCol::Dialogue, note_w, "Dialogue".into()),
    ];
    for &i in &layers {
        let name = s.layers.get(i).map_or(String::new(), |l| l.name.clone());
        cols.push((SheetCol::Layer(i), lw, name));
    }
    // the header row
    let mut x = body.x + fw;
    for (_, w, name) in &cols {
        let l = f.lay_out(
            &crate::shell::strips::ellipsize(name, ((*w / 7.0) as usize).max(3)),
            &Style::body(11.0, subtle()).weight(700),
            None,
        );
        f.put_text(&l, x + 4.0, y + (SHEET_ROW - l.height) / 2.0);
        x += w;
    }
    y += SHEET_ROW;
    // the foot: a note cell's text, or what the sheet says
    let foot_h = t.control_height;
    let foot_y = body.bottom() - foot_h;
    let grid_h = (foot_y - 8.0 - y).max(SHEET_ROW);
    let visible = ((grid_h / SHEET_ROW) as u32).max(1);
    // keep the current frame in sight
    let st = &mut s.panel.sheet;
    if s.frame < st.top {
        st.top = s.frame;
    } else if s.frame >= st.top + visible {
        st.top = s.frame + 1 - visible;
    }
    // the wheel over the grid scrolls it
    let grid = Rect::new(body.x, y, body.w, grid_h);
    let p = f.pointer();
    if grid.contains(p.x, p.y) && p.scroll != 0.0 {
        let by = (p.scroll / SHEET_ROW).round() as i64;
        st.top = (st.top as i64 + by).clamp(0, rows.saturating_sub(visible) as i64) as u32;
    }
    let top = st.top;
    let picked = st.col;
    let cut = s.cuts.open_cut().clone();
    for r in 0..visible.min(rows - top.min(rows)) {
        let fr = top + r;
        let ry = y + r as f32 * SHEET_ROW;
        let current = fr == s.frame;
        // every 12th frame (a half second at 24) a line, as on paper
        if fr.is_multiple_of(12) && fr > 0 {
            f.put(Quad::rect(body.x, ry, body.w, 1.0, alpha(t.ink, 0.25)));
        }
        if current {
            f.put(Quad::rect(
                body.x,
                ry,
                body.w,
                SHEET_ROW,
                alpha(t.coral, 0.12),
            ));
        }
        let shade = if fr >= len { subtle() } else { t.ink };
        let n = f.lay_out(&(fr + 1).to_string(), &Style::body(11.0, shade), None);
        f.put_text(
            &n,
            body.x + fw - 6.0 - n.width,
            ry + (SHEET_ROW - n.height) / 2.0,
        );
        let mut x = body.x + fw;
        for (c, w, _) in &cols {
            let cell = Rect::new(x, ry, *w, SHEET_ROW);
            x += w;
            let name = format!("panel/sheet/{fr}/{}", sheet_col_key(*c));
            hit!(s, cell, "sheet {fr} {}", sheet_col_key(*c));
            let res = f.interact(id(&name), cell);
            if current && picked == Some(*c) {
                f.put(
                    Quad::rect(cell.x, cell.y, cell.w, cell.h, alpha(t.coral, 0.0))
                        .radius(4.0)
                        .border(1.5, t.coral),
                );
            }
            let (text, held) = match c {
                SheetCol::Action => (cut.action.get(&fr).cloned().unwrap_or_default(), false),
                SheetCol::Dialogue => (cut.dialogue.get(&fr).cloned().unwrap_or_default(), false),
                SheetCol::Layer(i) => sheet_cell(s, *i, fr),
            };
            if held {
                f.put(Quad::rect(
                    cell.x + cell.w / 2.0 - 0.75,
                    cell.y,
                    1.5,
                    cell.h,
                    alpha(t.ink, 0.5),
                ));
            } else if !text.is_empty() {
                let l = f.lay_out(
                    &crate::shell::strips::ellipsize(&text, ((*w / 6.5) as usize).max(2)),
                    &Style::body(12.0, t.ink).weight(if matches!(c, SheetCol::Layer(_)) {
                        700
                    } else {
                        400
                    }),
                    None,
                );
                let lx = if matches!(c, SheetCol::Layer(_)) {
                    cell.x + (cell.w - l.width) / 2.0
                } else {
                    cell.x + 4.0
                };
                f.put_text(&l, lx, cell.y + (cell.h - l.height) / 2.0);
            }
            if res.clicked {
                let st = &mut s.panel.sheet;
                st.col = Some(*c);
                st.typed.clear();
                st.message.clear();
                st.note = text.clone();
                if let SheetCol::Layer(i) = c {
                    s.active_layer = *i;
                }
                s.frame = fr;
                s.actions.push(Action::GoToFrame(fr));
                crate::shell::engine::frames::derive(s);
            }
        }
    }

    // the foot: a note cell's field, else what's typed or said
    let col = s.panel.sheet.col;
    match col {
        Some(c @ (SheetCol::Action | SheetCol::Dialogue)) => {
            let label = if c == SheetCol::Action {
                "action"
            } else {
                "dialogue"
            };
            let bw = 64.0;
            let mut draft = std::mem::take(&mut s.panel.sheet.note);
            f.row_in(Rect::new(body.x, foot_y, body.w, foot_h), 6.0, |f| {
                f.text_field(
                    "panel/sheet-note",
                    &mut draft,
                    "A note on this frame",
                    body.w - bw - 6.0,
                );
            });
            let br = Rect::new(body.right() - bw, foot_y, bw, foot_h);
            hit!(s, br, "sheet write");
            if dark_button(f, "panel/sheet-write", br, "Write") {
                s.actions.push(Action::Other(format!(
                    "{}{label} {} {}",
                    ops::SET_NOTE,
                    s.frame,
                    draft.trim()
                )));
            }
            s.panel.sheet.note = draft;
        }
        _ => {
            let st = &s.panel.sheet;
            let say = if !st.message.is_empty() {
                st.message.clone()
            } else if !st.typed.is_empty() {
                format!("Drawing {} · Enter to write it", st.typed)
            } else if col.is_some() {
                "Type a drawing number, or X for an empty cel".into()
            } else {
                "Click a cell to write on the sheet".into()
            };
            let l = f.lay_out(&say, &Style::body(12.0, subtle()).weight(600), None);
            f.put_text(&l, body.x, foot_y + (foot_h - l.height) / 2.0);
        }
    }

    // its keys, while a layer cell is picked (not while typing in a field)
    if let Some(SheetCol::Layer(li)) = col
        && !f.typing()
    {
        for d in 0..10 {
            if f.take_key(&d.to_string(), false) && s.panel.sheet.typed.len() < 4 {
                s.panel.sheet.typed.push(char::from(b'0' + d as u8));
            }
        }
        // X, Delete, or Backspace with nothing typed: an empty cel, and on to the next frame
        // (as the current app's sheet)
        let mut write: Option<String> = None;
        let mut emptied = false;
        if f.take_key("BackSpace", false) && s.panel.sheet.typed.pop().is_none() {
            emptied = true;
        }
        if f.take_key("x", false) || f.take_key("Delete", false) {
            emptied = true;
        }
        if emptied {
            s.panel.sheet.typed.clear();
            write = Some("x".into());
        }
        let enter = f.take_key("Return", false);
        let down = f.take_key("Down", false);
        if (enter || down) && !s.panel.sheet.typed.is_empty() {
            let w = std::mem::take(&mut s.panel.sheet.typed);
            // ("0" alone: an empty cel)
            write = Some(if w.trim_start_matches('0').is_empty() {
                "x".into()
            } else {
                w
            });
        }
        // (a number it can't write keeps the sheet on this frame)
        let mut refused = false;
        if let Some(w) = write {
            let numbers = s
                .sheet
                .tracks
                .get(li)
                .map(|t| t.drawing_numbers())
                .unwrap_or_default();
            let known = numbers.len();
            let ok = w == "x" || w.parse::<usize>().is_ok_and(|n| n >= 1 && n <= known + 1);
            if ok {
                s.panel.sheet.message.clear();
                s.actions
                    .push(Action::Other(format!("{}{} {w}", ops::SET_KEY, s.frame)));
            } else {
                refused = true;
                let name = s.layers.get(li).map_or("", |l| l.name.as_str());
                s.panel.sheet.message = if known > 0 {
                    format!(
                        "{name} has drawings 1–{known} here. Type {} for a new one.",
                        known + 1
                    )
                } else {
                    format!("Type 1 for {name}'s first drawing.")
                };
            }
        }
        // the arrows move about the sheet (Enter / ↓ after writing: on to the next frame)
        let step = |s: &mut State, df: i64| {
            let f2 = (s.frame as i64 + df).clamp(0, rows as i64 - 1) as u32;
            s.frame = f2;
            s.actions.push(Action::GoToFrame(f2));
            crate::shell::engine::frames::derive(s);
        };
        if (enter || down || emptied) && !refused {
            step(s, 1);
        }
        if f.take_key("Up", false) {
            step(s, -1);
        }
        let pos = layers.iter().position(|&i| i == li);
        if f.take_key("Left", false) {
            let c = match pos {
                Some(0) | None => SheetCol::Dialogue,
                Some(k) => SheetCol::Layer(layers[k - 1]),
            };
            s.panel.sheet.col = Some(c);
            if let SheetCol::Layer(i) = c {
                s.active_layer = i;
            }
        }
        if f.take_key("Right", false)
            && let Some(k) = pos
            && k + 1 < layers.len()
        {
            s.panel.sheet.col = Some(SheetCol::Layer(layers[k + 1]));
            s.active_layer = layers[k + 1];
        }
        if f.take_key("Escape", false) {
            s.panel.sheet.col = None;
            s.panel.sheet.typed.clear();
        }
    }
}

fn sheet_col_key(c: SheetCol) -> String {
    match c {
        SheetCol::Action => "action".into(),
        SheetCol::Dialogue => "dialogue".into(),
        SheetCol::Layer(i) => format!("layer{i}"),
    }
}

/// What a layer's cell shows on a frame: its text (a drawing's number where it starts, ×
/// an empty cel, S a static layer's first frame) and whether it's a held frame (a line).
fn sheet_cell(s: &State, li: usize, fr: u32) -> (String, bool) {
    let Some(t) = s.sheet.tracks.get(li) else {
        return (String::new(), false);
    };
    if t.kind == 'S' {
        if fr >= s.frames || t.static_drawing() == 0 {
            return (String::new(), false);
        }
        return if fr == 0 {
            ("S".into(), false)
        } else {
            (String::new(), true)
        };
    }
    let Some((i, start)) = t.at(fr) else {
        return (String::new(), false);
    };
    let d = t.cels[i].drawing;
    if start != fr {
        return (String::new(), d != 0);
    }
    if d == 0 {
        return ("×".into(), false);
    }
    let n = t.drawing_numbers().get(&d).copied();
    (n.map_or("?".into(), |n| n.to_string()), false)
}

fn notes(f: &mut Frame, body: Rect, s: &mut State) {
    let t = f.theme();
    let mut y = body.y;
    let open = s.notes.iter().filter(|n| !n.resolved).count();
    let title = format!("Notes on {}", s.cut_name);
    y += heading(f, body.x, y, body.w, &title, &format!("{open} open")) + GAP;

    // the foot: a field and Post, under their label
    let row_h = t.control_height;
    let row_y = body.bottom() - row_h;
    let lab = f.lay_out(
        &format!("Add a note at frame {}", s.frame + 1),
        &Style::body(12.0, subtle()).weight(600),
        None,
    );
    let lab_y = row_y - 6.0 - lab.height;
    f.put_text(&lab, body.x, lab_y);
    let pw = f
        .lay_out("Post", &Style::body(13.0, t.on_dark).weight(600), None)
        .width
        + 24.0;
    let mut draft = std::mem::take(&mut s.panel.draft);
    f.row_in(Rect::new(body.x, row_y, body.w, row_h), 6.0, |f| {
        f.text_field(
            "panel/note-draft",
            &mut draft,
            "Type a note",
            body.w - pw - 6.0,
        );
    });
    let pr = Rect::new(body.right() - pw, row_y, pw, row_h);
    hit!(s, pr, "post");
    if dark_button(f, "panel/post", pr, "Post") && !draft.trim().is_empty() {
        let n = crate::shell::notes_ui::new_note(s, &draft, s.frame, None, false);
        crate::shell::notes_ui::add(s, n);
        s.panel.note = Some(s.notes.len() - 1);
        s.actions.push(Action::Other("Post note".into()));
        draft.clear();
    }
    s.panel.draft = draft;

    let area = Rect::new(body.x, y, body.w, (lab_y - GAP - y).max(0.0));
    let gap = 8.0;
    let picked = picked_note(s);
    let notes = s.notes.clone();
    list(
        f,
        "panel/notes",
        area,
        |f, w| {
            let hs: f32 = notes
                .iter()
                .map(|n| {
                    let (who, _, text) = note_text(f, n, w);
                    note_height(&who, &text)
                })
                .sum();
            hs + gap * notes.len().saturating_sub(1) as f32
        },
        |f, r| {
            let mut y = r.y;
            for (i, n) in notes.iter().enumerate() {
                let (who, at, text) = note_text(f, n, r.w);
                let h = note_height(&who, &text);
                let nr = Rect::new(r.x, y, r.w, h);
                y += h + gap;
                hit!(s, nr, "note/{i}");
                let res = f.interact(id(&format!("panel/note/{i}")), nr);
                context_menu(f, s, NOTE_MENU, nr, i, res.context);
                if res.clicked {
                    s.panel.note = Some(i);
                    s.actions.push(Action::GoToFrame(n.frame));
                }
                let on = picked == Some(i) || res.clicked;
                let bg = if on {
                    note()
                } else if res.hovered {
                    mix(paper(), t.line, 0.4)
                } else {
                    paper()
                };
                f.put(Quad::rect(nr.x, nr.y, nr.w, nr.h, bg).radius(14.0));
                // the author's colour, with the note's number
                let d = 30.0;
                f.put(Quad::rect(nr.x + 10.0, nr.y + 10.0, d, d, n.colour).radius(d / 2.0));
                let num = f.lay_out(
                    &(i + 1).to_string(),
                    &Style::body(12.0, hex(0xFFFFFF)).weight(700),
                    None,
                );
                f.put_text(
                    &num,
                    nr.x + 10.0 + (d - num.width) / 2.0,
                    nr.y + 10.0 + (d - num.height) / 2.0,
                );
                let tx = nr.x + 10.0 + d + 10.0;
                f.put_text(&who, tx, nr.y + 10.0);
                f.put_text(&at, tx + who.width, nr.y + 10.0);
                f.put_text(&text, tx, nr.y + 10.0 + who.height + 3.0);
            }
        },
    );
}

// ---- right-click menus ----

/// A menu's heading and items (text, hint; "-" for a separator), for item `i` of the list
/// the menu `name` is for.
fn menu_items(s: &State, name: &str, i: usize) -> Option<(String, Vec<(String, String)>)> {
    let it = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        list.iter()
            .map(|(t, h)| (t.to_string(), h.to_string()))
            .collect()
    };
    match name {
        COLOUR_MENU => {
            let (name, c) = s.palette.get(i)?;
            let hx = hex_name(*c);
            Some((
                format!("{name} · {hx}"),
                it(&[
                    ("Make it the colour you’re painting with", ""),
                    ("Rename…", ""),
                    ("-", ""),
                    ("Copy hex code", hx.as_str()),
                    ("-", ""),
                    ("Delete", ""),
                ]),
            ))
        }
        PALETTE_MENU => {
            let mut items = it(&[
                ("Add the colour you’re painting with", ""),
                ("New palette", ""),
                ("Rename palette…", ""),
                ("Palette from a picture…", ""),
            ]);
            // the content packs' palettes, each named with its pack
            let from = crate::shell::palettes::from_packs();
            if !from.is_empty() {
                items.push(("-".into(), String::new()));
                for (_, label, pack) in from {
                    items.push((label, pack));
                }
            }
            items.extend(it(&[("-", ""), ("Delete palette", "")]));
            Some((s.palette_name.clone(), items))
        }
        NOTE_MENU => {
            let n = s.notes.get(i)?;
            let mut items = it(&[
                ("Reply", ""),
                (if n.resolved { "Open again" } else { "Resolve" }, "✓"),
            ]);
            items.push((format!("Jump to frame {}", n.frame + 1), String::new()));
            items.extend(it(&[("-", ""), ("Copy link", ""), ("Delete", "")]));
            Some((format!("Note {} · {}", i + 1, n.author), items))
        }
        LAYER_MENU => {
            let l = s.layers.get(i)?;
            let n = s.layers.len();
            let tick = |on: bool| if on { "✓" } else { "" }.to_string();
            let mut items = it(&[("Rename…", "F2"), ("Duplicate", "")]);
            // (not the bottom layer, nor into an adjustment layer)
            if i + 1 < n && !s.layers[i + 1].adjust {
                items.push(("Merge down".into(), String::new()));
            }
            items.push(("-".into(), String::new()));
            items.push((
                format!("Blend mode: {}…", blend_name(l.blend)),
                String::new(),
            ));
            let stage = s
                .sheet
                .tracks
                .get(i)
                .and_then(|t| s.stages.get(&t.layer))
                .and_then(|st| {
                    crate::shell::engine::frames::STAGE_NAMES
                        .iter()
                        .find(|(k, _)| k == st)
                })
                .map_or("none", |(_, n)| *n);
            items.push((format!("Stage: {stage}…"), String::new()));
            // a layer to trace this one on, in each later stage
            for st in crate::shell::engine::frames::trace_stages_of(s, i) {
                items.push((crate::shell::engine::frames::trace_item(st), String::new()));
            }
            if i + 1 < n {
                items.push(("Clip to below".into(), tick(l.clip)));
            }
            if !l.adjust {
                let lid = s.sheet.tracks.get(i).map_or(0, |t| t.layer);
                items.push((
                    REFERENCE_ITEM.into(),
                    tick(lid != 0 && s.tooling.paint_inside == lid),
                ));
                items.push(("Alpha lock".into(), tick(l.alpha_lock)));
                items.push(("Layer style…".into(), tick(l.styled)));
                let keyed = s
                    .sheet
                    .tracks
                    .get(i)
                    .is_some_and(|t| s.motion.contains_key(&t.layer));
                items.push(("Motion keys…".into(), tick(keyed)));
                items.push((COMPS_ITEM.into(), String::new()));
                items.push((ALIGN_ITEM.into(), String::new()));
            } else {
                items.push(("Change the adjustment…".into(), String::new()));
            }
            if l.fill {
                items.push((FILL_CHANGE.into(), String::new()));
            }
            if l.shape {
                items.push((SHAPE_CHANGE.into(), String::new()));
                items.push((crate::shell::engine::files::SVG.into(), String::new()));
            }
            items.push(("-".into(), String::new()));
            if l.mask {
                items.push(("Paint on the mask".into(), tick(l.editing_mask)));
                items.extend(it(&[("Apply mask", ""), ("Delete mask", "")]));
            } else {
                items.push(("Add mask".into(), String::new()));
            }
            // a text or line layer made plain pixels (the current app's Rasterize /
            // Convert to pixels)
            if l.text {
                items.push(("Rasterize".into(), String::new()));
            } else if l.lines || l.fill || l.smart || l.live_copy || l.linked || l.shape {
                items.push(("Convert to pixels".into(), String::new()));
            } else if !l.adjust {
                items.push((SMART_ITEM.into(), String::new()));
            }
            if !l.adjust {
                items.push((LIVE_COPY_ITEM.into(), String::new()));
            }
            items.push(("-".into(), String::new()));
            items.push(("New line layer".into(), String::new()));
            items.push((FILL_NEW.into(), String::new()));
            if l.group != 0 && s.groups.iter().any(|g| g.id == l.group) {
                items.push(("Leave group".into(), String::new()));
            } else {
                items.push(("New group".into(), String::new()));
            }
            if n > 1 {
                items.push(("-".into(), String::new()));
                items.push(("Delete layer".into(), String::new()));
            }
            Some((l.name.clone(), items))
        }
        GROUP_MENU => {
            let g = s.groups.iter().find(|g| g.id as usize == i)?;
            let mut items = it(&[
                ("Rename…", ""),
                ("Move group up", ""),
                ("Move group down", ""),
                ("-", ""),
                ("Ungroup", ""),
                ("Merge group", ""),
            ]);
            // (not when it holds every layer: there'd be none left)
            if s.layers.iter().any(|l| l.group != g.id) {
                items.extend(it(&[("-", ""), ("Delete group", "")]));
            }
            Some((format!("Group · {}", g.name), items))
        }
        STAGE_MENU => {
            let l = s.layers.get(i)?;
            let now = s.sheet.tracks.get(i).and_then(|t| s.stages.get(&t.layer));
            let tick = |on: bool| if on { "✓" } else { "" }.to_string();
            let mut items: Vec<(String, String)> = crate::shell::engine::frames::STAGE_NAMES
                .iter()
                .map(|(k, n)| (n.to_string(), tick(now.is_some_and(|x| x == k))))
                .collect();
            items.push(("No stage (every view)".into(), tick(now.is_none())));
            items.push(("-".into(), String::new()));
            items.push(("Sort layers into stages".into(), String::new()));
            Some((format!("Stage · {}", l.name), items))
        }
        PAINT_BLEND_MENU => {
            let mut items = Vec::new();
            for (gi, group) in brush::Blend::GROUPS.iter().enumerate() {
                if gi > 0 {
                    items.push(("-".into(), String::new()));
                }
                for b in group.iter() {
                    items.push((
                        b.label().to_string(),
                        if *b == s.panel.paint_blend { "✓" } else { "" }.to_string(),
                    ));
                }
            }
            Some(("The brush paints in".to_string(), items))
        }
        BLEND_MENU => {
            let l = s.layers.get(i)?;
            // grouped as Photoshop does: normal, darken, lighten, contrast, compare, colour
            let mut items = Vec::new();
            for (gi, group) in brush::Blend::GROUPS.iter().enumerate() {
                if gi > 0 {
                    items.push(("-".into(), String::new()));
                }
                for b in group.iter() {
                    items.push((
                        b.label().to_string(),
                        if *b == l.blend { "✓" } else { "" }.to_string(),
                    ));
                }
            }
            Some((format!("Blend mode · {}", l.name), items))
        }
        _ => None,
    }
}

/// The Layers menu's shape layer item.
const SHAPE_CHANGE: &str = "Change the shape…";

/// The Layers menu's fill layer items.
const FILL_NEW: &str = "New fill layer…";
const FILL_CHANGE: &str = "Change the fill…";

/// The Layers menu's live copy item.
const LIVE_COPY_ITEM: &str = "New live copy";

/// The Layers menu's smart layer item.
const SMART_ITEM: &str = "Make smart layer";

/// The Layers menu's layer comps item.
const COMPS_ITEM: &str = "Layer comps…";

/// The Layers menu's Align and distribute item.
const ALIGN_ITEM: &str = "Align and distribute…";

/// What a layer's or group's menu item does.
fn layer_menu_picked(f: &mut Frame, s: &mut State, name: &str, i: usize, item: &str) {
    use crate::shell::engine::frames::ops;
    let op = |s: &mut State, o: &str| s.actions.push(Action::Other(o.to_string()));
    if name == GROUP_MENU {
        let g = i as u32;
        match item {
            "Rename…" => start_rename(s, Renaming::Group(g)),
            "Move group up" => op(s, &ops::group_op(ops::GROUP_UP, g)),
            "Move group down" => op(s, &ops::group_op(ops::GROUP_DOWN, g)),
            "Ungroup" => op(s, &ops::group_op(ops::UNGROUP, g)),
            "Merge group" => op(s, &ops::group_op(ops::MERGE_GROUP, g)),
            "Delete group" => op(s, &ops::group_op(ops::DELETE_GROUP, g)),
            _ => {}
        }
        return;
    }
    if i >= s.layers.len() {
        return;
    }
    // (about this layer: it becomes the active one first)
    s.active_layer = i;
    s.panel.group = None;
    if name == BLEND_MENU {
        if let Some(b) = brush::Blend::ALL.into_iter().find(|b| b.label() == item) {
            s.layers[i].blend = b;
        }
        return;
    }
    if name == STAGE_MENU {
        use crate::shell::engine::frames::STAGE_NAMES;
        if item == ops::SORT_STAGES {
            op(s, ops::SORT_STAGES);
        } else if let Some((k, _)) = STAGE_NAMES.iter().find(|(_, n)| *n == item) {
            op(s, &format!("{}{k}", ops::SET_STAGE));
        } else if item.starts_with("No stage") {
            op(s, &format!("{}none", ops::SET_STAGE));
        }
        return;
    }
    match item {
        "Rename…" => {
            if let Some(id) = s.sheet.tracks.get(i).map(|t| t.layer) {
                start_rename(s, Renaming::Layer(id));
            }
        }
        "Duplicate" => op(s, ops::DUPLICATE_LAYER),
        t if t.starts_with("New ") && t.ends_with(" layer from this") => {
            use crate::shell::engine::frames::{STAGE_NAMES, trace_item};
            if let Some((k, _)) = STAGE_NAMES.iter().find(|(k, _)| trace_item(k) == t) {
                op(s, &format!("{}{k}", ops::TRACE));
            }
        }
        "Merge down" => op(s, ops::MERGE_DOWN),
        "Layer style…" => {
            if let Some(id) = s.sheet.tracks.get(i).map(|t| t.layer) {
                let name = s.layers[i].name.clone();
                s.dialogs.style.show(id, &name);
            }
        }
        COMPS_ITEM => s.comps_ui = true,
        ALIGN_ITEM => {
            let picked = !picked_layers(s).is_empty();
            s.dialogs.align.show(picked);
        }
        SMART_ITEM => op(s, "Layer: make smart"),
        LIVE_COPY_ITEM => op(s, "Layer: live copy"),
        "Motion keys…" => {
            s.motion_ui = s.sheet.tracks.get(i).map(|t| t.layer);
        }
        "Change the adjustment…" => op(s, crate::shell::engine::adjust::CHANGE_LAYER),
        "Clip to below" => s.layers[i].clip = !s.layers[i].clip,
        "Alpha lock" => s.layers[i].alpha_lock = !s.layers[i].alpha_lock,
        REFERENCE_ITEM => {
            // the reference (or not): colouring on other layers stays inside its lines, and
            // the fill takes them
            let lid = s.sheet.tracks.get(i).map_or(0, |t| t.layer);
            let t = &mut s.tooling;
            if t.paint_inside == lid {
                t.paint_inside = 0;
                if t.fill_ref == lid {
                    t.fill_ref = 0;
                    t.fill_across = false;
                }
            } else {
                t.paint_inside = lid;
                t.fill_ref = lid;
            }
        }
        "Paint on the mask" => op(s, ops::EDIT_MASK),
        "Apply mask" => op(s, ops::APPLY_MASK),
        "Delete mask" => op(s, ops::DELETE_MASK),
        "Add mask" => op(s, ops::ADD_MASK),
        "New group" => op(s, ops::NEW_GROUP),
        "New line layer" => op(s, "Layer: new line layer"),
        FILL_NEW => {
            let c = [s.colour[0], s.colour[1], s.colour[2]];
            s.dialogs.fill.show_new(c);
        }
        SHAPE_CHANGE => {
            if let Some(id) = s.sheet.tracks.get(i).map(|t| t.layer) {
                let name = s.layers[i].name.clone();
                s.dialogs.shape.show(id, &name);
            }
        }
        x if x == crate::shell::engine::files::SVG => op(s, x),
        FILL_CHANGE => {
            if let Some(id) = s.sheet.tracks.get(i).map(|t| t.layer) {
                let name = s.layers[i].name.clone();
                s.dialogs.fill.show(id, &name);
            }
        }
        "Rasterize" | "Convert to pixels" => op(s, "Layer: to pixels"),
        "Leave group" => op(s, ops::LEAVE_GROUP),
        "Delete layer" => op(s, ops::DELETE_LAYER),
        st if st.starts_with("Stage:") => {
            // the stages, where this menu was
            let p = f.pointer();
            s.panel.menu_for = i;
            let sc = s.panel.screen;
            let (w, h) = (220.0, 12.0 + 26.0 + 32.0 * 10.0 + 9.0);
            let x = p.x.min(sc.right() - 8.0 - w).max(sc.x);
            let y = p.y.min(sc.bottom() - 8.0 - h).max(sc.y);
            f.open(STAGE_MENU, x, y);
            #[cfg(test)]
            {
                s.panel.menu_at = Rect::new(x, y, w, h);
            }
        }
        b if b.starts_with("Blend mode") => {
            // the blend modes, where this menu was
            let p = f.pointer();
            s.panel.menu_for = i;
            let sc = s.panel.screen;
            // 26 modes in 6 groups (5 lines between): as tall as the window lets it (it scrolls)
            let full = 12.0 + 26.0 + 32.0 * brush::Blend::ALL.len() as f32 + 9.0 * 5.0;
            let (w, h) = (220.0, full.min(sc.h - 16.0));
            let x = p.x.min(sc.right() - 8.0 - w).max(sc.x);
            let y = p.y.min(sc.bottom() - 8.0 - h).max(sc.y);
            f.open(BLEND_MENU, x, y);
            #[cfg(test)]
            {
                s.panel.menu_at = Rect::new(x, y, w, h);
            }
        }
        _ => {}
    }
}

/// A right-click on `r` (item `i`) opens the menu `name` at the pointer, moved to stay in
/// the window (the panel is at its right edge).
fn context_menu(f: &mut Frame, s: &mut State, name: &str, r: Rect, i: usize, context: bool) {
    f.context_area(name, r);
    if !context {
        return;
    }
    s.panel.menu_for = i;
    let Some((head, items)) = menu_items(s, name, i) else {
        return;
    };
    // the menu's size, measured as the toolkit's menu measures it
    let t = f.theme();
    let mut w = f
        .lay_out(
            &head.to_uppercase(),
            &Style::body(11.0, t.on_dark_muted).weight(600),
            None,
        )
        .width;
    let mut h = 12.0 + 26.0;
    for (text, hint) in &items {
        if text == "-" {
            h += 9.0;
            continue;
        }
        h += 32.0;
        let mut iw = f
            .lay_out(text, &Style::body(13.0, t.on_dark).weight(500), None)
            .width;
        if !hint.is_empty() {
            iw += f
                .lay_out(hint, &Style::body(12.0, t.on_dark_muted), None)
                .width
                + 24.0;
        }
        w = w.max(iw);
    }
    let w = w.max(160.0) + 20.0 + 12.0;
    let p = f.pointer();
    let sc = s.panel.screen;
    let x = p.x.min(sc.right() - 8.0 - w).max(sc.x);
    let y = p.y.min(sc.bottom() - 8.0 - h).max(sc.y);
    f.open(name, x, y);
    #[cfg(test)]
    {
        s.panel.menu_at = Rect::new(x, y, w, h);
    }
}

fn menus(f: &mut Frame, s: &mut State) {
    let i = s.panel.menu_for;
    crate::shell::brushes_ui::brush_menu(f, s);
    for name in [
        COLOUR_MENU,
        PALETTE_MENU,
        NOTE_MENU,
        LAYER_MENU,
        GROUP_MENU,
        BLEND_MENU,
        PAINT_BLEND_MENU,
        STAGE_MENU,
    ] {
        if !f.is_open(name) {
            continue;
        }
        let Some((head, items)) = menu_items(s, name, i) else {
            f.close();
            continue;
        };
        let Some(item) = f.menu(name, |m| {
            // (the blend modes: 27 of them, so a short list that scrolls with the wheel)
            if name == BLEND_MENU || name == PAINT_BLEND_MENU {
                m.max_height(300.0);
            }
            m.head(&head);
            for (text, hint) in &items {
                if text == "-" {
                    m.separator();
                } else if text.starts_with("Delete") {
                    m.danger(text, hint);
                } else {
                    m.item(text, hint);
                }
            }
        }) else {
            continue;
        };
        if name == PAINT_BLEND_MENU {
            if let Some(b) = brush::Blend::ALL.into_iter().find(|b| b.label() == item) {
                s.panel.paint_blend = b;
            }
        } else if [LAYER_MENU, GROUP_MENU, BLEND_MENU, STAGE_MENU].contains(&name) {
            layer_menu_picked(f, s, name, i, &item);
        } else if name == COLOUR_MENU || name == PALETTE_MENU {
            let act = match item.as_str() {
                "Make it the colour you’re painting with" => format!("Palette: set {i}"),
                "Rename…" => {
                    start_rename(s, Renaming::Colour(i));
                    continue;
                }
                "Delete" => format!("Palette: remove {i}"),
                "Copy hex code" => {
                    s.copy_text = s.palette.get(i).map(|(_, c)| hex_name(*c));
                    continue;
                }
                "Add the colour you’re painting with" => "Palette: add".into(),
                "New palette" => "Palette: new".into(),
                "Rename palette…" => {
                    start_rename(s, Renaming::Palette);
                    continue;
                }
                "Palette from a picture…" => crate::shell::engine::files::PALETTE_PICTURE.into(),
                "Delete palette" => "Palette: delete".into(),
                x if x.starts_with("Add “") => {
                    // (a content pack's palette, by its label: unique in the menu)
                    match crate::shell::palettes::from_packs()
                        .into_iter()
                        .find(|(_, label, _)| label == x)
                    {
                        Some((act, ..)) => act,
                        None => continue,
                    }
                }
                _ => continue,
            };
            s.actions.push(Action::Other(act));
        } else if name == NOTE_MENU && item.starts_with("Jump to frame") {
            s.panel.note = Some(i);
            s.actions.push(Action::GoToFrame(s.notes[i].frame));
        } else if name == NOTE_MENU && crate::shell::notes_ui::menu(s, &item, i) {
        } else {
            let what = match name {
                COLOUR_MENU => s.palette[i].0.clone(),
                _ => format!("note {}", i + 1),
            };
            s.actions.push(Action::Other(format!("{item} ({what})")));
        }
    }
}

// ---- colour maths ----

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Straight RGBA → hue (degrees), saturation, value.
pub fn rgb_to_hsv(c: [f32; 4]) -> [f32; 3] {
    let [r, g, b, _] = c;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max <= 0.0 { 0.0 } else { d / max };
    [h, s, max]
}

/// Hue (degrees), saturation, value → straight RGBA, opaque.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 4] {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m, 1.0]
}

/// "#RRGGBB".
pub fn hex_name(c: [f32; 4]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", b(c[0]), b(c[1]), b(c[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_panel_shows_the_palettes_picked_lately_the_oldest_going_first() {
        let mut s = State::demo();
        s.palettes = (0..6).map(|i| (format!("P{i}"), Vec::new())).collect();
        s.settings.palettes_shown = 3;
        let pick = |s: &mut State, i: usize| {
            s.palette_at = i;
            recent_palettes(s)
        };
        assert_eq!(pick(&mut s, 0), Vec::<usize>::new());
        assert_eq!(pick(&mut s, 1), vec![0]);
        assert_eq!(pick(&mut s, 2), vec![1, 0]);
        // a fourth: the oldest (0) goes
        assert_eq!(pick(&mut s, 3), vec![2, 1]);
        // one shown again comes to the front
        assert_eq!(pick(&mut s, 1), vec![3, 2]);
        s.settings.palettes_shown = 4;
        assert_eq!(pick(&mut s, 5), vec![1, 3, 2]);
        s.settings.palettes_shown = 1;
        assert_eq!(pick(&mut s, 4), Vec::<usize>::new());
        // one deleted: those after it are found where they moved; another project's
        // palettes: none of the old ones
        s.settings.palettes_shown = 4;
        s.panel.palette_recent.clear();
        pick(&mut s, 1);
        pick(&mut s, 3);
        assert_eq!(pick(&mut s, 5), vec![3, 1]);
        s.palettes.remove(2);
        s.palette_at = 4;
        assert_eq!(
            recent_palettes(&mut s),
            vec![2, 1],
            "P3 now 2nd, P1 where it was"
        );
        s.palettes = (0..3).map(|i| (format!("Q{i}"), Vec::new())).collect();
        s.palette_at = 0;
        assert_eq!(recent_palettes(&mut s), Vec::<usize>::new());
    }
    use crate::shell::layout;
    use krayumi_gpu::{DmabufImage, Error, Gpu, Renderer2d};
    use krayumi_ui::ui::Ui;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;

    #[test]
    fn a_swatchs_menu_copies_its_hex_code() {
        let mut s = State::demo();
        s.palette = vec![("Skin".into(), [1.0, 0.5, 0.0, 1.0])];
        let (head, items) = menu_items(&s, COLOUR_MENU, 0).expect("the menu");
        assert_eq!(head, "Skin · #FF8000");
        assert!(
            items
                .iter()
                .any(|(t, h)| t == "Copy hex code" && h == "#FF8000")
        );
    }

    /// The panel alone in a 1440 × 900 window, driven with simulated input.
    struct Harness {
        r: Renderer2d,
        ui: Ui,
        s: State,
        gpu: Gpu,
    }

    fn harness(w: Workspace) -> Option<Harness> {
        let gpu = match Gpu::new() {
            Ok(g) => g,
            Err(e @ (Error::NoLoader(_) | Error::NoDevice(_))) => {
                eprintln!("skipped: {e}");
                return None;
            }
            Err(e) => panic!("{e}"),
        };
        let r = Renderer2d::new(&gpu).unwrap();
        let mut ui = Ui::new(1.0);
        ui.text.wait_for_fonts();
        let mut s = State::demo();
        s.workspace = w;
        let mut h = Harness { r, ui, s, gpu };
        h.pass();
        Some(h)
    }

    impl Harness {
        /// A pass; whether it drew anything new.
        fn pass(&mut self) -> bool {
            let panel = layout::regions(W, H, self.s.workspace).panel;
            let s = &mut self.s;
            self.ui
                .pass(&mut self.r, W, H, |f| build(f, panel, s))
                .is_some()
        }
        /// With `PP_SAVE` set (a folder), the window as it is now, as `<name>.png`.
        fn save(&mut self, name: &str) {
            let Ok(dir) = std::env::var("PP_SAVE") else {
                return;
            };
            let frame = DmabufImage::new(&self.gpu, W as u32, H as u32, &[]).unwrap();
            self.r
                .draw(&self.gpu, &frame, self.ui.theme.paper, self.ui.shown())
                .unwrap();
            let px = self.gpu.read_back(&frame).unwrap();
            let rgba: Vec<u8> = px.chunks(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W as u32, H as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.write_header().unwrap().write_image_data(&rgba).unwrap();
        }
        fn at(&self, name: &str) -> Rect {
            self.s
                .panel
                .hits
                .iter()
                .chain(&self.s.panel.picker.hits)
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("{name} isn't drawn"))
                .1
        }
        fn shown(&self, name: &str) -> bool {
            self.s
                .panel
                .hits
                .iter()
                .chain(&self.s.panel.picker.hits)
                .any(|(n, _)| n == name)
        }
        fn click_at(&mut self, x: f32, y: f32) {
            self.ui.pointer_moved(x, y);
            self.pass();
            self.ui.pointer_button(true);
            self.pass();
            self.ui.pointer_button(false);
            self.pass();
        }
        fn click(&mut self, name: &str) {
            let r = self.at(name);
            self.click_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
        }
        /// Right-click `name`; returns where its menu is (the pointer, kept in the window).
        fn right_click(&mut self, name: &str) {
            let r = self.at(name);
            self.ui.pointer_moved(r.x + r.w / 2.0, r.y + r.h / 2.0);
            self.pass();
            self.ui.pointer_context();
            self.pass();
            // the menu's first pass marks its area
            self.pass();
        }
    }

    /// Where a menu's entries are: below its padding and heading, separators 9 px.
    fn entry_y(menu_y: f32, items: &[&str], entry: &str) -> f32 {
        let mut y = menu_y + 6.0 + 26.0;
        for it in items {
            if *it == entry {
                return y + 16.0;
            }
            y += if *it == "-" { 9.0 } else { 32.0 };
        }
        panic!("no {entry}");
    }

    /// The brush creator: its sample stroke comes, the try-it canvas paints, Save keeps the
    /// brush and picks it.
    #[test]
    fn the_brush_creator_previews_tries_and_saves() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        crate::paths::TEST_HOME
            .with(|x| *x.borrow_mut() = Some(crate::paths::test_root().join("creator-ui")));
        let win = Rect::new(0.0, 0.0, W, H);
        let pass = |h: &mut Harness| {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::creator::window(f, win, s));
        };
        let at = |h: &Harness, name: &str| -> Rect {
            h.s.panel
                .picker
                .creator
                .as_ref()
                .unwrap()
                .hits
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("{name} isn't drawn"))
                .1
        };
        h.s.panel.picker.creator = Some(crate::shell::creator::Creator::new(Some("deevad-liner")));
        let t0 = std::time::Instant::now();
        loop {
            pass(&mut h);
            let c = h.s.panel.picker.creator.as_ref().expect("still open");
            if c.preview_inked().is_some() || t0.elapsed().as_secs() > 20 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let inked = h.s.panel.picker.creator.as_ref().unwrap().preview_inked();
        assert!(
            inked.is_some_and(|n| n > 300),
            "the sample stroke: {inked:?}"
        );
        // a stroke on the try-it canvas
        let pad = at(&h, "creator/pad");
        h.ui.pointer_moved(pad.x + 40.0, pad.y + pad.h / 2.0);
        pass(&mut h);
        h.ui.pointer_button(true);
        pass(&mut h);
        for k in 1..30 {
            h.ui.pointer_moved(
                pad.x + 40.0 + k as f32 * 10.0,
                pad.y + pad.h / 2.0 + (k as f32 * 0.4).sin() * 30.0,
            );
            pass(&mut h);
        }
        h.ui.pointer_button(false);
        pass(&mut h);
        let painted = h.s.panel.picker.creator.as_ref().unwrap().pad_inked();
        assert!(painted > 200, "the try-it canvas: {painted}");
        h.save("brush-creator-shape");
        // another group
        let g = at(&h, "creator/group/4");
        h.ui.pointer_moved(g.x + 20.0, g.y + 10.0);
        pass(&mut h);
        h.ui.pointer_button(true);
        pass(&mut h);
        h.ui.pointer_button(false);
        pass(&mut h);
        pass(&mut h);
        assert_eq!(h.s.panel.picker.creator.as_ref().unwrap().group, 4);
        h.save("brush-creator");
        // Save
        let b = at(&h, "creator/save");
        h.ui.pointer_moved(b.x + b.w / 2.0, b.y + b.h / 2.0);
        pass(&mut h);
        h.ui.pointer_button(true);
        pass(&mut h);
        h.ui.pointer_button(false);
        pass(&mut h);
        assert!(h.s.panel.picker.creator.is_none(), "closed");
        assert!(
            crate::shell::engine::brushes::is_custom(&h.s.brush_id),
            "the new brush is in use: {}",
            h.s.brush_id
        );
    }

    /// Deleting one of My brushes asks first (Settings): Escape keeps it, Delete deletes it;
    /// not asking, it goes at once.
    #[test]
    fn deleting_one_of_my_brushes_asks_first() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        use crate::shell::brushes_ui::menu_picked;
        use crate::shell::engine::brushes::mine;
        let win = Rect::new(0.0, 0.0, W, H);
        let pass = |h: &mut Harness| {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        };
        let there = |id: &str| mine::list().iter().any(|b| b.id == id);
        let a = mine::duplicate("deevad-2b-pencil").unwrap().id;
        h.s.settings.favourite_brushes.push(a.clone());
        assert!(h.s.settings.ask_to_delete);
        menu_picked(&mut h.s, &a, "Delete");
        assert!(there(&a), "not yet: asked");
        assert_eq!(h.s.panel.picker.confirm_delete.as_deref(), Some(a.as_str()));
        pass(&mut h);
        pass(&mut h);
        assert!(h.ui.overlay_open(), "the question shows");
        // Escape: kept
        h.ui.key(krayumi_ui::ui::Key {
            name: "Escape".into(),
            text: None,
            ctrl: false,
            shift: false,
            alt: false,
        });
        pass(&mut h);
        pass(&mut h);
        assert!(h.s.panel.picker.confirm_delete.is_none(), "put away");
        assert!(!h.ui.overlay_open());
        assert!(there(&a), "Escape keeps it");
        // asked again: Delete (the right-hand button of the row under the text)
        menu_picked(&mut h.s, &a, "Delete");
        pass(&mut h);
        pass(&mut h);
        let c = crate::shell::kit::modal_content(win, (440.0, 230.0));
        let mut y = c.y;
        while h.s.panel.picker.confirm_delete.is_some() && y < c.bottom() {
            h.ui.pointer_moved(c.right() - 30.0, y);
            pass(&mut h);
            h.ui.pointer_button(true);
            pass(&mut h);
            h.ui.pointer_button(false);
            pass(&mut h);
            y += 4.0;
        }
        assert!(h.s.panel.picker.confirm_delete.is_none(), "answered");
        assert!(!there(&a), "Delete deletes it");
        assert!(!h.s.settings.favourite_brushes.contains(&a));
        // not asking: at once
        let b = mine::duplicate("deevad-2b-pencil").unwrap().id;
        h.s.settings.ask_to_delete = false;
        menu_picked(&mut h.s, &b, "Delete");
        assert!(!there(&b), "gone at once");
        assert!(h.s.panel.picker.confirm_delete.is_none());
    }

    /// Settings › Keyboard shortcuts draws (a changed key with its Reset, one waiting).
    #[test]
    fn the_shortcuts_settings_draw() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let win = Rect::new(0.0, 0.0, W, H);
        h.s.dialogs.settings.open = true;
        h.s.dialogs.settings.section = 3;
        h.s.settings.keys.insert("eraser".into(), "Shift+E".into());
        h.s.dialogs.settings.capturing = Some("picker");
        for _ in 0..3 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("settings-shortcuts");
        assert_eq!(h.s.dialogs.settings.capturing, Some("picker"));
    }

    /// Canvas size… draws, and plans what it says.
    #[test]
    fn the_canvas_size_window_plans_the_change() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let win = Rect::new(0.0, 0.0, W, H);
        h.s.dialogs.canvas.show(1920, 1080);
        h.s.dialogs.canvas.width = "2400".into();
        h.s.dialogs.canvas.height = "1200".into();
        h.s.dialogs.canvas.anchor = 0;
        for _ in 0..3 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("canvas-size");
        let p = h.s.dialogs.canvas.plan().unwrap();
        assert_eq!((p.to, p.dx, p.dy, p.scale), ((2400, 1200), 0, 0, false));
        h.s.dialogs.canvas.anchor = 8;
        let p = h.s.dialogs.canvas.plan().unwrap();
        assert_eq!((p.dx, p.dy), (480, 120));
        // in inches: 300 a inch
        h.s.dialogs.canvas.unit = 2;
        h.s.dialogs.canvas.width = "2".into();
        h.s.dialogs.canvas.height = "4".into();
        assert_eq!(h.s.dialogs.canvas.size(), Some((600, 1200)));
    }

    /// Shift & trace's card: a drag on its pad moves the side picked.
    #[test]
    fn the_shift_and_trace_card_moves_the_side_picked() {
        let Some(mut h) = harness(Workspace::Animate) else {
            return;
        };
        let canvas = Rect::new(100.0, 100.0, 900.0, 600.0);
        h.s.onion = true;
        h.s.shift.open = true;
        let pass = |h: &mut Harness| {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::shift_ui::build(f, canvas, s)
            });
        };
        pass(&mut h);
        // (the pad: under Before / After, on the card's left)
        let (px, py) = (
            canvas.x + 16.0 + 14.0 + 60.0,
            canvas.bottom() - 16.0 - 196.0 + 14.0 + 76.0 + 30.0,
        );
        h.ui.pointer_moved(px, py);
        pass(&mut h);
        h.ui.pointer_button(true);
        pass(&mut h);
        h.ui.pointer_moved(px + 10.0, py + 5.0);
        pass(&mut h);
        h.ui.pointer_button(false);
        pass(&mut h);
        h.save("shift-and-trace");
        assert_eq!(h.s.shift.before, [20.0, 10.0, 0.0], "twice the drag");
        assert_eq!(h.s.shift.after, [0.0; 3]);
    }

    /// The colour typed as hex is the colour; a recent colour picks it.
    #[test]
    fn hex_typed_and_recent_colours_set_the_colour() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        h.s.panel_tab[Workspace::Draw.index()] = 1;
        h.s.settings.recent_colours = vec!["#00ff00".into(), "#123456".into()];
        h.pass();
        h.pass();
        assert_eq!(content(&h.s), Content::Colour);
        let key = |h: &mut Harness, name: &str, text: Option<&str>| {
            h.ui.key(krayumi_ui::ui::Key {
                name: name.into(),
                text: text.map(Into::into),
                ctrl: false,
                shift: false,
                alt: false,
            });
        };
        h.click("hex");
        for _ in 0..8 {
            key(&mut h, "BackSpace", None);
        }
        h.pass();
        for c in ["#", "3", "d", "6", "b", "f", "f"] {
            key(&mut h, c, Some(c));
        }
        h.pass();
        assert_eq!(
            h.s.colour,
            [0x3d as f32 / 255.0, 0x6b as f32 / 255.0, 1.0, 1.0]
        );
        key(&mut h, "Return", None);
        h.pass();
        h.pass();
        assert_eq!(h.s.panel.hex, "#3D6BFF", "the colour's own again");
        h.click("recent/1");
        assert_eq!(hex_name(h.s.colour), "#123456");
        h.save("panel-colour-hex");
    }

    /// The layer style window draws.
    #[test]
    fn the_layer_style_window_draws() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let win = Rect::new(0.0, 0.0, W, H);
        h.s.dialogs.style.show(1, "Hero");
        h.s.dialogs.style.style.stroke.on = true;
        for _ in 0..3 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("layer-style");
        assert!(h.s.dialogs.style.open);
    }

    /// The Align and Stroke windows draw; Align's buttons ask for the align actions, and
    /// the layer menu offers Align and distribute.
    #[test]
    fn the_align_and_stroke_windows_draw() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let items = menu_items(&h.s, LAYER_MENU, 0).unwrap().1;
        assert!(items.iter().any(|(n, _)| n == ALIGN_ITEM));
        let win = Rect::new(0.0, 0.0, W, H);
        let pass = |h: &mut Harness| {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        };
        h.s.dialogs.align.show(false);
        pass(&mut h);
        pass(&mut h);
        h.save("align-window");
        assert!(h.s.dialogs.align.open);
        // its Centre button: centred on the canvas (Canvas, with no layers picked)
        let b = h.ui.rect_of("align/line/1").expect("the Centre button");
        h.s.actions.clear();
        h.ui.pointer_moved(b.x + b.w / 2.0, b.y + b.h / 2.0);
        pass(&mut h);
        h.ui.pointer_button(true);
        pass(&mut h);
        h.ui.pointer_button(false);
        pass(&mut h);
        assert!(
            h.s.actions
                .contains(&Action::Other("Align: centre canvas".into())),
            "{:?}",
            h.s.actions
        );
        h.s.dialogs.align = Default::default();
        h.s.dialogs.stroke.show();
        h.s.dialogs.stroke.kind = 1;
        pass(&mut h);
        pass(&mut h);
        h.save("stroke-window");
        assert!(h.s.dialogs.stroke.open);
        assert!(
            h.ui.rect_of("stroke/taper").is_some(),
            "the brush's settings show"
        );
    }

    /// The Gamut mask window draws; clicks on its wheel add a shape's points, Finish shape
    /// closes it, and Save and use puts it on the wheel and in your masks.
    #[test]
    fn the_gamut_mask_window_makes_a_mask() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let win = Rect::new(0.0, 0.0, W, H);
        let pass = |h: &mut Harness| {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        };
        let click = |h: &mut Harness, x: f32, y: f32| {
            h.ui.pointer_moved(x, y);
            pass(h);
            h.ui.pointer_button(true);
            pass(h);
            h.ui.pointer_button(false);
            pass(h);
        };
        assert!(crate::shell::gamut_ui::picked(
            &mut h.s,
            crate::shell::gamut_ui::MAKE
        ));
        pass(&mut h);
        pass(&mut h);
        let wr = h.ui.rect_of("gamut/wheel").expect("its wheel");
        let (cx, cy, rad) = (wr.x + wr.w / 2.0, wr.y + wr.h / 2.0, wr.w.min(wr.h) / 2.0);
        for (dx, dy) in [(0.0, -0.9), (0.6, 0.3), (-0.6, 0.3)] {
            click(&mut h, cx + dx * rad, cy + dy * rad);
        }
        assert_eq!(h.s.dialogs.gamut.points.len(), 3);
        let b = h.ui.rect_of("gamut/finish").expect("Finish shape");
        click(&mut h, b.x + b.w / 2.0, b.y + b.h / 2.0);
        assert_eq!(h.s.dialogs.gamut.shapes.len(), 1);
        h.save("gamut-window");
        let b = h.ui.rect_of("gamut/save").expect("Save and use");
        click(&mut h, b.x + b.w / 2.0, b.y + b.h / 2.0);
        assert!(!h.s.dialogs.gamut.open, "saved and closed");
        assert_eq!(h.s.settings.gamut_masks.len(), 1);
        let m = h.s.gamut.clone().expect("on the wheel");
        assert!(m.contains([0.0, -0.5]) && !m.contains([0.0, 0.8]));
    }

    /// The fill layer window draws, each kind; the layer menu offers it and layer comps.
    #[test]
    fn the_fill_window_and_comps_card_draw() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let items = menu_items(&h.s, LAYER_MENU, 0).unwrap().1;
        assert!(items.iter().any(|(n, _)| n == FILL_NEW));
        assert!(items.iter().any(|(n, _)| n == COMPS_ITEM));
        let win = Rect::new(0.0, 0.0, W, H);
        h.s.dialogs.fill.show(1, "Sky");
        for kind in 0..3 {
            h.s.dialogs.fill.set.kind = kind;
            h.s.dialogs.fill.set.back = Some([1.0; 3]);
            for _ in 0..2 {
                let s = &mut h.s;
                h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
            }
        }
        h.save("fill-layer");
        assert!(h.s.dialogs.fill.open);
        h.s.comps_ui = true;
        h.s.comps.push(crate::shell::engine::comps::Comp {
            name: "Day".into(),
            ..Default::default()
        });
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::comps_ui::build(f, Rect::new(0.0, 0.0, W, H), s)
            });
        }
        h.save("layer-comps");
        assert!(h.s.comps_ui);
        h.s.dialogs.shape.show(1, "Rectangle");
        h.s.dialogs.shape.set.stroke = Some([0.0; 3]);
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("shape-layer");
        assert!(h.s.dialogs.shape.open);
        h.s.dialogs.refine.show();
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("refine-edge");
        assert!(h.s.dialogs.refine.open);
        h.s.artboards_ui = true;
        // empty: the note and its two rows of buttons, nothing overlapping, no gap under
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::artboards_ui::build(f, Rect::new(0.0, 0.0, W, H), s)
            });
        }
        h.save("artboards-empty");
        let add = h.ui.rect_of("artboards/add").expect("New artboard");
        let done = h.ui.rect_of("artboards/close").expect("Done");
        assert!(
            add.bottom() <= done.y,
            "the rows don't overlap: {add:?} {done:?}"
        );
        for (i, n) in ["Front", "Side", "Back"].iter().enumerate() {
            h.s.artboards
                .push(crate::shell::engine::artboards::Artboard {
                    name: (*n).into(),
                    x: i as i32 * 600,
                    y: 0,
                    w: 536,
                    h: 800,
                });
        }
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::artboards_ui::build(f, Rect::new(0.0, 0.0, W, H), s)
            });
        }
        h.save("artboards");
        assert!(h.s.artboards_ui);
        h.s.artboards_ui = false;
        // the 3D view: empty, then a cube with a checked picture on it
        h.s.paint3d.open = true;
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::paint3d_ui::build(f, Rect::new(0.0, 0.0, W, H), s)
            });
        }
        h.save("paint3d-empty");
        use crate::shell::engine::paint3d::{Shown, Source, mesh, raster::Camera};
        let cube = mesh::parse_obj(&cube_obj()).unwrap();
        h.s.paint3d.source = Some(Source::of_mesh("Cube", &cube));
        let mut tex = Vec::new();
        for y in 0..64 {
            for x in 0..64 {
                tex.extend(if (x / 8 + y / 8) % 2 == 0 {
                    [232, 73, 47, 255]
                } else {
                    [255, 216, 77, 255]
                });
            }
        }
        for _ in 0..2 {
            let size = h.s.paint3d.size;
            if size.0 > 8 {
                h.s.paint3d.shown =
                    Some(Shown::drawn(&cube, 64, 64, &tex, &Camera::default(), size));
            }
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| {
                crate::shell::paint3d_ui::build(f, Rect::new(0.0, 0.0, W, H), s)
            });
        }
        h.save("paint3d");
        assert!(h.s.paint3d.area.is_some());
        h.s.paint3d.open = false;
        // Help, on the Brush's card; then searching
        crate::shell::help_ui::open_here(&mut h.s);
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("help");
        assert!(h.s.help.open);
        h.s.help.search = "onion".into();
        h.s.help.entry = Some("anim.onion".into());
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("help-search");
        // a card with its live preview, part way through; then reduce motion: its last
        // picture, still, with ▶
        h.s.help.search.clear();
        h.s.help.entry = Some("tool.fill".into());
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        if let Some(p) = h.s.help.player.0.as_ref() {
            p.borrow_mut().1 -= std::time::Duration::from_millis(1500);
        }
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("help-preview");
        h.s.settings.reduce_motion = true;
        h.s.help.player.restart();
        for _ in 0..2 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("help-preview-still");
        assert!(h.ui.rect_of("help/demo-play").is_some(), "▶ to play it");
        // a card written in full: How it works, How to use it, Good for, Good to know, read
        // down the card
        h.s.help.entry = Some("layers.reference".into());
        for (k, y) in [0.0f32, 700.0, 1400.0].into_iter().enumerate() {
            for _ in 0..2 {
                let s = &mut h.s;
                h.ui.pass(&mut h.r, W, H, |f| {
                    f.set_value("help/card/scroll", y);
                    crate::shell::dialogs::build(f, win, s)
                });
            }
            h.save(&format!("help-detail-{k}"));
        }
        // "where it is" previews, part way through their play
        h.s.settings.reduce_motion = false;
        for id in [
            "file.export",
            "artboards",
            "layers.blend",
            "anim.flip",
            "start.workspaces",
            "settings.shortcuts",
            "file.bug",
        ] {
            h.s.help.entry = Some(id.into());
            h.s.help.way_since = Some((
                id.into(),
                std::time::Instant::now() - std::time::Duration::from_millis(2600),
            ));
            for _ in 0..2 {
                let s = &mut h.s;
                h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
            }
            h.save(&format!("help-way-{id}"));
        }
    }

    /// Every item of the panel's menus (a layer's of each kind, a group's, a colour's, the
    /// palette's, a note's, a stage's) has help (`layer:`, `group:`, `colour:`,
    /// `palette:`, `note:`, `stage:` keys in apps/native/help).
    #[test]
    fn the_panel_menus_have_help() {
        use crate::shell::help::catalogue;
        use crate::state::Group;
        let mut s = State::demo();
        s.groups = vec![Group {
            id: 7,
            name: "G".into(),
            visible: true,
            opacity: 1.0,
        }];
        let mut keys = std::collections::BTreeSet::new();
        let mut take = |s: &State, menu: &str, kind: &str, i: usize| {
            if let Some((_, items)) = menu_items(s, menu, i) {
                let stages: Vec<&str> = crate::shell::engine::frames::STAGE_NAMES
                    .iter()
                    .map(|(_, n)| *n)
                    .collect();
                for (t, _) in items {
                    // (names that vary: a stage's, a pack's palette)
                    let t = if kind == "stage" && stages.contains(&t.as_str()) {
                        "A stage".to_string()
                    } else if t.starts_with("New ") && t.ends_with(" layer from this") {
                        "New next-stage layer from this".to_string()
                    } else if t.starts_with("Add “") {
                        "Add a pack’s palette".to_string()
                    } else {
                        t
                    };
                    if t != "-" {
                        keys.insert(format!("{kind}:{t}"));
                    }
                }
            }
        };
        // a layer of each kind, in a group and not, with a mask and without, top and bottom
        let base = s.layers[0].clone();
        let kinds: [fn(&mut crate::state::Layer); 13] = [
            |_| {},
            |l| l.mask = true,
            |l| l.adjust = true,
            |l| l.styled = true,
            |l| l.text = true,
            |l| l.lines = true,
            |l| l.fill = true,
            |l| l.smart = true,
            |l| l.live_copy = true,
            |l| l.linked = true,
            |l| l.shape = true,
            |l| l.group = 7,
            |l| {
                l.clip = true;
                l.alpha_lock = true;
            },
        ];
        for k in kinds {
            let mut l = base.clone();
            k(&mut l);
            s.layers[0] = l;
            for i in 0..s.layers.len() {
                take(&s, LAYER_MENU, "layer", i);
                take(&s, STAGE_MENU, "stage", i);
            }
        }
        take(&s, GROUP_MENU, "group", 7);
        take(&s, COLOUR_MENU, "colour", 0);
        take(&s, PALETTE_MENU, "palette", 0);
        s.notes.push(crate::state::Note {
            author: "A".into(),
            text: "t".into(),
            frame: 0,
            colour: [0.0; 4],
            resolved: false,
            at: None,
            ..Default::default()
        });
        take(&s, NOTE_MENU, "note", 0);
        let c = catalogue();
        let missing: Vec<&String> = keys.iter().filter(|k| !c.covers(k)).collect();
        assert!(
            missing.is_empty(),
            "no help for the panel's menu items:\n{}",
            missing
                .iter()
                .map(|k| crate::shell::help::normalise(k))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    /// A cube, each face the whole picture.
    fn cube_obj() -> String {
        let mut o = String::from("vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n");
        for z in [-1, 1] {
            for y in [-1, 1] {
                for x in [-1, 1] {
                    o.push_str(&format!("v {x} {y} {z}\n"));
                }
            }
        }
        // (corners: 1 + x + 2y + 4z, from -1 → 0)
        for f in [
            [1, 2, 4, 3],
            [5, 7, 8, 6],
            [1, 5, 6, 2],
            [3, 4, 8, 7],
            [1, 3, 7, 5],
            [2, 6, 8, 4],
        ] {
            o.push_str(&format!("f {}/1 {}/2 {}/3 {}/4\n", f[0], f[1], f[2], f[3]));
        }
        o
    }

    /// Settings › Pen and canvas draws (with the touch screen's settings).
    #[test]
    fn the_pen_settings_draw() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let win = Rect::new(0.0, 0.0, W, H);
        h.s.dialogs.settings.open = true;
        h.s.dialogs.settings.section = 1;
        for _ in 0..3 {
            let s = &mut h.s;
            h.ui.pass(&mut h.r, W, H, |f| crate::shell::dialogs::build(f, win, s));
        }
        h.save("settings-pen");
    }

    #[test]
    fn tabs_follow_the_workspace() {
        let names = |w| tabs_for(w).iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(
            names(Workspace::Draw),
            ["Brushes", "Colour", "Layer", "History"]
        );
        assert_eq!(
            names(Workspace::Animate),
            ["Colour", "Brushes", "Layer", "Sheet", "History"]
        );
        assert_eq!(
            names(Workspace::Colour),
            ["Colour", "Brushes", "Layer", "History"]
        );
        assert!(names(Workspace::Review).is_empty());
        let mut s = State::demo();
        s.workspace = Workspace::Review;
        assert_eq!(content(&s), Content::Notes);
        s.workspace = Workspace::Draw;
        s.panel_tab[Workspace::Draw.index()] = 9; // out of range: the last tab
        assert_eq!(content(&s), Content::History);
    }

    #[test]
    fn a_tab_dragged_along_the_bar_stays_where_it_is_let_go() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        let names = |h: &Harness| {
            tab_order(&h.s)
                .into_iter()
                .map(|i| tabs_for(Workspace::Draw)[i].0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&h), ["Brushes", "Colour", "Layer", "History"]);
        // Layer dragged to the front
        let layer = h.at("tab/2");
        let first = h.at("tab/0");
        let (y, from) = (layer.y + layer.h / 2.0, layer.x + layer.w / 2.0);
        h.ui.pointer_moved(from, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        for k in 1..=6 {
            let x = from + (first.x + 4.0 - from) * k as f32 / 6.0;
            h.ui.pointer_moved(x, y);
            h.pass();
        }
        h.ui.pointer_button(false);
        h.pass();
        h.pass();
        assert_eq!(names(&h), ["Layer", "Brushes", "Colour", "History"]);
        assert_eq!(
            content(&h.s),
            Content::Layers,
            "the dragged tab is the one shown"
        );
        assert!(h.at("tab/2").x < h.at("tab/0").x, "drawn first");
        // kept in Settings, by name; other workspaces keep their own order
        assert_eq!(
            h.s.settings.panel_tabs.get("Draw").unwrap(),
            &["Layer", "Brushes", "Colour", "History"]
        );
        h.s.workspace = Workspace::Animate;
        assert_eq!(tab_order(&h.s), [0, 1, 2, 3, 4]);
        // a plain click still just picks
        h.s.workspace = Workspace::Draw;
        h.pass();
        h.click("tab/3");
        assert_eq!(content(&h.s), Content::History);
        assert_eq!(names(&h), ["Layer", "Brushes", "Colour", "History"]);
    }

    #[test]
    fn colours_convert_both_ways() {
        for c in [hex(0xE8492F), hex(0x5FD08A), hex(0x3D6BFF), hex(0x16161A)] {
            let [h, s, v] = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            for k in 0..3 {
                assert!((back[k] - c[k]).abs() < 1e-4, "{c:?} → {back:?}");
            }
        }
        assert_eq!(hex_name(hex(0xF2C3A0)), "#F2C3A0");
    }

    #[test]
    fn the_tabs_switch_and_idle_draws_nothing() {
        let Some(mut h) = harness(Workspace::Animate) else {
            return;
        };
        assert!(!h.pass(), "nothing changed: nothing drawn");
        h.save("panel-animate");
        // the pointer over the card where nothing reacts
        let card = layout::regions(W, H, Workspace::Animate).panel;
        h.ui.pointer_moved(card.x + 8.0, card.bottom() - 8.0);
        assert!(
            !h.pass(),
            "the pointer over nothing that reacts: nothing drawn"
        );
        assert!(h.shown("field") && !h.shown("brush/deevad-2b-pencil"));
        h.click("tab/1");
        assert_eq!(h.s.panel_tab[Workspace::Animate.index()], 1);
        assert!(
            h.shown("brush/deevad-2b-pencil"),
            "Brushes shows its brushes"
        );
        assert!(!h.shown("field"));
        h.click("tab/2");
        assert!(h.shown("layer/0"), "Layer shows the layers");
        h.click("layer/2");
        assert_eq!(h.s.active_layer, 2);
        h.click("new-layer");
        assert_eq!(h.s.actions, [Action::NewLayer]);
        // the other workspaces keep their own tab
        assert_eq!(h.s.panel_tab[Workspace::Draw.index()], 0);
        h.ui.pointer_moved(card.x + 8.0, card.bottom() - 8.0);
        h.pass();
        assert!(!h.pass(), "idle again: nothing drawn");
    }

    #[test]
    fn a_brush_picks_and_the_size_follows() {
        use crate::shell::engine::brushes as br;
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        assert_eq!(h.s.brush_id, br::DEFAULT_BRUSH);
        // the picked brush's category shows: every pencil in it
        assert_eq!(h.s.panel.picker.category, "pencils");
        let pencils = br::in_category("pencils").count();
        assert!(
            h.s.panel.picker.hits.len() >= 8.min(pencils),
            "the grid shows pencils"
        );
        h.save("panel-brushes");
        // a search finds brushes in every category
        h.s.panel.picker.query = "quick marker".into();
        h.pass();
        h.pass();
        assert!(
            h.shown("brush/aotz-040-marker"),
            "the search found the Quick marker"
        );
        h.click("brush/aotz-040-marker");
        assert_eq!(h.s.brush_id, "aotz-040-marker", "Quick marker picked");
        assert_eq!(h.s.settings.recent_brushes[0], "aotz-040-marker");
        assert_eq!(h.s.brush_scale, 1.0, "one size for every brush");
        // drag the size slider to its end: the largest size
        let r = h.at("size");
        let y = r.bottom() - 10.0;
        h.ui.pointer_moved(r.x + 20.0, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.ui.pointer_moved(r.right() + 40.0, y);
        h.pass();
        h.ui.pointer_button(false);
        h.pass();
        assert_eq!(h.s.brush_scale, br::SIZE_TOP);
        // with each brush remembering its own size, the pencil comes back at its own
        h.s.settings.per_brush_size = true;
        h.s.panel.picker.query = "2B".into();
        h.pass();
        h.pass();
        h.click("brush/deevad-2b-pencil");
        assert_eq!(h.s.brush_scale, br::SIZE_TOP, "nothing kept for it yet");
        h.s.brush_scale = 2.0;
        h.s.panel.picker.query = "quick marker".into();
        h.pass();
        h.pass();
        h.click("brush/aotz-040-marker");
        assert_eq!(h.s.brush_scale, br::SIZE_TOP, "the marker's own");
        h.s.panel.picker.query = "2B".into();
        h.pass();
        h.pass();
        h.click("brush/deevad-2b-pencil");
        assert_eq!(h.s.brush_scale, 2.0, "the pencil's own");
        // the Eraser picks its own brush
        h.s.tool = crate::state::Tool::Eraser;
        h.s.panel.picker.query = "thin hard".into();
        h.pass();
        h.pass();
        h.click("brush/deevad-thin-hard-eraser");
        assert_eq!(h.s.eraser_id, "deevad-thin-hard-eraser");
        assert_eq!(h.s.brush_id, "deevad-2b-pencil");
    }

    #[test]
    fn categories_favourites_and_recent() {
        use crate::shell::engine::brushes as br;
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        // the category menu
        let b = h.ui.overlay_open();
        assert!(!b);
        h.s.panel.picker.category = "inks".into();
        h.pass();
        h.pass();
        let inks: Vec<_> = br::in_category("inks").take(3).map(|b| b.id).collect();
        assert!(h.shown(&format!("brush/{}", inks[0])));
        assert!(!h.shown("brush/deevad-2b-pencil"));
        // the star keeps one in Favourites
        let r = h.at(&format!("brush/{}", inks[1]));
        h.click_at(r.x + 54.0, r.y + 10.0);
        assert!(br::is_favourite(&h.s, inks[1]), "starred");
        assert_eq!(h.s.brush_id, br::DEFAULT_BRUSH, "the star doesn't pick it");
        h.s.panel.picker.category = "favourites".into();
        h.pass();
        h.pass();
        assert_eq!(h.s.panel.picker.hits.len(), 1, "only the favourite shows");
        h.click(&format!("brush/{}", inks[1]));
        h.s.panel.picker.category = "recent".into();
        h.pass();
        h.pass();
        assert!(h.shown(&format!("brush/{}", inks[1])), "and in Recent");
    }

    #[test]
    fn a_swatch_sets_the_colour() {
        let Some(mut h) = harness(Workspace::Animate) else {
            return;
        };
        h.click("swatch/4");
        assert_eq!(h.s.colour, hex(0x3D6BFF));
        assert_eq!(h.s.colour_name, "Sky");
        // the field: its top-right is the hue at full saturation and value
        let r = h.at("field");
        h.click_at(r.right() - 1.0, r.y + 1.0);
        let [hue, sat, val] = rgb_to_hsv(h.s.colour);
        let sky = rgb_to_hsv(hex(0x3D6BFF))[0];
        assert!((hue - sky).abs() < 1.0 && sat > 0.98 && val > 0.98);
        assert!(h.s.colour_name.starts_with('#'));

        // the Colour workspace's named swatches
        h.s.workspace = Workspace::Colour;
        h.pass();
        h.click("named/6");
        assert_eq!(h.s.colour_name, "Skin");
        assert_eq!(h.s.colour, hex(0xF2C3A0));
        assert!(h.s.panel.close_gaps);
        h.click("close-gaps");
        assert!(!h.s.panel.close_gaps, "the option flipped");
    }

    /// The wheel (S14-T06): a click picks by hue round it and saturation out; with the
    /// Triad mask, a click outside lands on the nearest colour inside; turning the mask
    /// moves which hues are let through.
    #[test]
    fn the_wheel_picks_and_a_gamut_mask_keeps_picks_inside() {
        use crate::shell::gamut::{hue_sat, polar};
        let Some(mut h) = harness(Workspace::Animate) else {
            return;
        };
        h.s.settings.colour_wheel = true;
        h.pass();
        assert!(h.shown("wheel") && !h.shown("field"));
        let r = h.at("wheel");
        let at = |r: Rect, hue: f32, sat: f32| {
            let p = polar(hue, sat);
            let rad = r.w.min(r.h) / 2.0;
            (r.x + r.w / 2.0 + p[0] * rad, r.y + r.h / 2.0 + p[1] * rad)
        };
        // no mask: a click 120° round, 70% out, is that colour
        let (x, y) = at(r, 120.0, 0.7);
        h.click_at(x, y);
        let [hue, sat, _] = rgb_to_hsv(h.s.colour);
        assert!(
            (hue - 120.0).abs() < 3.0 && (sat - 0.7).abs() < 0.03,
            "{hue} {sat}"
        );
        // the Triad mask: 60° round (between two corners) at the rim lands inside
        assert!(crate::shell::gamut_ui::picked(&mut h.s, "Triad"));
        h.pass();
        h.save("panel-wheel-triad");
        // (the Turn slider shows: the wheel may be smaller now)
        let r = h.at("wheel");
        let (x, y) = at(r, 60.0, 0.98);
        h.click_at(x, y);
        let [hue, sat, _] = rgb_to_hsv(h.s.colour);
        let m = h.s.gamut.clone().unwrap();
        assert!(
            m.contains(polar(hue, sat * 0.99)),
            "{hue} {sat}: inside the mask"
        );
        assert!(sat < 0.6, "pulled in: {sat}");
        assert_eq!(h.s.gamut_picks, 1, "a pick through the mask counted");
        // turned 60°: that hue at the rim is now let through as clicked
        crate::shell::gamut_ui::turn(&mut h.s, 60.0);
        h.pass();
        h.click_at(x, y);
        let [hue, sat, _] = rgb_to_hsv(h.s.colour);
        assert!((hue - 60.0).abs() < 4.0 && sat > 0.9, "{hue} {sat}");
        let _ = hue_sat;
        h.save("panel-wheel-triad-turned");
    }

    #[test]
    fn a_note_goes_to_its_frame_and_a_new_one_posts() {
        let Some(mut h) = harness(Workspace::Review) else {
            return;
        };
        assert!(!h.shown("tab/0"), "Review has no tabs");
        assert_eq!(picked_note(&h.s), Some(0), "the note on this frame");
        h.click("note/1");
        assert_eq!(h.s.actions, [Action::GoToFrame(22)]);
        assert_eq!(picked_note(&h.s), Some(1));
        h.s.actions.clear();
        // type a note and post it
        let post = h.at("post");
        h.click_at(post.x - 60.0, post.y + post.h / 2.0);
        for c in ["O", "k"] {
            h.ui.key(krayumi_ui::ui::Key {
                name: c.into(),
                text: Some(c.into()),
                ctrl: false,
                shift: false,
                alt: false,
            });
        }
        h.pass();
        h.click("post");
        assert_eq!(h.s.notes.len(), 3);
        assert_eq!(h.s.notes[2].text, "Ok");
        assert_eq!(h.s.notes[2].frame, h.s.frame);
        assert!(h.s.panel.draft.is_empty());
    }

    #[test]
    fn right_click_menus_open_and_pick() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        // a brush: Add to favourites
        h.right_click("brush/deevad-4h-pencil");
        assert!(h.ui.overlay_open(), "the brush's menu opened");
        h.save("panel-brush-menu");
        let (mx, my) = h.s.panel.picker.menu_at;
        assert!(mx + 160.0 <= W, "the menu stays in the window: {mx}");
        let items = crate::shell::brushes_ui::menu_items(&h.s, "deevad-4h-pencil");
        assert_eq!(
            items,
            ["Add to favourites", "Adjust and save as mine…", "Duplicate"]
        );
        h.click_at(mx + 30.0, entry_y(my, &items, "Add to favourites"));
        assert!(!h.ui.overlay_open(), "picking closed it");
        assert_eq!(h.s.settings.favourite_brushes, ["deevad-4h-pencil"]);
        assert_eq!(
            h.s.brush_id, "deevad-2b-pencil",
            "nothing under the menu was picked"
        );

        // a palette colour: made the colour painted with
        h.click("tab/1");
        h.right_click("swatch/6");
        assert!(h.ui.overlay_open(), "the colour's menu opened");
        h.save("panel-colour-menu");
        let m = h.s.panel.menu_at;
        assert!(m.right() <= W, "the menu stays in the window: {m:?}");
        let items = [
            "Make it the colour you’re painting with",
            "Rename…",
            "-",
            "Copy hex code",
            "-",
            "Delete",
        ];
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Delete"));
        assert_eq!(h.s.actions, [Action::Other("Palette: remove 6".into())]);
        h.s.actions.clear();
        // Copy hex code: the colour's #RRGGBB for the clipboard, nothing else done
        h.right_click("swatch/6");
        assert!(h.ui.overlay_open(), "the colour's menu opened again");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Copy hex code"));
        let hx = h.s.palette.get(6).map(|(_, c)| hex_name(*c));
        assert!(
            hx.as_ref()
                .is_some_and(|x| x.len() == 7 && x.starts_with('#'))
        );
        assert_eq!(h.s.copy_text, hx);
        assert!(h.s.actions.is_empty(), "{:?}", h.s.actions);

        // a note: Jump to frame 23
        h.s.workspace = Workspace::Review;
        h.pass();
        h.right_click("note/1");
        assert!(h.ui.overlay_open(), "the note's menu opened");
        h.save("panel-note-menu");
        let m = h.s.panel.menu_at;
        let items = ["Reply", "Resolve", "Jump to frame 23"];
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Jump to frame 23"));
        assert_eq!(h.s.actions, [Action::GoToFrame(22)]);
        assert_eq!(picked_note(&h.s), Some(1));
    }

    #[test]
    fn ctrl_click_picks_layers_to_hide_lock_or_delete_together() {
        use krayumi_ui::ui::Held;
        let Some(mut h) = layers_harness() else {
            return;
        };
        let pick = |h: &mut Harness, i: usize| {
            let r = h.at(&format!("layer/{i}"));
            // (on its name, not its picture: the picture selects what's on it)
            h.ui.set_mods(Held {
                ctrl: true,
                ..Held::default()
            });
            h.click_at(r.x + 120.0, r.y + r.h / 2.0);
            h.ui.set_mods(Held::default());
        };
        h.s.active_layer = 0;
        h.pass();
        pick(&mut h, 2);
        let ids = |h: &Harness, i: usize| h.s.sheet.tracks[i].layer;
        assert_eq!(picked_layers(&h.s), vec![ids(&h, 0), ids(&h, 2)]);
        assert_eq!(h.s.active_layer, 2);
        h.pass();
        assert!(h.shown("picked/0"), "the bar for the picked layers");
        h.save("panel-layers-picked");
        assert!(!h.shown("new-layer"));
        // Hide all: both hidden, the one between not
        h.click("picked/0");
        assert!(!h.s.layers[0].visible && !h.s.layers[2].visible);
        assert!(h.s.layers[1].visible);
        // Ctrl+click again takes one out: one left is no picking
        pick(&mut h, 2);
        assert!(picked_layers(&h.s).is_empty());
        h.pass();
        assert!(h.shown("new-layer"));
        // picked again, Delete: one step for both
        pick(&mut h, 1);
        h.s.actions.clear();
        h.pass();
        // Align opens its window, against each other
        h.click("picked/2");
        assert!(h.s.dialogs.align.open);
        assert_eq!(h.s.dialogs.align.against, 0);
        h.s.dialogs.align = Default::default();
        h.pass();
        h.click("picked/3");
        assert_eq!(
            h.s.actions,
            vec![Action::Other(format!(
                "{}{} {}",
                crate::shell::engine::frames::ops::DELETE_LAYERS,
                ids(&h, 0),
                ids(&h, 1)
            ))]
        );
    }

    #[test]
    fn a_long_list_scrolls() {
        let Some(mut h) = harness(Workspace::Review) else {
            return;
        };
        h.s.notes = (0..20)
            .map(|i| Note {
                author: "Sam".into(),
                text: format!("Note number {i}"),
                frame: i,
                colour: hex(0xE8492F),
                resolved: false,
                at: None,
                ..Default::default()
            })
            .collect();
        h.pass();
        let first = h.at("note/0");
        let fifth = h.at("note/5");
        h.ui.pointer_moved(first.x + 40.0, first.y + 10.0);
        h.pass();
        h.ui.scrolled(fifth.y - first.y);
        h.pass();
        // it glides there: part way at first, then all the way
        let part = h.at("note/0");
        assert!(
            part.y < first.y && part.y > first.y - (fifth.y - first.y) + 0.5,
            "gliding"
        );
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(8));
            h.pass();
        }
        let moved = h.at("note/0");
        assert!(
            (moved.y - (first.y - (fifth.y - first.y))).abs() < 0.5,
            "the list moved up by the scroll"
        );
        h.save("panel-notes-scrolled");
        // what's under the pointer now is the sixth note
        h.click_at(first.x + 40.0, first.y + 10.0);
        assert_eq!(h.s.actions, [Action::GoToFrame(5)]);
        // and it can't scroll past its end
        h.ui.scrolled(1e5);
        h.pass();
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(8));
            h.pass();
        }
        let last = h.at("note/19");
        let area_bottom = h.at("post").y;
        assert!(
            last.bottom() < area_bottom,
            "the last note shows at the end"
        );
    }

    /// The Layer tab in Draw (the demo's four layers, Clean active).
    fn layers_harness() -> Option<Harness> {
        let mut h = harness(Workspace::Draw)?;
        // (the demo's tracks have no painter ids: some, as the engine gives them)
        for (i, t) in h.s.sheet.tracks.iter_mut().enumerate() {
            t.layer = 10 + i as u32;
        }
        h.click("tab/2");
        Some(h)
    }

    #[test]
    fn the_sheet_tab_writes_numbers_and_notes() {
        use crate::shell::engine::frames::ops;
        let Some(mut h) = harness(Workspace::Animate) else {
            return;
        };
        h.s.panel_tab[Workspace::Animate.index()] = 3;
        h.pass();
        assert_eq!(content(&h.s), Content::Sheet);
        h.save("sheet");
        // a layer's cell on frame 5: that frame, that layer
        h.click("sheet 4 layer1");
        assert_eq!(h.s.frame, 4);
        assert_eq!(h.s.active_layer, 1);
        assert_eq!(h.s.panel.sheet.col, Some(SheetCol::Layer(1)));
        h.s.actions.clear();
        // 2, Enter: drawing 2 written there, on to the next frame
        key(&mut h, "2", Some("2"));
        key(&mut h, "Return", None);
        assert_eq!(
            h.s.actions,
            vec![other(&format!("{}4 2", ops::SET_KEY)), Action::GoToFrame(5)]
        );
        h.s.actions.clear();
        // a number it doesn't have (nor the next one): said, nothing written
        key(&mut h, "9", Some("9"));
        key(&mut h, "9", Some("9"));
        key(&mut h, "Return", None);
        assert!(
            h.s.panel.sheet.message.contains("Type"),
            "{}",
            h.s.panel.sheet.message
        );
        assert!(
            !h.s.actions
                .iter()
                .any(|a| matches!(a, Action::Other(n) if n.starts_with(ops::SET_KEY)))
        );
        // X: an empty cel
        h.s.actions.clear();
        key(&mut h, "x", Some("x"));
        assert!(
            h.s.actions
                .contains(&other(&format!("{}5 x", ops::SET_KEY)))
        );
        // the action column: its text at the foot, Write
        h.click("sheet 2 action");
        assert_eq!(h.s.panel.sheet.col, Some(SheetCol::Action));
        h.s.panel.sheet.note = "She jumps".into();
        h.pass();
        h.s.actions.clear();
        h.click("sheet write");
        assert!(
            h.s.actions
                .contains(&other(&format!("{}action 2 She jumps", ops::SET_NOTE)))
        );
    }

    fn key(h: &mut Harness, name: &str, text: Option<&str>) {
        h.ui.key(krayumi_ui::ui::Key {
            name: name.into(),
            text: text.map(str::to_string),
            ctrl: false,
            shift: false,
            alt: false,
        });
        h.pass();
    }

    fn other(name: &str) -> Action {
        Action::Other(name.into())
    }

    /// The Brushes panel's Mode: its menu lists the blend modes as the layers' does, and
    /// picks what the brush paints in; the eraser has none.
    #[test]
    fn the_brush_mode_picks_what_the_brush_paints_in() {
        let Some(mut h) = harness(Workspace::Draw) else {
            return;
        };
        assert_eq!(h.s.panel.paint_blend, brush::Blend::Normal);
        h.click("paint-blend");
        assert!(h.ui.overlay_open(), "the modes opened");
        h.save("panel-paint-blend-menu");
        let m = h.s.panel.menu_at;
        let modes = ["Normal", "-", "Darken", "Multiply"];
        h.click_at(m.x + 30.0, entry_y(m.y, &modes, "Multiply"));
        assert!(!h.ui.overlay_open());
        assert_eq!(h.s.panel.paint_blend, brush::Blend::Multiply);
        // the colour group, at the end
        h.click("paint-blend");
        let m = h.s.panel.menu_at;
        let all: Vec<String> = brush::Blend::GROUPS
            .iter()
            .enumerate()
            .flat_map(|(i, g)| {
                let sep = (i > 0).then(|| "-".to_string());
                sep.into_iter()
                    .chain(g.iter().map(|b| b.label().to_string()))
            })
            .collect();
        let all: Vec<&str> = all.iter().map(|x| x.as_str()).collect();
        // (a short list: scrolled to its end with the wheel, the last group shows)
        // (300 tall, kept inside the window: moved up from where it opened)
        let top = m.y.clamp(8.0, H - 300.0 - 8.0);
        h.ui.smooth_scroll = false;
        h.ui.pointer_moved(m.x + 30.0, top + 60.0);
        h.pass();
        h.ui.scrolled(1e5);
        h.pass();
        let (color, last) = (
            entry_y(top, &all, "Color"),
            entry_y(top, &all, "Luminosity"),
        );
        let off = (last + 16.0 + 6.0) - (top + 300.0);
        h.click_at(m.x + 30.0, color - off.max(0.0));
        assert_eq!(h.s.panel.paint_blend, brush::Blend::Color);
        // the eraser: no mode to pick
        h.s.tool = crate::state::Tool::Eraser;
        h.pass();
        h.click("paint-blend");
        assert!(!h.ui.overlay_open(), "nothing for the eraser");
    }

    #[test]
    fn a_layers_menu_merges_blends_clips_and_locks_alpha() {
        use crate::shell::engine::frames::ops;
        let Some(mut h) = layers_harness() else {
            return;
        };
        h.save("panel-layers");
        // Tie-down's menu: Merge down (it becomes the active layer first)
        h.right_click("layer/1");
        assert!(h.ui.overlay_open());
        h.save("panel-layer-menu");
        let m = h.s.panel.menu_at;
        let items = [
            "Rename…",
            "Duplicate",
            "Merge down",
            "-",
            "Blend mode: Normal…",
        ];
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Merge down"));
        assert_eq!(h.s.actions, [other(ops::MERGE_DOWN)]);
        assert_eq!(h.s.active_layer, 1);
        h.s.actions.clear();
        // its blend mode, from the menu's own list
        h.right_click("layer/1");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Blend mode: Normal…"));
        assert!(h.ui.overlay_open(), "the blend modes opened");
        h.save("panel-blend-menu");
        let m = h.s.panel.menu_at;
        let modes = ["Normal", "-", "Darken", "Multiply"];
        h.click_at(m.x + 30.0, entry_y(m.y, &modes, "Multiply"));
        assert!(!h.ui.overlay_open());
        assert_eq!(h.s.layers[1].blend, brush::Blend::Multiply);
        // clip to below and alpha lock flip
        let items = [
            "Rename…",
            "Duplicate",
            "Merge down",
            "-",
            "Blend mode: Multiply…",
            "Stage: none…",
            "New layer from this",
            "Clip to below",
            REFERENCE_ITEM,
            "Alpha lock",
        ];
        h.right_click("layer/1");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Clip to below"));
        assert!(h.s.layers[1].clip);
        h.right_click("layer/1");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Alpha lock"));
        assert!(h.s.layers[1].alpha_lock);
        // the reference: colouring stays inside its lines, and the fill takes them
        h.right_click("layer/1");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, REFERENCE_ITEM));
        let lid = h.s.sheet.tracks[1].layer;
        assert_eq!((h.s.tooling.paint_inside, h.s.tooling.fill_ref), (lid, lid));
        assert!(layer_note(&h.s, 1).contains("Reference"));
        h.right_click("layer/1");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &items, REFERENCE_ITEM));
        assert_eq!(
            (h.s.tooling.paint_inside, h.s.tooling.fill_ref),
            (0, 0),
            "off again"
        );
        h.pass();
        h.save("panel-layer-flags");
        // the bottom layer has no Merge down nor Clip to below
        let (_, bottom) = menu_items(&h.s, LAYER_MENU, 3).unwrap();
        assert!(
            !bottom
                .iter()
                .any(|(t, _)| t == "Merge down" || t == "Clip to below")
        );
    }

    #[test]
    fn a_layer_is_renamed_by_double_click_f2_or_its_menu() {
        let Some(mut h) = layers_harness() else {
            return;
        };
        // double-click Rough: a field with its name; typing and Return keep it
        h.click("layer/2");
        h.click("layer/2");
        assert!(h.s.panel.renaming.is_some(), "renaming");
        assert!(h.ui.typing(), "the field has the keyboard");
        h.save("panel-layer-rename");
        key(&mut h, "BackSpace", None);
        key(&mut h, "e", Some("e"));
        key(&mut h, "Return", None);
        assert!(h.s.panel.renaming.is_none());
        assert_eq!(h.s.layers[2].name, "Rouge");
        // F2 on the active layer, Escape lets the change go
        h.s.active_layer = 0;
        key(&mut h, "F2", None);
        assert!(h.s.panel.renaming.is_some());
        key(&mut h, "x", Some("x"));
        key(&mut h, "Escape", None);
        assert!(h.s.panel.renaming.is_none());
        assert_eq!(h.s.layers[0].name, "Clean");
        // the menu's Rename…; a click elsewhere keeps it
        h.right_click("layer/3");
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &["Rename…"], "Rename…"));
        key(&mut h, "2", Some("2"));
        h.click("layer/0");
        assert_eq!(h.s.layers[3].name, "Background2");
    }

    #[test]
    fn masks_show_and_their_buttons_ask_for_the_edits() {
        use crate::shell::engine::frames::ops;
        let Some(mut h) = layers_harness() else {
            return;
        };
        // no mask: the mask button adds one
        h.click("mask");
        assert_eq!(h.s.actions, [other(ops::ADD_MASK)]);
        h.s.actions.clear();
        assert!(!h.shown("mask/0"));
        // with one: its picture in the row; a click on it paints on it
        h.s.layers[0].mask = true;
        h.s.layers[0].editing_mask = true;
        h.pass();
        assert!(h.shown("mask/0"));
        h.save("panel-layer-mask");
        h.s.layers[0].editing_mask = false;
        h.click("mask/0");
        assert_eq!(h.s.actions, [other(ops::EDIT_MASK)]);
        h.s.actions.clear();
        // its menu: apply, delete
        h.right_click("layer/0");
        let (_, items) = menu_items(&h.s, LAYER_MENU, 0).unwrap();
        let names: Vec<&str> = items.iter().map(|(t, _)| t.as_str()).collect();
        let m = h.s.panel.menu_at;
        h.click_at(m.x + 30.0, entry_y(m.y, &names, "Apply mask"));
        assert_eq!(h.s.actions, [other(ops::APPLY_MASK)]);
    }

    #[test]
    fn groups_show_fold_and_have_a_menu() {
        use crate::shell::engine::frames::ops;
        use crate::state::Group;
        let Some(mut h) = layers_harness() else {
            return;
        };
        h.s.groups = vec![Group {
            id: 7,
            name: "Character".into(),
            visible: true,
            opacity: 0.5,
        }];
        h.s.layers[0].group = 7;
        h.s.layers[1].group = 7;
        h.pass();
        assert!(h.shown("group/7"));
        assert!(h.at("group/7").y < h.at("layer/0").y, "the header is above");
        assert!(h.at("layer/0").x > h.at("layer/2").x, "its layers sit in");
        h.save("panel-layer-group");
        // picked: the slider is the group's opacity
        h.click("group/7");
        assert_eq!(h.s.panel.group, Some(7));
        assert!(h.shown("group-opacity"));
        // its eye
        h.click("group-eye/7");
        assert!(!h.s.groups[0].visible);
        // folded: its layers aren't listed
        h.click("fold/7");
        assert!(!h.shown("layer/0") && !h.shown("layer/1") && h.shown("layer/2"));
        h.save("panel-layer-group-folded");
        h.click("fold/7");
        assert!(h.shown("layer/0"));
        // its menu: Ungroup
        h.right_click("group/7");
        let m = h.s.panel.menu_at;
        let items = [
            "Rename…",
            "Move group up",
            "Move group down",
            "-",
            "Ungroup",
        ];
        h.click_at(m.x + 30.0, entry_y(m.y, &items, "Ungroup"));
        assert_eq!(h.s.actions, [other(&ops::group_op(ops::UNGROUP, 7))]);
        h.s.actions.clear();
        // a picked layer's menu: Leave group
        let (_, items) = menu_items(&h.s, LAYER_MENU, 1).unwrap();
        assert!(items.iter().any(|(t, _)| t == "Leave group"));
        let (_, items) = menu_items(&h.s, LAYER_MENU, 2).unwrap();
        assert!(items.iter().any(|(t, _)| t == "New group"));
    }

    #[test]
    fn a_layer_is_dragged_to_another_place() {
        use crate::shell::engine::frames::ops;
        let Some(mut h) = layers_harness() else {
            return;
        };
        let a = h.at("layer/0");
        let c = h.at("layer/2");
        h.ui.pointer_moved(a.x + 60.0, a.y + a.h / 2.0);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        // down below Rough's middle
        for k in 1..=10 {
            let y = a.y + a.h / 2.0 + (c.y + c.h * 0.75 - a.y - a.h / 2.0) * k as f32 / 10.0;
            h.ui.pointer_moved(a.x + 60.0, y);
            h.pass();
        }
        h.save("panel-layer-drag");
        h.ui.pointer_button(false);
        h.pass();
        // Clean goes below Rough: index 1 from the bottom, no group
        assert_eq!(
            h.s.actions,
            [other(&format!("{}10 1 0", ops::MOVE_LAYER_TO))]
        );
        assert_eq!(h.s.active_layer, 0, "the drag's click picked nothing");
    }
}
