//! The bottom strip, one per workspace, all dark with 22 px corners:
//! - Animate: the timeline (the design's Option 2): the "where you are and drawing" row of
//!   icon trays, the grid (layers, cels sized by their hold, the sound row, the playhead)
//!   and the "playback and view" bar.
//! - Draw: the frame strip (layer, onion skin, the drawings in this cut, New).
//! - Colour: the drawings to colour, with their progress.
//! - Review: the review player (the scrub track with the notes, previous note, Play, next).
//!
//! The grid is read-only here; editing it is the timeline's next step. Nothing animates:
//! trays open and fold back at once, so an idle strip draws nothing.

use krayumi_gpu::Quad;
use krayumi_ui::text::{Laid, Style};
use krayumi_ui::theme::{alpha, hex};
use krayumi_ui::ui::{Frame, Rect, Response, id};

use crate::shell::engine::frames::{self, Mark, Thumb, ops};
use crate::state::{Action, ColourStatus, State, Workspace};

// ---- the design's colours ----

const ON_DARK: [f32; 4] = hex(0xF6F4EF);
const MUTED: [f32; 4] = hex(0xA9A8AE);
const INK: [f32; 4] = hex(0x16161A);
const RAISED: [f32; 4] = hex(0x2A2A30);
const RAISED_OPEN: [f32; 4] = hex(0x3A3A42);
const TRAY_OPEN: [f32; 4] = hex(0x24242A);
const GRID: [f32; 4] = hex(0x1E1E24);
const GRID_LINE: [f32; 4] = hex(0x2B2B32);
const CEL: [f32; 4] = hex(0x34343C);
const CEL_PICKED: [f32; 4] = hex(0x4A4A55);
const CEL_LINE: [f32; 4] = hex(0x45454E);
const TRACK: [f32; 4] = hex(0x34343C);
const RULER: [f32; 4] = hex(0x8C8B92);
const CORAL: [f32; 4] = hex(0xE8492F);
const SUN: [f32; 4] = hex(0xFFD84D);
const LEAF: [f32; 4] = hex(0x5FD08A);
const SOUND: [f32; 4] = hex(0x4A3F7A);
const ACTIVE_ROW: [f32; 4] = hex(0x2E2A26);
const WHITE: [f32; 4] = hex(0xFFFFFF);
/// cels picked together (Ctrl+click)
const PICK: [f32; 4] = hex(0x8FB4FF);

// ---- icons (24 × 24 paths, drawn as 2 px lines) ----

const CLAP: &str = "M4 10h16v10H4Z M4 10 5.5 5l14-1 0.5 4 M9 4.6 8 9.5 M14 4.2 13 9.5";
const FILM: &str = "M4 5h16v14H4Z M8 5v14 M16 5v14 M4 9h4 M4 15h4 M16 9h4 M16 15h4";
const PENCIL_PLUS: &str = "M4 20l1-4L15 6l3 3L8 19Z M13 8l3 3 M19 14v6 M16 17h6";
const DUP: &str = "M9 9h11v11H9Z M5 15V4h11";
const BLANK: &str = "M6 4h12v16H6Z";
const CLOCK: &str = "M12 3a9 9 0 1 0 0.01 0Z M12 7v5l3 2";
const KEY: &str = "M14.5 4a5 5 0 1 1-4.2 7.7L4 18v2h3v-2h2v-2h2l1.2-1.2 M16 8h0.01";
const DIAMOND: &str = "M12 4l8 8-8 8-8-8Z";
const DOT: &str = "M12 8a4 4 0 1 0 0.01 0Z";
const CLEAR: &str = "M6 6l12 12 M18 6 6 18";
const MOUTH: &str = "M3 12c3-4 15-4 18 0c-3 5-15 5-18 0Z M3 12h18";
const FRAMES: &str = "M3 6h5v12H3Z M9.5 6h5v12h-5Z M16 6h5v12h-5Z";
const EXTEND: &str = "M4 12h16 M16 8l4 4-4 4 M4 7v10";
const REVERSE: &str = "M4 9h13l-3-3 M20 15H7l3 3";
/// a film camera
const CAMERA: &str =
    "M3 8h12v9H3Z M15 11l6-3v9l-6-3 M6 8a2.5 2.5 0 1 1 0.01 0Z M11 8a2.5 2.5 0 1 1 0.01 0Z";
const CHEVRON_RIGHT: &str = "M9 6l6 6-6 6";
const CHEVRON_LEFT: &str = "M15 6l-6 6 6 6";
const CHEVRON_DOWN: &str = "M6 9l6 6 6-6";
const PREVIOUS: &str = "M15 5l-7 7 7 7";
const NEXT: &str = "M9 5l7 7-7 7";
const PLUS: &str = "M12 5v14M5 12h14";
const LAYERS: &str = "M12 3 3 8l9 5 9-5Z M3 13l9 5 9-5";
/// the onion skin's two circles (the second drawn fainter)
const ONION_A: &str = "M2.6 12a6 6 0 1 0 12 0a6 6 0 1 0-12 0Z";
const ONION_B: &str = "M9.4 12a6 6 0 1 0 12 0a6 6 0 1 0-12 0Z";
const LOOP: &str = "M17 2l4 4-4 4 M3 12V9a3 3 0 0 1 3-3h15 M7 22l-4-4 4-4 M21 12v3a3 3 0 0 1-3 3H3";
const WAVE: &str = "M4 10v4M8 7v10M12 4v16M16 8v8M20 11v2";
/// filled shapes, as lines close enough together to fill them
const PLAY: &str = "M7 4v16l13-8Z M8.5 7v10l8.5-5Z M10 10v4l3.5-2Z";
const PAUSE: &str = "M7 5v14M9 5v14 M15 5v14M17 5v14";
const MOUNTAIN: &str = "M1.7 18.9 9.4 8.6l4.3 5.1 2.6-2.6 6 7.7Z M2.7 17.5H21.2 M3.9 16H20.1 \
     M5 14.5H18.9 M6.1 13H13.1 M14.4 13H17.7 M7.2 11.5H11.9 M15.9 11.5H16.6 M8.4 10H10.6";

// ---- the trays ----

struct TrayOption {
    label: String,
    icon: &'static str,
    tag: String,
    /// what picking it does (None: its label, as a named action)
    action: Option<Action>,
}

struct Tray {
    name: &'static str,
    right: bool,
    /// coral (the New tray)
    accent: bool,
    options: Vec<TrayOption>,
    /// the option showing on its trigger
    current: usize,
}

fn opt(label: &str, icon: &'static str, tag: &str) -> TrayOption {
    TrayOption {
        label: label.into(),
        icon,
        tag: tag.into(),
        action: None,
    }
}

/// A cut's name in the Cut tray: its name and length in seconds (as the current app's
/// picker: "Cut 1 · 1.5 s").
pub fn cut_label(s: &State, si: usize, ci: usize) -> String {
    let c = &s.cuts.scenes[si].cuts[ci];
    let secs = frames::cuts::len_of(s, si, ci) as f32 / s.fps.max(1) as f32;
    format!("{} · {secs:.1} s", c.name)
}

/// The timeline's icon trays, as the design has them: two on the left (where you are: every
/// scene, every cut of this one, and a new one), four on the right (drawing).
fn trays(s: &State) -> [Tray; 6] {
    use frames::cuts::ops as cops;
    let (sc, ct) = (s.cuts.scene, s.cuts.cut);
    let mut scenes: Vec<TrayOption> = s
        .cuts
        .scenes
        .iter()
        .enumerate()
        .map(|(i, x)| TrayOption {
            label: x.name.clone(),
            icon: CLAP,
            tag: (i + 1).to_string(),
            action: Some(Action::Other(cops::name(cops::GO, i, 0, ""))),
        })
        .collect();
    scenes.push(TrayOption {
        label: "New scene".into(),
        icon: PLUS,
        tag: String::new(),
        action: Some(Action::Other(cops::name(cops::NEW_SCENE, sc, ct, ""))),
    });
    let mut cuts: Vec<TrayOption> = (0..s.cuts.scenes[sc].cuts.len())
        .map(|i| TrayOption {
            label: cut_label(s, sc, i),
            icon: FILM,
            tag: (i + 1).to_string(),
            action: Some(Action::Other(cops::name(cops::GO, sc, i, ""))),
        })
        .collect();
    cuts.push(TrayOption {
        label: "New cut".into(),
        icon: PLUS,
        tag: String::new(),
        action: Some(Action::Other(cops::name(cops::NEW_CUT, sc, ct, ""))),
    });
    let fixed = |name, right, accent, options: Vec<TrayOption>, i: usize| Tray {
        name,
        right,
        accent,
        current: s.strips.picked[i].min(options.len() - 1),
        options,
    };
    [
        Tray {
            name: "Scene",
            right: false,
            accent: false,
            options: scenes,
            current: sc,
        },
        Tray {
            name: "Cut",
            right: false,
            accent: false,
            options: cuts,
            current: ct,
        },
        fixed(
            "New",
            true,
            false,
            vec![
                TrayOption {
                    action: Some(Action::NewDrawing),
                    ..opt("New drawing", PENCIL_PLUS, "")
                },
                opt("Duplicate drawing", DUP, ""),
                opt("Blank frame", BLANK, ""),
            ],
            2,
        ),
        fixed(
            "Hold",
            true,
            false,
            vec![
                opt("Hold on 1s", CLOCK, "1s"),
                opt("Hold on 2s", CLOCK, "2s"),
                opt("Hold on 3s", CLOCK, "3s"),
            ],
            3,
        ),
        fixed(
            "Mark frame",
            true,
            false,
            vec![
                opt("Key", KEY, "K"),
                opt("Breakdown", DIAMOND, "B"),
                opt("In-between", DOT, ""),
                opt("Clear mark", CLEAR, ""),
            ],
            4,
        ),
        fixed(
            "Frames",
            true,
            false,
            vec![
                opt("Insert frame", FRAMES, "+"),
                opt("Remove frame", FRAMES, "−"),
                opt("Extend hold", EXTEND, ""),
                opt("Reverse frames", REVERSE, ""),
            ],
            5,
        ),
    ]
}

/// What the grid shows ("Show ▾").
pub const SHOW: [&str; 3] = ["All", "Keys and breakdowns", "Keys only"];
/// Onion skin's ranges ("onion ▾"): (label, before, after).
/// Onion skin's strengths: (label, the nearest drawing's opacity).
pub const ONION_EVERY_LAYER: &str = "Every layer";
pub const ONION_KEYS_ONLY: &str = "Keys and breakdowns only";
pub const ONION_SHIFT: &str = "Shift & trace…";
pub const PLAY_RANGES: [&str; 2] = ["This cut", "The whole scene"];
pub const PLAY_MODES: [&str; 3] = ["Once", "Loop", "Ping-pong"];
pub const FRAME_RATES: [u32; 5] = [12, 24, 25, 30, 60];
/// The timeline's zoom: a frame's width, as the design's slider.
pub const ZOOM_MIN: f32 = 8.0;
pub const ZOOM_MAX: f32 = 44.0;
pub const ZOOM_STEP: f32 = 6.0;

/// A cel being dragged, as the current app's timeline drags one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CelDrag {
    layer: usize,
    cel: usize,
    /// by its right edge: its hold; else its place
    hold: bool,
    x0: f32,
    hold0: u32,
    /// frames moved so far
    by: i64,
}

/// The cels picked together on layer `li` (Ctrl+click), while its drawings are in the order
/// they were picked in (undo, a new drawing or a move elsewhere end them); none when fewer
/// than two.
pub fn picked_cels(s: &State, li: usize) -> Vec<usize> {
    match (&s.strips.picks, s.sheet.tracks.get(li)) {
        (Some((l, cels, order)), Some(t))
            if *l == li
                && cels.len() > 1
                && t.cels.iter().map(|c| c.drawing).eq(order.iter().copied()) =>
        {
            cels.clone()
        }
        _ => Vec::new(),
    }
}

/// Ctrl+click on cel `n` of layer `li`: picked with the others, or not.
fn toggle_pick(s: &mut State, li: usize, n: usize) {
    let mut cels = match &s.strips.picks {
        Some((l, c, order))
            if *l == li
                && s.sheet.tracks.get(li).is_some_and(|t| {
                    t.cels.iter().map(|c| c.drawing).eq(order.iter().copied())
                }) =>
        {
            c.clone()
        }
        _ => Vec::new(),
    };
    if let Some(k) = cels.iter().position(|&c| c == n) {
        cels.remove(k);
    } else {
        cels.push(n);
    }
    let order = s
        .sheet
        .tracks
        .get(li)
        .map(|t| t.cels.iter().map(|c| c.drawing).collect())
        .unwrap_or_default();
    s.strips.picks = Some((li, cels, order));
    s.active_layer = li;
}

/// The picked cels of the active layer each held `by` frames longer (shorter): one step.
pub fn hold_picked(s: &mut State, by: i64) -> bool {
    let li = s.active_layer;
    let cels = picked_cels(s, li);
    let Some(t) = s.sheet.tracks.get(li).filter(|_| !cels.is_empty()) else {
        return false;
    };
    let pairs: Vec<String> = cels
        .iter()
        .filter_map(|&i| t.cels.get(i).map(|c| (i, c.hold)))
        .map(|(i, h)| {
            format!(
                "{i}:{}",
                (h as i64 + by).clamp(1, frames::Track::HOLD_MAX as i64)
            )
        })
        .collect();
    s.actions.push(Action::Other(format!(
        "{}{}",
        ops::SET_HOLDS,
        pairs.join(" ")
    )));
    true
}

/// The in and out handles' flags (the ruler's top, logical px): with no loop range set,
/// only they take a press.
const HANDLE_FLAG: f32 = 11.0;

/// How near a cel's right edge (logical px) a press drags its hold.
const EDGE: f32 = 8.0;

/// A cel `w` wide's grip: [`EDGE`], or its last third when it's short (zoomed out), so the
/// rest of it still moves it.
fn edge_of(w: f32) -> f32 {
    EDGE.min(w / 3.0)
}

/// This piece's own state (anything it needs that the rest of the app doesn't).
#[derive(Debug, Clone)]
pub struct StripsState {
    /// the open tray (an index into the trays), if any: one at a time
    pub open_tray: Option<usize>,
    /// each tray's current option
    pub picked: [usize; 6],
    /// how far each tray is open (0 folded, 1 open; eased, so it slides)
    pub tray_p: [f32; 6],
    /// how long a tray takes to open or fold back (checks: none)
    pub tray_secs: f32,
    /// a sound clip being dragged along the scene: which, where the pointer went down, and
    /// the clip's start then
    sound_drag: Option<(usize, f32, i64)>,
    /// the grid's horizontal scroll, logical pixels
    pub scroll_x: f32,
    pub show: usize,
    pub play_range: usize,
    pub play_mode: usize,
    /// the ruler's in (true) or out handle being dragged
    range_drag: Option<bool>,
    /// the last frame the review player's scrub asked for (so a drag asks once per frame)
    scrub_last: Option<u32>,
    /// whether a dropdown's menu was open when its button was pressed (that press closes it)
    pressed_open: bool,
    /// the layer a right-click menu is about
    menu_layer: usize,
    /// the scene and cut a right-click menu is about (and whether it's the scene's)
    pub menu_cut: (usize, usize, bool),
    /// the drawing a right-click menu is about
    menu_drawing: usize,
    /// the frame the ruler's right-click menu is about
    menu_frame: u32,
    /// the drawings strip's frame a right-click menu is about (its drawing), and the one
    /// waiting on "Are you sure you want to delete frame?" (with its "Don't ask me again")
    menu_strip_drawing: u32,
    pub delete_ask: Option<u32>,
    /// the onion skin's pop-up, while it's up: the button it opened from
    onion_pop: Option<Rect>,
    delete_was: bool,
    delete_dont_ask: bool,
    /// the frames picked with Shift+click on a layer (its index): the frame tools work on
    /// them (copy, paste, duplicate, reverse, cycle)
    pub range: Option<(usize, frames::FrameRange)>,
    /// a cel being dragged: its hold (by its right edge) or its place
    cel_drag: Option<CelDrag>,
    /// cels picked together with Ctrl+click (a layer's index, its cels' places, and its
    /// drawings in order when they were picked: they hold while that order does)
    pub picks: Option<(usize, Vec<usize>, Vec<u32>)>,
    /// a picked block's holds when its drag began (a hold drag sets each from these)
    group_hold0: Vec<(usize, u32)>,
    /// the ruler being dragged along (scrubbing)
    scrubbing: bool,
    /// where the widgets went in the last pass (for the tests)
    #[cfg(test)]
    hits: std::collections::HashMap<String, Rect>,
}

impl Default for StripsState {
    fn default() -> Self {
        StripsState {
            open_tray: None,
            tray_p: [0.0; 6],
            tray_secs: TRAY_SECS,
            // Scene 1, Cut 2, New drawing, Hold on 2s, Key, Insert frame
            picked: [0, 1, 0, 1, 0, 0],
            sound_drag: None,
            scroll_x: 0.0,
            show: 0,
            play_range: 0,
            range_drag: None,
            play_mode: 1,
            scrub_last: None,
            pressed_open: false,
            menu_layer: 0,
            menu_cut: (0, 0, false),
            menu_drawing: 0,
            menu_frame: 0,
            menu_strip_drawing: 0,
            delete_ask: None,
            onion_pop: None,
            delete_was: false,
            delete_dont_ask: false,
            range: None,
            cel_drag: None,
            picks: None,
            group_hold0: Vec::new(),
            scrubbing: false,
            #[cfg(test)]
            hits: Default::default(),
        }
    }
}

impl StripsState {
    /// A sound clip is being dragged (its move becomes an undo step once let go).
    pub fn dragging_sound(&self) -> bool {
        self.sound_drag.is_some()
    }

    /// A cel is being dragged (its hold or place: one undo step once let go).
    pub fn dragging_cel(&self) -> bool {
        self.cel_drag.is_some()
    }
}

pub fn build(f: &mut Frame, r: Rect, s: &mut State) {
    // what the strips show follows the exposure sheet
    frames::derive(s);
    keys(f, s);
    // twice: first for the input (what's clicked changes the state, menus open and pick),
    // then to draw the state as it is now, so a click shows in the pass it happens in
    DRAW.set(false);
    strip(f, r, s);
    #[cfg(test)]
    s.strips.hits.clear();
    DRAW.set(true);
    put(f, Quad::rect(r.x, r.y, r.w, r.h, INK).radius(22.0));
    strip(f, r, s);
}

/// The timeline's keys (not while typing): N a new drawing, O onion skin, ← and → a frame,
/// Enter plays or stops.
fn keys(f: &mut Frame, s: &mut State) {
    if f.typing() {
        return;
    }
    if f.take_plain_key("n") {
        s.actions.push(Action::NewDrawing);
    }
    // F5, F6, F7 and with Shift, as Animate's: extend a frame, a keyframe (a copy), a blank
    // keyframe; take a frame away, take the keyframe away
    for (shift, key, op) in [
        (true, "F5", frames::ops::REMOVE_FRAME),
        (true, "F6", frames::ops::CLEAR_KEY),
        (false, "F5", frames::ops::EXTEND_FRAME),
        (false, "F6", frames::ops::INSERT_KEY),
        (false, "F7", frames::ops::INSERT_BLANK_KEY),
    ] {
        let hit = if shift {
            f.take_shift_key(key)
        } else {
            f.take_plain_key(key)
        };
        if hit {
            // (frames picked together: F5 and Shift+F5 hold each of them)
            let by = match op {
                frames::ops::EXTEND_FRAME => 1,
                frames::ops::REMOVE_FRAME => -1,
                _ => 0,
            };
            if by == 0 || !hold_picked(s, by) {
                s.actions.push(Action::Other(op.into()));
            }
        }
    }
    // Shift+O: this frame pinned to the light table (or taken off it); Shift+Space plays
    // (before O: a plain key's check doesn't tell Shift)
    if f.take_shift_key("o") {
        s.actions.push(Action::Other(frames::ops::PIN.into()));
    }
    if f.take_plain_key("o") {
        s.onion = !s.onion;
    }
    if f.take_shift_key("space") {
        s.actions.push(if s.playing {
            Action::Stop
        } else {
            Action::Play
        });
    }
    // Alt+I and Alt+O: the loop range from or to this frame
    if f.take_alt_key("i") {
        s.actions.push(Action::Other(frames::ops::LOOP_FROM.into()));
    }
    if f.take_alt_key("o") {
        s.actions.push(Action::Other(frames::ops::LOOP_TO.into()));
    }
    // the frame tools, on the picked frames (or the cel under the playhead)
    if f.take_alt_key("c") {
        s.actions
            .push(Action::Other(frames::ops::COPY_FRAMES.into()));
    }
    if f.take_alt_key("v") {
        s.actions
            .push(Action::Other(frames::ops::PASTE_FRAMES.into()));
    }
    if f.take_shift_key("d") {
        s.actions
            .push(Action::Other(frames::ops::DUPLICATE_FRAMES.into()));
    }
    // Shift+M: a sync marker on this frame, or off it (while playing: tapped to the sound,
    // only added)
    if f.take_shift_key("m") {
        s.actions.push(Action::Other(
            if s.playing {
                frames::ops::MARKER_ADD
            } else {
                frames::ops::MARKER
            }
            .into(),
        ));
    }
    // Shift+K: the drawing here marked key → breakdown → in-between → none (the current
    // app's `markKind`)
    if f.take_shift_key("k") {
        let mark = s
            .sheet
            .tracks
            .get(s.active_layer)
            .and_then(|t| t.at(s.frame).map(|(i, _)| t.cels[i]))
            .filter(|c| c.drawing != 0)
            .map(|c| c.mark);
        if let Some(m) = mark {
            let next = match m {
                Mark::None => frames::ops::KEY,
                Mark::Key => frames::ops::BREAKDOWN,
                Mark::Breakdown => frames::ops::IN_BETWEEN,
                Mark::InBetween => frames::ops::CLEAR_MARK,
            };
            s.actions.push(Action::Other(next.into()));
        }
    }
    if s.strips.range.is_some() && f.take_key("Escape", false) {
        s.strips.range = None;
    }
    // (every press since the last pass: quick presses each step, none is lost)
    while f.take_key("Left", false) {
        s.actions.push(Action::PreviousFrame);
    }
    while f.take_key("Right", false) {
        s.actions.push(Action::NextFrame);
    }
    if f.take_key("Return", false) {
        s.actions.push(if s.playing {
            Action::Stop
        } else {
            Action::Play
        });
    }
}

fn strip(f: &mut Frame, r: Rect, s: &mut State) {
    match s.workspace {
        Workspace::Animate | Workspace::Everything => timeline(f, r, s),
        Workspace::Draw => frame_strip(f, r, s),
        Workspace::Colour => to_colour(f, r, s),
        Workspace::Review => review_player(f, r, s),
    }
}

// ---- small helpers ----

thread_local! {
    /// Whether this run of the strip draws (the second) or only takes the input (the first).
    static DRAW: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    /// Where presses reach (the rows in view, while the grid's rows scroll), if limited.
    static REACH: std::cell::Cell<Option<Rect>> = const { std::cell::Cell::new(None) };
}

fn drawing() -> bool {
    DRAW.get()
}

fn put(f: &mut Frame, q: Quad) {
    if drawing() {
        f.put(q);
    }
}

fn icon(f: &mut Frame, path: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
    if drawing() {
        f.icon(path, x, y, size, color);
    }
}

fn put_text(f: &mut Frame, laid: &Laid, x: f32, y: f32) {
    if drawing() {
        f.put_text(laid, x, y);
    }
}

fn tooltip(f: &mut Frame, owner: u64, label: &str, r: Rect) {
    if drawing() {
        f.tooltip(owner, label, r);
    }
}

/// A widget's response: clicks count in the input run only (the drawing run sees the same
/// pointer, and mustn't act twice).
fn act(f: &mut Frame, owner: u64, r: Rect) -> Response {
    let r = match REACH.get() {
        Some(c) => {
            let (x0, y0) = (r.x.max(c.x), r.y.max(c.y));
            let (x1, y1) = (r.right().min(c.right()), r.bottom().min(c.bottom()));
            Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
        }
        None => r,
    };
    let mut res = f.interact(owner, r);
    if drawing() {
        res.clicked = false;
        res.context = false;
    }
    res
}

#[cfg(test)]
fn hit(s: &mut State, name: &str, r: Rect) {
    s.strips.hits.insert(name.to_string(), r);
}
#[cfg(not(test))]
fn hit(_: &mut State, _: &str, _: Rect) {}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn text(f: &mut Frame, s: &str, size: f32, weight: u16, color: [f32; 4]) -> Laid {
    f.lay_out(s, &Style::body(size, color).weight(weight), None)
}

/// Text with its left edge at `x`, centred on `cy`.
fn text_at(f: &mut Frame, laid: &Laid, x: f32, cy: f32) {
    put_text(f, laid, x, cy - laid.height / 2.0);
}

/// An icon `size` square, centred in `r`.
fn icon_in(f: &mut Frame, path: &str, r: Rect, size: f32, color: [f32; 4]) {
    icon(
        f,
        path,
        r.x + (r.w - size) / 2.0,
        r.y + (r.h - size) / 2.0,
        size,
        color,
    );
}

/// A flat dark button: `bg`, lighter when hovered, darker while held.
fn pad(f: &mut Frame, name: &str, r: Rect, bg: [f32; 4], radius: f32) -> Response {
    let res = act(f, id(name), r);
    let fill = if res.held {
        mix(bg, [0.0, 0.0, 0.0, bg[3].max(0.5)], 0.2)
    } else if res.hovered {
        if bg[3] == 0.0 {
            alpha(ON_DARK, 0.08)
        } else {
            mix(bg, ON_DARK, 0.12)
        }
    } else {
        bg
    };
    put(f, Quad::rect(r.x, r.y, r.w, r.h, fill).radius(radius));
    res
}

/// A dark icon button.
fn icon_pad(
    f: &mut Frame,
    name: &str,
    r: Rect,
    bg: [f32; 4],
    path: &str,
    size: f32,
    fg: [f32; 4],
) -> Response {
    let res = pad(f, name, r, bg, 9.0);
    icon_in(f, path, r, size, fg);
    res
}

/// The onion skin's two circles in `r`.
fn onion_icon(f: &mut Frame, x: f32, cy: f32, size: f32, fg: [f32; 4]) {
    let y = cy - size / 2.0;
    icon(f, ONION_A, x, y, size, fg);
    icon(f, ONION_B, x, y, size, alpha(fg, fg[3] * 0.45));
}

/// Where three groups go in a row from `x0` to `x1`: the first at the start, the last at the
/// end, the middle one centred in the space between (as the design's flexible spacers).
fn three(x0: f32, x1: f32, gap: f32, a: f32, b: f32, c: f32) -> (f32, f32, f32) {
    let free = (x1 - x0 - a - b - c).max(2.0 * gap);
    (x0, x0 + a + free / 2.0, x1 - c)
}

// ---- menus (dark, opened above what they're for: the strip is at the window's foot) ----

#[derive(Debug)]
enum M {
    Head(String),
    Item(String, String),
    Sep,
}

impl From<crate::shell::scenes_ui::Item> for M {
    fn from(i: crate::shell::scenes_ui::Item) -> M {
        use crate::shell::scenes_ui::Item;
        match i {
            Item::Head(t) => M::Head(t),
            Item::Item(t, h) => M::Item(t, h),
            Item::Sep => M::Sep,
        }
    }
}

fn item(t: &str, hint: &str) -> M {
    M::Item(t.into(), hint.into())
}

fn check(on: bool) -> &'static str {
    if on { "✓" } else { "" }
}

fn menu_height(items: &[M]) -> f32 {
    12.0 + items
        .iter()
        .map(|m| match m {
            M::Head(_) => 26.0,
            M::Item(..) => 32.0,
            M::Sep => 9.0,
        })
        .sum::<f32>()
}

/// Open the menu `name` with its foot just above `y`, its left edge at `x` (kept on the strip).
fn open_above(f: &mut Frame, name: &str, items: &[M], x: f32, y: f32, strip: Rect) {
    let x = x.min(strip.right() - 280.0).max(strip.x);
    f.open(name, x, y - 6.0 - menu_height(items));
}

fn show_menu(f: &mut Frame, name: &str, items: &[M]) -> Option<String> {
    // in the input run: the menu draws itself above everything, and a pick changes the state
    // before the strip is drawn
    if drawing() {
        return None;
    }
    f.menu(name, |m| {
        for it in items {
            match it {
                M::Head(t) => m.head(t),
                M::Item(t, h) => {
                    m.item(t, h);
                }
                M::Sep => m.separator(),
            }
        }
    })
}

/// A button that opens a menu above it (a second press while it's open closes it).
fn menu_button(
    f: &mut Frame,
    s: &mut State,
    menu: &str,
    res: Response,
    items: &[M],
    r: Rect,
    strip: Rect,
) {
    if res.held && f.pointer().pressed {
        s.strips.pressed_open = f.is_open(menu);
    }
    if res.clicked && !s.strips.pressed_open {
        open_above(f, menu, items, r.x, r.y, strip);
    }
}

fn layer_options(s: &State, layer: usize) -> Vec<M> {
    let Some(l) = s.layers.get(layer) else {
        return vec![];
    };
    vec![
        M::Head(l.name.clone()),
        item(
            if l.locked {
                "Unlock layer"
            } else {
                "Lock layer"
            },
            "",
        ),
        M::Sep,
        item("Cel layer: a drawing per exposure", check(l.kind == 'C')),
        item("Static: one drawing all cut long", check(l.kind == 'S')),
        M::Sep,
        item("All on ones", ""),
        item("All on twos", ""),
        item("All on threes", ""),
    ]
}

fn layer_option_picked(s: &mut State, layer: usize, picked: &str) {
    let Some(l) = s.layers.get_mut(layer) else {
        return;
    };
    match picked {
        "Lock layer" => l.locked = true,
        "Unlock layer" => l.locked = false,
        "Cel layer: a drawing per exposure" => l.kind = 'C',
        "Static: one drawing all cut long" => l.kind = 'S',
        other => {
            // (about this layer: it becomes the active one first)
            s.active_layer = layer;
            s.actions.push(Action::Other(other.to_string()));
        }
    }
}

/// The onion skin's button: a press opens its pop-up (a second press puts it away).
fn onion_button(f: &mut Frame, s: &mut State, res: Response, r: Rect) {
    if res.held && f.pointer().pressed {
        s.strips.pressed_open = f.is_open(ONION_POP);
    }
    if (res.clicked && !s.strips.pressed_open) || res.context {
        s.strips.onion_pop = Some(r);
        f.open(ONION_POP, r.x, r.y);
    }
}

const ONION_POP: &str = "strips/onion-pop";

/// The onion skin's settings, in a little pop-up above its button: on or off, how many
/// drawings before and after, how strong, every layer, keys only, their colours, shift &
/// trace. (Drawn in the strip's drawing run only, so each press acts once.)
fn onion_popup(f: &mut Frame, s: &mut State) {
    let win = f.window();
    if !drawing() {
        return;
    }
    if !f.is_open(ONION_POP) {
        s.strips.onion_pop = None;
        return;
    }
    let Some(b) = s.strips.onion_pop else {
        return;
    };
    const CONTENT: &str = "strips/onion-pop/content";
    let w = 300.0f32;
    let h = (f.value(CONTENT, 460.0) + 32.0).min(win.h - 16.0);
    let x = b.x.min(win.right() - w - 8.0).max(win.x + 8.0);
    let y = (b.y - 8.0 - h).max(win.y + 8.0);
    let now = painting_hex(s);
    f.popup_at(ONION_POP, Rect::new(x, y, w, h), 22.0, 16.0, 1.0, |f| {
        let t = f.theme();
        let top = f.alloc(0.0, 0.0).y;
        let iw = w - 32.0;
        let label = |f: &mut Frame, text: &str, value: &str| {
            let l = f.lay_out(text, &Style::body(13.0, t.ink).weight(600), None);
            let vl = f.lay_out(
                value,
                &Style::body(13.0, alpha(t.ink, 0.55)).weight(600),
                None,
            );
            let r = f.alloc(0.0, l.height);
            f.put_text(&l, r.x, r.y);
            f.put_text(&vl, r.right() - vl.width, r.y);
        };
        f.heading("Onion skin");
        let mut on = s.onion;
        let text = if on { "On (O)" } else { "Off (O)" };
        if f.toggle("strips/onion-pop/on", text, &mut on).changed {
            s.onion = on;
        }
        let o = &mut s.settings.onion;
        label(f, "Drawings before", &o.before.to_string());
        let mut v = o.before as f32;
        if f.slider("strips/onion-pop/before", &mut v, 0.0, 5.0, iw)
            .changed
        {
            o.before = v.round() as u32;
            s.onion = true;
        }
        let o = &mut s.settings.onion;
        label(f, "Drawings after", &o.after.to_string());
        let mut v = o.after as f32;
        if f.slider("strips/onion-pop/after", &mut v, 0.0, 5.0, iw)
            .changed
        {
            o.after = v.round() as u32;
            s.onion = true;
        }
        let o = &mut s.settings.onion;
        label(f, "Strength", &format!("{}%", (o.opacity * 100.0).round()));
        let mut v = o.opacity;
        if f.slider("strips/onion-pop/opacity", &mut v, 0.05, 1.0, iw)
            .changed
        {
            o.opacity = (v * 20.0).round() / 20.0;
            s.onion = true;
        }
        let o = &mut s.settings.onion;
        let mut all = o.all_layers();
        if f.toggle("strips/onion-pop/layers", ONION_EVERY_LAYER, &mut all)
            .changed
        {
            o.layers = if all { "all" } else { "active" }.into();
        }
        let mut keys = o.keys_only;
        if f.toggle("strips/onion-pop/keys", ONION_KEYS_ONLY, &mut keys)
            .changed
        {
            o.keys_only = keys;
        }
        // their colours: a few, the one being painted with among them
        let presets = ["#e0453a", "#22a05a", "#3d6bff", "#8b5cf6", "#16161a"];
        let mut opts: Vec<String> = presets.iter().map(|c| c.to_string()).collect();
        for c in [
            &now,
            &s.settings.onion.before_colour,
            &s.settings.onion.after_colour,
        ] {
            if !opts.iter().any(|x| x.eq_ignore_ascii_case(c)) {
                opts.push(c.clone());
            }
        }
        for (k, name) in [(0, "Before"), (1, "After")] {
            label(f, &format!("{name} colour"), "");
            let r = f.alloc(0.0, 30.0);
            let o = &mut s.settings.onion;
            let c = if k == 0 {
                &mut o.before_colour
            } else {
                &mut o.after_colour
            };
            let mut v = c.clone();
            if crate::shell::kit::colour_chips(
                f,
                &format!("strips/onion-pop/colour/{k}"),
                r,
                &mut v,
                &opts,
            ) {
                *c = v;
                s.onion = true;
            }
        }
        let mut sh = s.shift.open;
        if f.toggle("strips/onion-pop/shift", "Shift & trace", &mut sh)
            .changed
        {
            s.shift.open = sh;
            s.onion |= sh;
        }
        let used = (f.alloc(0.0, 0.0).y - top).max(60.0);
        if (f.value(CONTENT, used) - used).abs() > 0.5 {
            // (its height follows in the next frame, without waiting for input)
            f.again_at(std::time::Instant::now());
        }
        f.set_value(CONTENT, used);
    });
}

/// The colour being painted with, as the settings keep a colour ("#rrggbb").
fn painting_hex(s: &State) -> String {
    crate::shell::panel::hex_name(s.colour).to_lowercase()
}

/// A layer's cels from the exposure sheet: (first frame, hold, mark, drawing) each.
fn spans(s: &State, layer: usize) -> Vec<(u32, u32, Mark, u32)> {
    // a static layer: its drawing all cut long
    if let Some(t) = s.sheet.tracks.get(layer).filter(|t| t.kind == 'S') {
        let d = t.static_drawing();
        let mark = t
            .cels
            .iter()
            .find(|c| c.drawing == d)
            .map_or(Mark::None, |c| c.mark);
        return vec![(0, s.frames.max(1), mark, d)];
    }
    s.sheet
        .tracks
        .get(layer)
        .map(|t| {
            t.spans()
                .into_iter()
                .map(|(a, c)| (a, c.hold, c.mark, c.drawing))
                .collect()
        })
        .unwrap_or_default()
}

/// A drawing's number on its layer (1, 2…, as the timeline labels its cels).
fn drawing_number(s: &State, layer: usize, drawing: u32) -> Option<usize> {
    let t = s.sheet.tracks.get(layer)?;
    t.drawings()
        .iter()
        .position(|d| *d == drawing)
        .map(|i| i + 1)
}

/// A drawing's small picture in `r` (on white), kept in the atlas by drawing.
fn thumb(f: &mut Frame, t: Option<&Thumb>, d: u32, r: Rect, radius: f32) {
    put(f, Quad::rect(r.x, r.y, r.w, r.h, WHITE).radius(radius));
    let Some(t) = t else {
        return;
    };
    let k = (r.w / t.w as f32).min(r.h / t.h as f32);
    let (w, h) = (k * t.w as f32, k * t.h as f32);
    let at = Rect::new(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h);
    // (in the drawing run only, as every quad here)
    if drawing() {
        f.picture(&format!("strips/thumb/{d}"), t.w, t.h, &t.px, at);
    }
}

// ---- Animate: the timeline ----

const TRIGGER_H: f32 = 34.0;

fn tray_trigger_w(f: &mut Frame, t: &Tray, cur: &TrayOption) -> (f32, Option<Laid>) {
    let fg = if t.accent { WHITE } else { ON_DARK };
    let tag = (!cur.tag.is_empty()).then(|| text(f, &cur.tag, 11.0, 700, fg));
    let w = 8.0 + 18.0 + tag.as_ref().map_or(0.0, |l| 3.0 + l.width) + 3.0 + 12.0 + 6.0;
    (w, tag)
}

fn tray_option_w(f: &mut Frame, o: &TrayOption, fg: [f32; 4]) -> (f32, Option<Laid>) {
    let tag = (!o.tag.is_empty()).then(|| text(f, &o.tag, 11.0, 700, fg));
    let w = (6.0 + 18.0 + tag.as_ref().map_or(0.0, |l| 2.0 + l.width) + 6.0).max(34.0);
    (w, tag)
}

/// How long a tray takes to open or fold back.
const TRAY_SECS: f32 = 0.18;

/// How far tray `i` is open, eased in and out (0 to 1).
fn tray_open(s: &State, i: usize) -> f32 {
    let p = s
        .strips
        .tray_p
        .get(i)
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

/// A tray's width: its trigger, and its options as far as it's open (2 px around).
fn tray_w(f: &mut Frame, s: &State, t: &Tray, i: usize) -> f32 {
    let cur = &t.options[t.current];
    let (w, _) = tray_trigger_w(f, t, cur);
    let p = tray_open(s, i);
    let mut more = 0.0;
    if p > 0.0 {
        more += 4.0;
        for (k, o) in t.options.iter().enumerate() {
            more += tray_option_w(f, o, ON_DARK).0 + if k > 0 { 2.0 } else { 0.0 };
        }
    }
    w + more * p + 4.0
}

/// One tray at `x`: its trigger (the current option's icon and ›), and, when open, every
/// option beside it. Picking one does it, makes it the tray's icon and folds the tray back.
/// A right-click on the Scene or Cut tray's trigger or one of its scenes or cuts opens that
/// one's menu.
fn tray(f: &mut Frame, s: &mut State, t: &Tray, i: usize, x: f32, cy: f32, strip: Rect) {
    let open = s.strips.open_tray == Some(i);
    let p = tray_open(s, i);
    let w = tray_w(f, s, t, i);
    let wrap = Rect::new(x, cy - TRIGGER_H / 2.0 - 2.0, w, TRIGGER_H + 4.0);
    if p > 0.0 {
        put(
            f,
            Quad::rect(wrap.x, wrap.y, wrap.w, wrap.h, TRAY_OPEN).radius(12.0),
        );
    }
    let cur = &t.options[t.current];
    let (tw, tag) = tray_trigger_w(f, t, cur);
    let tr = Rect::new(x + 2.0, cy - TRIGGER_H / 2.0, tw, TRIGGER_H);
    let (bg, fg) = match (t.accent, open) {
        (true, _) => (CORAL, WHITE),
        (false, true) => (RAISED_OPEN, ON_DARK),
        (false, false) => (RAISED, ON_DARK),
    };
    let name = format!("strips/tray/{}", t.name);
    hit(s, &name, tr);
    let res = pad(f, &name, tr, bg, 10.0);
    let mut ix = tr.x + 8.0;
    icon(f, cur.icon, ix, cy - 9.0, 18.0, fg);
    ix += 18.0 + 3.0;
    if let Some(l) = &tag {
        text_at(f, l, ix, cy);
        ix += l.width + 3.0;
    }
    let chevron = if open { CHEVRON_LEFT } else { CHEVRON_RIGHT };
    icon(f, chevron, ix, cy - 6.0, 12.0, alpha(fg, 0.75));
    if res.hovered {
        let label = format!(
            "{}: {}{}",
            t.name,
            cur.label,
            if open { ". Collapse" } else { ". Show more" }
        );
        tooltip(f, id(&name), &label, tr);
    }
    if res.clicked {
        s.strips.open_tray = if open { None } else { Some(i) };
    }
    let where_menu = |s: &mut State, f: &mut Frame, k: usize, r: Rect| {
        let (sc, ct) = (s.cuts.scene, s.cuts.cut);
        let about = if i == 0 { (k, 0, true) } else { (sc, k, false) };
        if i <= 1
            && k < if i == 0 {
                s.cuts.scenes.len()
            } else {
                s.cuts.scenes[sc].cuts.len()
            }
        {
            s.strips.menu_cut = about;
            let _ = ct;
            let items = crate::shell::scenes_ui::menu_items(s, about);
            let items: Vec<M> = items.into_iter().map(M::from).collect();
            open_above(f, crate::shell::scenes_ui::MENU, &items, r.x, r.y, strip);
        }
    };
    if res.context {
        where_menu(s, f, t.current, tr);
    }
    // (folded: nothing; opening or folding back: the options the tray has reached, fading)
    if p <= 0.0 {
        return;
    }
    let mut ox = tr.right() + 4.0;
    for (k, o) in t.options.iter().enumerate() {
        let on = k == t.current;
        let (ow, _) = tray_option_w(f, o, ON_DARK);
        let r = Rect::new(ox, cy - TRIGGER_H / 2.0, ow, TRIGGER_H);
        if r.right() > wrap.right() - 1.0 {
            break;
        }
        let fade = |c: [f32; 4]| alpha(c, c[3] * p);
        let fg = fade(if on { INK } else { ON_DARK });
        let (_, tag) = tray_option_w(f, o, fg);
        if !open {
            // folding back: only shown
            if on {
                put(f, Quad::rect(r.x, r.y, r.w, r.h, fade(ON_DARK)).radius(9.0));
            }
            let content = 18.0 + tag.as_ref().map_or(0.0, |l| 2.0 + l.width);
            let cx = r.x + (r.w - content) / 2.0;
            icon(f, o.icon, cx, cy - 9.0, 18.0, fg);
            if let Some(l) = &tag {
                text_at(f, l, cx + 20.0, cy);
            }
            ox += ow + 2.0;
            continue;
        }
        let oname = format!("strips/tray/{}/{}", t.name, o.label);
        hit(s, &oname, r);
        let res = pad(
            f,
            &oname,
            r,
            if on {
                fade(ON_DARK)
            } else {
                alpha(ON_DARK, 0.0)
            },
            9.0,
        );
        let content = 18.0 + tag.as_ref().map_or(0.0, |l| 2.0 + l.width);
        let mut cx = r.x + (r.w - content) / 2.0;
        icon(f, o.icon, cx, cy - 9.0, 18.0, fg);
        cx += 20.0;
        if let Some(l) = &tag {
            text_at(f, l, cx, cy);
        }
        if res.hovered {
            tooltip(f, id(&oname), &o.label, r);
        }
        if res.context {
            where_menu(s, f, k, r);
        }
        if res.clicked {
            if i > 1 {
                s.strips.picked[i] = k;
            }
            s.strips.open_tray = None;
            s.actions.push(match &o.action {
                Some(a) => a.clone(),
                None => Action::Other(o.label.clone()),
            });
        }
        ox += ow + 2.0;
    }
}

fn timeline(f: &mut Frame, r: Rect, s: &mut State) {
    let (x0, x1) = (r.x + 12.0, r.right() - 12.0);
    // the "where you are and drawing" row: two trays on the left, four on the right
    let cy = r.y + 8.0 + 19.0;
    let mut x = x0;
    let all = trays(s);
    // each tray sliding open or folding back
    for (i, t) in all.iter().enumerate().take(s.strips.tray_p.len()) {
        let to = if s.strips.open_tray == Some(i) {
            1.0
        } else {
            0.0
        };
        let secs = s.strips.tray_secs;
        s.strips.tray_p[i] = f.eased(&format!("strips/tray/{}/open", t.name), to, secs);
    }
    for (i, t) in all.iter().enumerate().filter(|(_, t)| !t.right) {
        let w = tray_w(f, s, t, i);
        tray(f, s, t, i, x, cy, r);
        x += w + 6.0;
    }
    let right: Vec<usize> = (0..all.len()).filter(|i| all[*i].right).collect();
    let widths: Vec<f32> = right.iter().map(|i| tray_w(f, s, &all[*i], *i)).collect();
    let mut x = x1 - widths.iter().sum::<f32>() - 6.0 * (right.len() as f32 - 1.0);
    // + New: a new drawing in one click, as the Draw strip's (mid-animation, no keys
    // needed); the trays after it
    let new_l = text(f, "New", 13.0, 600, WHITE);
    let new_w = 12.0 + 16.0 + 6.0 + new_l.width + 12.0;
    let new = Rect::new(x - 6.0 - new_w, cy - TRIGGER_H / 2.0, new_w, TRIGGER_H);
    hit(s, "strips/new-drawing", new);
    let res = pad(f, "strips/new-drawing", new, CORAL, 10.0);
    icon(f, PLUS, new.x + 12.0, cy - 8.0, 16.0, WHITE);
    text_at(f, &new_l, new.x + 12.0 + 16.0 + 6.0, cy);
    if res.clicked {
        s.actions.push(Action::NewDrawing);
    }
    if res.hovered {
        tooltip(
            f,
            id("strips/new-drawing"),
            "A new drawing on this frame",
            new,
        );
    }
    for (i, w) in right.into_iter().zip(widths) {
        tray(f, s, &all[i], i, x, cy, r);
        x += w + 6.0;
    }
    // a scene's or cut's menu (a right-click on its tray)
    let items: Vec<M> = crate::shell::scenes_ui::menu_items(s, s.strips.menu_cut)
        .into_iter()
        .map(M::from)
        .collect();
    if let Some(p) = show_menu(f, crate::shell::scenes_ui::MENU, &items) {
        crate::shell::scenes_ui::menu_picked(s, s.strips.menu_cut, &p);
    }

    // the grid
    let bar_h = 30.0;
    let grid = Rect::new(x0, r.y + 54.0, x1 - x0, r.h - 54.0 - 8.0 - bar_h - 8.0);
    grid_area(f, grid, r, s);

    // the "playback and view" bar
    playback_bar(
        f,
        Rect::new(x0, r.bottom() - 8.0 - bar_h, x1 - x0, bar_h),
        r,
        s,
    );
}

const NAMES_W: f32 = 170.0;
const EYE: &str = "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z M12 9a3 3 0 1 0 0.01 0Z";
const EYE_OFF: &str = "M3 3l18 18 M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.1 M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 4.4-1";
const RULER_H: f32 = 24.0;

fn grid_area(f: &mut Frame, g: Rect, strip: Rect, s: &mut State) {
    put(f, Quad::rect(g.x, g.y, g.w, g.h, GRID).radius(12.0));
    let rows = s.layers.len() + s.sound.clips.len().max(1);
    let rh = ((g.h - RULER_H) / rows as f32).clamp(20.0, 31.0);
    // (more rows than the room shows: the names' column scrolls them, and they're clipped
    // to the grid; nothing runs past it into the bar under it)
    let body = Rect::new(g.x, g.y + RULER_H, g.w, (g.h - RULER_H).max(0.0));
    let max_y = (rows as f32 * rh + 2.0 - body.h).max(0.0);
    let mut oy = f.value("strips/rows/scroll", 0.0);
    {
        let p = f.pointer();
        let names = Rect::new(g.x, body.y, NAMES_W, body.h);
        if !drawing()
            && max_y > 0.0
            && p.scroll != 0.0
            && p.inside
            && names.contains(p.x, p.y)
            && !f.is_open_any()
        {
            oy += p.scroll;
        }
    }
    oy = oy.clamp(0.0, max_y);
    f.set_value("strips/rows/scroll", oy);
    let cw = s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
    let fx = g.x + NAMES_W;
    let fw = g.w - NAMES_W;
    // as many frames as fill the width, and some after the cut's end
    let columns = (s.frames + 8).max((fw / cw).ceil() as u32 + 1);
    let max_scroll = (columns as f32 * cw - fw).max(0.0);
    let p = f.pointer();
    let frames_area = Rect::new(fx, g.y, fw, g.h);
    if !drawing()
        && p.scroll != 0.0
        && p.inside
        && frames_area.contains(p.x, p.y)
        && !f.is_open_any()
    {
        s.strips.scroll_x += p.scroll;
    }
    s.strips.scroll_x = s.strips.scroll_x.clamp(0.0, max_scroll);
    let left = fx - s.strips.scroll_x;
    let clip = [fx, g.y, g.right(), g.bottom()];
    let first = (s.strips.scroll_x / cw).floor() as u32;
    let last = (((s.strips.scroll_x + fw) / cw).ceil() as u32).min(columns);

    // the ruler: a click goes to that frame
    let ruler = Rect::new(fx, g.y, fw, RULER_H);
    hit(s, "strips/ruler", ruler);
    let res = act(f, id("strips/ruler"), ruler);
    let under = ((p.x - left) / cw).floor().max(0.0) as u32;
    // (a press on the in or out handle is theirs, not a scrub)
    let on_handle = s.frames >= 2 && (s.sheet.loop_range.is_some() || p.y < g.y + HANDLE_FLAG) && {
        let (a, b) = s.sheet.loop_range.unwrap_or((0, s.frames - 1));
        [a, b + 1]
            .iter()
            .any(|&at| (p.x - (left + at as f32 * cw)).abs() <= 6.0)
    };
    if res.held && p.pressed && !on_handle && s.strips.range_drag.is_none() {
        s.strips.scrubbing = true;
    }
    if s.strips.scrubbing {
        // dragging along the frame numbers: the frame under the pointer, as it changes
        let to = under.min(s.frames.saturating_sub(1));
        if to != s.frame {
            go_to(s, to);
        }
        if !p.down {
            s.strips.scrubbing = false;
        }
    } else if res.clicked && !on_handle {
        go_to(s, under.min(s.frames.saturating_sub(1)));
    }
    if res.context {
        s.strips.menu_frame = under.min(s.frames.saturating_sub(1));
        let items = ruler_menu(s, s.strips.menu_frame);
        open_above(f, "strips/ruler-menu", &items, p.x, p.y, strip);
    }
    if let Some((a, b)) = s.sheet.loop_range {
        let x = left + a as f32 * cw;
        put(
            f,
            Quad::rect(x, g.y + RULER_H - 4.0, (b + 1 - a) as f32 * cw, 4.0, SUN).clip(clip),
        );
    }
    in_out(f, s, g, left, cw, clip);
    // the frames pinned to the light table: blue, at the ruler's foot
    for &fr in frames::light_table(s) {
        let x = left + fr as f32 * cw;
        put(
            f,
            Quad::rect(
                x + 2.0,
                g.y + RULER_H - 7.0,
                (cw - 4.0).max(2.0),
                4.0,
                hex(0x3D6BFF),
            )
            .radius(2.0)
            .clip(clip),
        );
    }
    // the sync markers on this cut's frames (and their labels)
    for (fr, label) in frames::cut_markers(s) {
        let x = left + fr as f32 * cw;
        put(
            f,
            Quad::rect(x, g.y + 2.0, 2.0, RULER_H - 4.0, CORAL)
                .radius(1.0)
                .clip(clip),
        );
        if !label.is_empty() {
            let l = text(f, &ellipsize(&label, 18), 9.0, 600, CORAL);
            text_at(f, &l, x + 4.0, g.y + 7.0);
        }
    }
    for k in first..last {
        let fnum = k + 1;
        let cx = left + k as f32 * cw;
        let current = k == s.frame;
        if current {
            put(f, Quad::rect(cx, g.y, cw, RULER_H, CORAL).clip(clip));
        }
        if fnum == 1 || fnum % 5 == 0 || current {
            let l = text(
                f,
                &fnum.to_string(),
                10.0,
                600,
                if current { INK } else { RULER },
            );
            let tx = cx + 3.0;
            if tx >= fx && tx + l.width <= g.right() - 2.0 {
                put_text(f, &l, tx, g.y + 6.0);
            }
        }
    }

    // above the names: the heading and New layer
    let hl = text(f, "LAYERS", 10.0, 700, RULER);
    text_at(f, &hl, g.x + 10.0, g.y + RULER_H / 2.0);
    let nb = Rect::new(g.x + NAMES_W - 6.0 - 22.0, g.y + 1.0, 22.0, 22.0);
    hit(s, "strips/new-layer", nb);
    let res = act(f, id("strips/new-layer"), nb);
    put(f, Quad::rect(nb.x, nb.y, nb.w, nb.h, RAISED).radius(6.0));
    f.icon(PLUS, nb.x + 4.0, nb.y + 4.0, 14.0, ON_DARK);
    if res.clicked {
        s.actions.push(Action::NewLayer);
    }

    // the rows: a layer each, then the sound (moved up by the scroll; clipped to the grid)
    let rows_from = f.here();
    REACH.set(Some(body));
    for (li, layer) in s.layers.clone().iter().enumerate() {
        let y = g.y + RULER_H + li as f32 * rh - oy;
        put(f, Quad::rect(g.x, y, g.w, 1.0, GRID_LINE));
        let name_r = Rect::new(g.x, y + 1.0, NAMES_W, rh - 1.0);
        if li == s.active_layer {
            let q = Quad::rect(name_r.x, name_r.y, name_r.w, name_r.h, ACTIVE_ROW);
            // the grid's rounded corner, bottom-left, isn't the row's business: clip square
            put(f, q.clip([g.x, g.y, g.right(), g.bottom()]));
        }
        let ny = name_r.y + name_r.h / 2.0;
        let badge = Rect::new(g.x + NAMES_W - 8.0 - 20.0, ny - 10.0, 20.0, 20.0);
        // the row (a click picks the layer), then the eye on it (a press there is the eye's)
        let lname = format!("strips/layer/{li}");
        hit(s, &lname, name_r);
        let res = act(f, id(&lname), name_r);
        if res.clicked {
            s.active_layer = li;
        }
        if res.context {
            s.strips.menu_layer = li;
            let items = layer_options(s, li);
            open_above(f, "strips/layer-options", &items, p.x, p.y, strip);
        }
        // the eye: hide or show the layer
        let eye = Rect::new(g.x + 6.0, ny - 12.0, 24.0, 24.0);
        let ename = format!("strips/eye/{li}");
        hit(s, &ename, eye);
        let er = act(f, id(&ename), eye);
        if er.hovered {
            put(
                f,
                Quad::rect(eye.x, eye.y, eye.w, eye.h, RAISED).radius(6.0),
            );
        }
        f.icon(
            if layer.visible { EYE } else { EYE_OFF },
            eye.x + 4.0,
            eye.y + 4.0,
            16.0,
            if layer.visible { ON_DARK } else { RULER },
        );
        if er.clicked {
            s.layers[li].visible = !s.layers[li].visible;
        }
        let name_x = eye.right() + 6.0;
        let mut nl = text(
            f,
            &layer.name,
            12.0,
            600,
            if layer.visible { ON_DARK } else { RULER },
        );
        if nl.width > badge.x - 6.0 - name_x {
            nl = text(f, &ellipsize(&layer.name, 12), 12.0, 600, ON_DARK);
        }
        text_at(f, &nl, name_x, ny);
        put(
            f,
            Quad::rect(badge.x, badge.y, badge.w, badge.h, RAISED).radius(6.0),
        );
        // (an adjustment layer has no drawings: A)
        let k = if layer.adjust { 'A' } else { layer.kind };
        let bl = text(f, &k.to_string(), 11.0, 700, ON_DARK);
        text_at(f, &bl, badge.x + (20.0 - bl.width) / 2.0, ny);

        // the picked frames (Shift+click), under the cels
        if let Some((rl, r)) = s.strips.range
            && rl == li
        {
            let r = r.clean();
            let rx = left + r.from as f32 * cw;
            put(
                f,
                Quad::rect(rx, ny - 13.0, r.len() as f32 * cw, 26.0, alpha(CORAL, 0.22))
                    .radius(6.0)
                    .border(1.5, alpha(CORAL, 0.9))
                    .clip(clip),
            );
        }

        // the cels
        let numbers = s
            .sheet
            .tracks
            .get(li)
            .map(|t| t.drawing_numbers())
            .unwrap_or_default();
        let cel_spans: Vec<(u32, u32, Mark, u32, String)> = spans(s, li)
            .into_iter()
            .map(|(a, h, m, d)| {
                let label = match (layer.kind, numbers.get(&d).copied()) {
                    ('S', _) => "Static".to_string(),
                    (_, Some(n)) => n.to_string(),
                    _ => String::new(),
                };
                (a, h, m, d, label)
            })
            .collect();
        for (n, (start, hold, mark, drawing, label)) in cel_spans.into_iter().enumerate() {
            let blank = drawing == 0 && layer.kind != 'S';
            let cx = left + start as f32 * cw + 1.0;
            let w = hold as f32 * cw - 2.0;
            if cx + w < fx || cx > g.right() {
                continue;
            }
            let cr = Rect::new(cx, ny - 11.0, w, 22.0);
            let cname = format!("strips/cel/{li}/{n}");
            hit(s, &cname, cr);
            let visible = Rect::new(
                cr.x.max(fx),
                cr.y,
                (cr.right().min(g.right()) - cr.x.max(fx)).max(0.0),
                cr.h,
            );
            let res = act(f, id(&cname), visible);
            let picked = li == s.active_layer && (start..start + hold).contains(&s.frame);
            let shown = match s.strips.show {
                1 => matches!(mark, Mark::Key | Mark::Breakdown),
                2 => mark == Mark::Key,
                _ => true,
            } || layer.kind == 'S';
            let mut fill = if blank {
                alpha(CEL, 0.0)
            } else if picked {
                CEL_PICKED
            } else {
                CEL
            };
            if res.hovered {
                fill = mix(fill, ON_DARK, 0.08);
            }
            let (bw, bc) = if mark == Mark::Key {
                (2.0, SUN)
            } else {
                (1.0, CEL_LINE)
            };
            // (the cel being moved: faint where it was, its lifted copy follows the pointer)
            let in_block = |d: &CelDrag| {
                d.cel == n
                    || (!s.strips.group_hold0.is_empty()
                        && s.strips.group_hold0.iter().any(|&(i, _)| i == n))
            };
            let lifted = s
                .strips
                .cel_drag
                .is_some_and(|d| !d.hold && d.by != 0 && d.layer == li && in_block(&d));
            let a = if lifted {
                0.3
            } else if shown {
                1.0
            } else {
                0.35
            };
            put(
                f,
                Quad::rect(cr.x, cr.y, cr.w, cr.h, alpha(fill, fill[3] * a))
                    .radius(5.0)
                    .border(bw, alpha(bc, a))
                    .clip(clip),
            );
            // picked with others (Ctrl+click): a blue outline
            if picked_cels(s, li).contains(&n) {
                put(
                    f,
                    Quad::rect(cr.x - 1.0, cr.y - 1.0, cr.w + 2.0, cr.h + 2.0, [0.0; 4])
                        .radius(6.0)
                        .border(2.0, PICK)
                        .clip(clip),
                );
            }
            // the number stays in sight while the cel is scrolled half out
            let ll = text(f, &label, 11.0, 700, alpha(ON_DARK, a));
            let badge = match mark {
                Mark::Key => "K",
                Mark::Breakdown => "B",
                Mark::InBetween => "•",
                Mark::None => "",
            };
            let bl = (!badge.is_empty()).then(|| text(f, badge, 9.0, 700, alpha(SUN, a)));
            let need = ll.width + bl.as_ref().map_or(0.0, |b| 4.0 + b.width);
            let tx = visible.x + 4.0;
            if visible.w >= need + 8.0 {
                text_at(f, &ll, tx, ny);
                if let Some(b) = &bl {
                    text_at(f, b, tx + ll.width + 4.0, ny + 0.5);
                }
            } else if visible.w >= ll.width + 8.0 {
                text_at(f, &ll, tx, ny);
            }
            // a press on a cel (not a static layer's) starts a drag: by its right edge its
            // hold, elsewhere its place
            if res.held
                && f.pointer().pressed
                && layer.kind == 'C'
                && !f.mods().shift
                && f.mods().ctrl
                && !blank
            {
                // Ctrl+click: picked with the others (or not); once, in the input's pass
                if !DRAW.get() {
                    toggle_pick(s, li, n);
                }
            } else if res.held && f.pointer().pressed && layer.kind == 'C' && !f.mods().shift {
                let hold_edge = f.pointer().x >= cr.right() - edge_of(cr.w);
                // a picked one takes the others with it; another one: the picks end
                let group = picked_cels(s, li);
                if !group.contains(&n) {
                    s.strips.picks = None;
                }
                let t = &s.sheet.tracks[li];
                s.strips.group_hold0 = if group.contains(&n) {
                    group
                        .iter()
                        .filter_map(|&i| t.cels.get(i).map(|c| (i, c.hold)))
                        .collect()
                } else {
                    Vec::new()
                };
                s.strips.cel_drag = Some(CelDrag {
                    layer: li,
                    cel: n,
                    hold: hold_edge && !blank,
                    x0: f.pointer().x,
                    hold0: hold,
                    by: 0,
                });
            }
            // (its right edge, a grip: always a faint band, as the current app's; the pointer
            // near it brightens it and shows the left-right arrows)
            let edge = edge_of(cr.w);
            if !blank && layer.kind == 'C' && edge >= 2.0 {
                let near = res.hovered && f.pointer().x >= cr.right() - edge;
                let dragging = s
                    .strips
                    .cel_drag
                    .is_some_and(|d| d.hold && d.layer == li && d.cel == n);
                put(
                    f,
                    Quad::rect(cr.right() - edge, cr.y, edge, cr.h, [0.0, 0.0, 0.0, 0.18])
                        .radius(5.0)
                        .clip(clip),
                );
                put(
                    f,
                    Quad::rect(
                        cr.right() - (edge / 2.0 + 0.5).max(1.5),
                        cr.y + 5.0,
                        2.0,
                        cr.h - 10.0,
                        alpha(ON_DARK, if near || dragging { 0.8 } else { 0.25 }),
                    )
                    .radius(1.0)
                    .clip(clip),
                );
                if near || dragging {
                    f.want_resize_cursor();
                }
            }
            // (a drag that moved isn't a click)
            let dragged = s.strips.cel_drag.is_some_and(|d| d.by != 0);
            if res.clicked && !dragged && !f.mods().ctrl {
                // the frame under the pointer, in this cel
                let at = start
                    + (((f.pointer().x - cr.x) / cw).floor().max(0.0) as u32)
                        .min(hold.saturating_sub(1));
                if f.mods().shift {
                    // from the range's start (or the playhead) to here
                    let from = match s.strips.range {
                        Some((l, r)) if l == li => r.from,
                        _ => s.frame,
                    };
                    s.strips.range = Some((li, frames::FrameRange { from, to: at }));
                    s.active_layer = li;
                } else {
                    s.strips.range = None;
                    s.active_layer = li;
                    go_to(s, start.min(s.frames.saturating_sub(1)));
                }
            }
            if res.context {
                // a right-click outside the picked frames is about that cel alone
                if s.strips.range.is_some_and(|(l, r)| {
                    l != li || !(start..start + hold).any(|fr| r.contains(fr))
                }) {
                    s.strips.range = None;
                }
                s.active_layer = li;
                s.strips.menu_layer = li;
                s.strips.menu_drawing = n;
                let items = frame_menu(s, li, n);
                open_above(f, "strips/frame", &items, p.x, p.y, strip);
            }
        }
        // cels being moved (one, or a picked block): where they'll land (a slot outlined, a
        // bar at its start) and lifted copies under the pointer, so the drag shows as it goes
        if let Some(d) = s.strips.cel_drag
            && !d.hold
            && d.by != 0
            && d.layer == li
            && let Some(t) = s.sheet.tracks.get(li)
            && d.cel < t.cels.len()
        {
            let group: Vec<usize> = s.strips.group_hold0.iter().map(|&(i, _)| i).collect();
            let block = if group.is_empty() { vec![d.cel] } else { group };
            let to = t.drop_place_of(&block, d.by);
            // (where the block starts once moved: the others' holds before its place)
            let land: u32 = t
                .cels
                .iter()
                .enumerate()
                .filter(|(i, _)| !block.contains(i))
                .take(to)
                .map(|(_, c)| c.hold)
                .sum();
            let total: u32 = block
                .iter()
                .filter_map(|&i| t.cels.get(i))
                .map(|c| c.hold)
                .sum();
            let lx = left + land as f32 * cw + 1.0;
            put(
                f,
                Quad::rect(
                    lx,
                    ny - 11.0,
                    total as f32 * cw - 2.0,
                    22.0,
                    alpha(SUN, 0.12),
                )
                .radius(5.0)
                .border(1.5, alpha(SUN, 0.85))
                .clip(clip),
            );
            put(
                f,
                Quad::rect(lx - 2.5, ny - 15.0, 3.0, 30.0, SUN)
                    .radius(1.5)
                    .clip(clip),
            );
            let numbers = t.drawing_numbers();
            for &i in &block {
                let Some(c) = t.cels.get(i) else { continue };
                let w = c.hold as f32 * cw - 2.0;
                let gx = left + (t.start_of(i) as i64 + d.by) as f32 * cw + 1.0;
                let gy = ny - 13.0;
                put(
                    f,
                    Quad::rect(gx + 1.0, gy + 4.0, w, 22.0, [0.0, 0.0, 0.0, 0.35])
                        .radius(6.0)
                        .clip(clip),
                );
                put(
                    f,
                    Quad::rect(gx, gy, w, 22.0, alpha(CEL_PICKED, 0.95))
                        .radius(5.0)
                        .border(2.0, ON_DARK)
                        .clip(clip),
                );
                if let Some(n) = numbers.get(&c.drawing) {
                    let ll = text(f, &n.to_string(), 11.0, 700, ON_DARK);
                    if w >= ll.width + 8.0 {
                        text_at(f, &ll, gx + 4.0, gy + 11.0);
                    }
                }
            }
        }
    }
    // a cel being dragged: its hold follows the pointer; its place is dropped on letting go
    if let Some(mut d) = s.strips.cel_drag {
        let p = f.pointer();
        let by = ((p.x - d.x0) / cw).round() as i64;
        if by != d.by {
            d.by = by;
            if d.hold && !s.strips.group_hold0.is_empty() {
                // every picked cel, by as much
                let pairs: Vec<String> = s
                    .strips
                    .group_hold0
                    .iter()
                    .map(|&(i, h0)| {
                        format!(
                            "{i}:{}",
                            (h0 as i64 + by).clamp(1, frames::Track::HOLD_MAX as i64)
                        )
                    })
                    .collect();
                s.active_layer = d.layer;
                s.actions.push(Action::Other(format!(
                    "{}{}",
                    ops::SET_HOLDS,
                    pairs.join(" ")
                )));
            } else if d.hold {
                let h = (d.hold0 as i64 + by).clamp(1, frames::Track::HOLD_MAX as i64);
                s.active_layer = d.layer;
                s.actions
                    .push(Action::Other(format!("{}{} {h}", ops::SET_HOLD, d.cel)));
            }
            s.strips.cel_drag = Some(d);
        }
        if !p.down {
            s.strips.cel_drag = None;
            let group: Vec<usize> = s.strips.group_hold0.iter().map(|&(i, _)| i).collect();
            if !d.hold
                && d.by != 0
                && !group.is_empty()
                && let Some(t) = s.sheet.tracks.get(d.layer)
            {
                // the picked block together; still picked where it lands
                let to = t.drop_place_of(&group, d.by);
                let list: Vec<String> = group.iter().map(|i| i.to_string()).collect();
                s.active_layer = d.layer;
                s.actions.push(Action::Other(format!(
                    "{}{to} {}",
                    ops::MOVE_CELS,
                    list.join(" ")
                )));
                let mut after = t.clone();
                let now = after.move_cels(&group, to);
                s.strips.picks =
                    Some((d.layer, now, after.cels.iter().map(|c| c.drawing).collect()));
            } else if !d.hold
                && d.by != 0
                && let Some(t) = s.sheet.tracks.get(d.layer)
                && d.cel < t.cels.len()
            {
                let to = t.drop_place(d.cel, d.by);
                if to != d.cel {
                    s.active_layer = d.layer;
                    s.actions
                        .push(Action::Other(format!("{}{} {to}", ops::MOVE_CEL, d.cel)));
                }
            }
            s.strips.group_hold0.clear();
        }
    }

    // the sound: a row a clip
    let y = sound_rows(
        f,
        s,
        Rect::new(g.x, g.y - oy, g.w, g.h),
        rh,
        left,
        clip,
        (fx, cw),
    );
    REACH.set(None);
    f.clip_from(rows_from, body);
    if max_y > 0.0 {
        // the bar: how far down the rows are
        let bar_h = (body.h * body.h / (body.h + max_y)).max(16.0);
        let by = body.y + (body.h - bar_h) * oy / max_y;
        put(
            f,
            Quad::rect(fx - 5.0, by, 3.0, bar_h, alpha(ON_DARK, 0.3)).radius(1.5),
        );
    }
    // the playhead, over the ruler and every row
    let ph = left + s.frame as f32 * cw;
    let bottom = (y + rh).min(g.bottom());
    put(
        f,
        Quad::rect(ph, g.y, cw, bottom - g.y, alpha(CORAL, 0.28)).clip(clip),
    );
    // the names' column and the frames, apart
    put(f, Quad::rect(fx, g.y, 1.0, bottom - g.y, GRID_LINE));

    // the menus
    if let Some(p) = show_menu(
        f,
        "strips/layer-options",
        &layer_options(s, s.strips.menu_layer),
    ) {
        layer_option_picked(s, s.strips.menu_layer, &p);
    }
    let items = frame_menu(s, s.strips.menu_layer, s.strips.menu_drawing);
    if let Some(p) = show_menu(f, "strips/frame", &items) {
        // about the cel right-clicked: its layer and first frame
        if let Some((a, ..)) = spans(s, s.strips.menu_layer).get(s.strips.menu_drawing) {
            s.active_layer = s.strips.menu_layer;
            go_to(s, *a);
        }
        // (on a picked cel: Hold longer and shorter hold every picked one)
        let by = match p.as_str() {
            ops::HOLD_LONGER => 1,
            ops::HOLD_SHORTER => -1,
            _ => 0,
        };
        let on_pick = picked_cels(s, s.strips.menu_layer).contains(&s.strips.menu_drawing);
        if by == 0 || !on_pick || !hold_picked(s, by) {
            s.actions.push(Action::Other(p));
        }
    }
    let items = ruler_menu(s, s.strips.menu_frame);
    if let Some(p) = show_menu(f, "strips/ruler-menu", &items) {
        if p == ops::MARKERS {
            let at = f.pointer();
            open_above(
                f,
                "strips/markers-menu",
                &markers_menu(s),
                at.x,
                at.y,
                strip,
            );
        } else {
            go_to(s, s.strips.menu_frame);
            s.actions.push(Action::Other(p));
        }
    }
    let items = markers_menu(s);
    if let Some(p) = show_menu(f, "strips/markers-menu", &items) {
        let list = frames::cut_markers(s);
        if let Some(i) = items[1..]
            .iter()
            .position(|m| matches!(m, M::Item(t, _) if *t == p))
            && let Some((fr, _)) = list.get(i)
        {
            go_to(s, *fr);
        }
    }
}

/// A speaker, and one struck through (a clip muted).
const SPEAKER: &str = "M4 9h4l5-4v14l-5-4H4Z M16 9a4 4 0 0 1 0 6 M18.5 6.5a8 8 0 0 1 0 11";
const SPEAKER_OFF: &str = "M4 9h4l5-4v14l-5-4H4Z M16 9l5 6 M21 9l-5 6";
/// A sound clip's colours: the clip, its waveform.
const WAVEFORM: [f32; 4] = hex(0x9FD3B6);
const CLIP_FILL: [f32; 4] = hex(0x2C4A3B);

/// The sound's rows under the layers: a clip each (its name, mute and remove; the clip
/// along the frames with its waveform, dragged to move it along the scene). Returns the
/// last row's top.
fn sound_rows(
    f: &mut Frame,
    s: &mut State,
    g: Rect,
    rh: f32,
    left: f32,
    clip: [f32; 4],
    (fx, cw): (f32, f32),
) -> f32 {
    let top = g.y + RULER_H + s.layers.len() as f32 * rh;
    if s.sound.clips.is_empty() {
        put(f, Quad::rect(g.x, top, g.w, 1.0, GRID_LINE));
        let sy = top + 1.0 + (rh - 1.0) / 2.0;
        icon(f, WAVE, g.x + 8.0, sy - 7.0, 14.0, RULER);
        let dl = text(f, "No sound", 12.0, 600, RULER);
        text_at(f, &dl, g.x + 8.0 + 14.0 + 6.0, sy);
        return top;
    }
    let p = f.pointer();
    let mut y = top;
    let mut remove = None;
    for i in 0..s.sound.clips.len() {
        y = top + i as f32 * rh;
        put(f, Quad::rect(g.x, y, g.w, 1.0, GRID_LINE));
        let sy = y + 1.0 + (rh - 1.0) / 2.0;
        let c = s.sound.clips[i].clone();
        let heard = !c.muted && c.failed.is_none();
        // mute
        let mr = Rect::new(g.x + 6.0, sy - 12.0, 24.0, 24.0);
        let mname = format!("strips/sound-mute/{i}");
        hit(s, &mname, mr);
        let res = act(f, id(&mname), mr);
        if res.hovered {
            put(f, Quad::rect(mr.x, mr.y, mr.w, mr.h, RAISED).radius(6.0));
            let tip = if c.muted {
                "Muted: click to hear it"
            } else {
                "Click to mute"
            };
            tooltip(f, id(&mname), tip, mr);
        }
        f.icon(
            if c.muted { SPEAKER_OFF } else { SPEAKER },
            mr.x + 4.0,
            mr.y + 4.0,
            16.0,
            if heard { ON_DARK } else { RULER },
        );
        if res.clicked {
            s.sound.clips[i].muted = !c.muted;
        }
        // remove
        let xr = Rect::new(g.x + NAMES_W - 8.0 - 20.0, sy - 10.0, 20.0, 20.0);
        let xname = format!("strips/sound-remove/{i}");
        hit(s, &xname, xr);
        let res = act(f, id(&xname), xr);
        if res.hovered {
            put(f, Quad::rect(xr.x, xr.y, xr.w, xr.h, RAISED).radius(6.0));
            tooltip(f, id(&xname), "Take this sound out", xr);
        }
        f.icon(CLEAR, xr.x + 3.0, xr.y + 3.0, 14.0, RULER);
        if res.clicked {
            remove = Some(i);
        }
        // lip-sync this sound (the current app's)
        let lr = Rect::new(xr.x - 4.0 - 20.0, sy - 10.0, 20.0, 20.0);
        let lname = format!("strips/sound-lipsync/{i}");
        hit(s, &lname, lr);
        let res = act(f, id(&lname), lr);
        if res.hovered {
            put(f, Quad::rect(lr.x, lr.y, lr.w, lr.h, RAISED).radius(6.0));
            tooltip(f, id(&lname), "Lip-sync: mouths from this sound", lr);
        }
        f.icon(MOUTH, lr.x + 3.0, lr.y + 3.0, 14.0, RULER);
        if res.clicked && c.failed.is_none() {
            s.actions.push(Action::Other(format!("Lip-sync: open {i}")));
        }
        // the name
        let nx = mr.right() + 6.0;
        let room = lr.x - 6.0 - nx;
        let label = match &c.failed {
            Some(_) => format!("{} (can't play)", c.name),
            None => c.name.clone(),
        };
        let mut nl = text(f, &label, 12.0, 600, if heard { ON_DARK } else { RULER });
        let mut n = label.chars().count();
        while nl.width > room && n > 4 {
            n -= 2;
            nl = text(f, &ellipsize(&label, n), 12.0, 600, RULER);
        }
        text_at(f, &nl, nx, sy);
        // the clip along the frames
        let at = (c.start - s.sound.cut_start) as f32;
        let cx = left + at * cw;
        let w = c.frames as f32 * cw;
        if c.frames == 0 || cx + w < fx || cx > g.right() {
            continue;
        }
        let cr = Rect::new(cx, sy - 11.0, w, 22.0);
        let visible = Rect::new(
            cr.x.max(fx),
            cr.y,
            (cr.right().min(g.right()) - cr.x.max(fx)).max(0.0),
            cr.h,
        );
        let cname = format!("strips/sound/{i}");
        hit(s, &cname, visible);
        let res = act(f, id(&cname), visible);
        let dragging = s.strips.sound_drag.is_some_and(|d| d.0 == i);
        let a = if heard { 1.0 } else { 0.45 };
        let fill = if c.peaks.is_empty() { SOUND } else { CLIP_FILL };
        let mut q = Quad::rect(cr.x, cr.y, cr.w, cr.h, alpha(fill, a))
            .radius(5.0)
            .clip(clip);
        if dragging {
            q = q.border(2.0, WAVEFORM);
        }
        put(f, q);
        // the waveform: the loudest point of each frame, a bar each
        if !c.peaks.is_empty() {
            let first = ((fx - cx) / cw).floor().max(0.0) as usize;
            let last = (((g.right() - cx) / cw).ceil().max(0.0) as usize).min(c.peaks.len());
            for k in first..last {
                let v = c.peaks[k];
                if v < 0.004 {
                    continue;
                }
                let bh = (v * (cr.h - 4.0)).max(1.0);
                put(
                    f,
                    Quad::rect(
                        cx + k as f32 * cw + 1.0,
                        sy - bh / 2.0,
                        (cw - 2.0).max(1.0),
                        bh,
                        alpha(WAVEFORM, a),
                    )
                    .clip(clip),
                );
            }
        }
        if res.hovered && s.strips.sound_drag.is_none() {
            tooltip(
                f,
                id(&cname),
                &format!(
                    "{}: from scene frame {} · drag to move it",
                    c.name,
                    c.start + 1
                ),
                visible,
            );
        }
        // dragging moves it along the scene, a frame at a time
        if !drawing() {
            if res.held && p.pressed {
                s.strips.sound_drag = Some((i, p.x, c.start));
            }
            if let Some((k, x0, start0)) = s.strips.sound_drag
                && k == i
            {
                if res.held {
                    let to = start0 + ((p.x - x0) / cw).round() as i64;
                    s.sound.clips[i].start = to;
                } else {
                    s.strips.sound_drag = None;
                }
            }
        }
    }
    if let Some(i) = remove
        && !drawing()
    {
        s.sound.clips.remove(i);
        s.strips.sound_drag = None;
    }
    y
}

fn ruler_menu(s: &State, frame: u32) -> Vec<M> {
    let range = match s.sheet.loop_range {
        Some((a, b)) => format!("Frames {}–{} ×", a + 1, b + 1),
        None => String::new(),
    };
    let marked = frames::cut_markers(s).iter().any(|(f, _)| *f == frame);
    let mut v = vec![
        M::Head(format!("Frame {}", frame + 1)),
        item(ops::LOOP_FROM, "Alt+I"),
        item(ops::LOOP_TO, "Alt+O"),
        item(ops::CLEAR_LOOP, &range),
        M::Sep,
        item(
            if marked { ops::MARKER_OFF } else { ops::MARKER },
            "Shift+M",
        ),
    ];
    if !frames::cut_markers(s).is_empty() {
        v.push(item(ops::MARKERS, ""));
    }
    // sound from a file, starting here
    v.push(M::Sep);
    v.push(item(crate::shell::engine::files::ADD_SOUND, ""));
    // the light table
    v.push(M::Sep);
    let pins = frames::light_table(s);
    v.push(item(
        if pins.contains(&frame) {
            ops::UNPIN
        } else {
            ops::PIN
        },
        "",
    ));
    if !pins.is_empty() {
        v.push(item(ops::UNPIN_ALL, &pins.len().to_string()));
    }
    v
}

/// This cut's markers, to go to one: "Frame n" (and its label) each.
fn markers_menu(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Markers".into())];
    for (f, label) in frames::cut_markers(s) {
        let t = if label.is_empty() {
            format!("Frame {}", f + 1)
        } else {
            format!("Frame {} · {label}", f + 1)
        };
        v.push(item(&t, ""));
    }
    v
}

fn frame_menu(s: &State, layer: usize, drawing: usize) -> Vec<M> {
    let name = s.layers.get(layer).map_or("", |l| l.name.as_str());
    let head = match spans(s, layer).get(drawing) {
        Some((a, h, _, d)) if s.layers.get(layer).is_some_and(|l| l.kind == 'C') => {
            match drawing_number(s, layer, *d) {
                Some(n) => format!("Drawing {n} · {name} · frames {}–{}", a + 1, a + h),
                None => format!("Blank · {name} · frames {}–{}", a + 1, a + h),
            }
        }
        _ => format!("Static · {name}"),
    };
    // with frames picked (Shift+click) on this layer, the frame tools work on them
    let head = match s.strips.range {
        Some((l, r)) if l == layer => {
            let r = r.clean();
            format!("Frames {}–{} · {name}", r.from + 1, r.to + 1)
        }
        _ => head,
    };
    vec![
        M::Head(head),
        item(ops::REMOVE_DRAWING, "⌫"),
        item(ops::HOLD_LONGER, "+1"),
        item(ops::HOLD_SHORTER, "−1"),
        M::Sep,
        item(ops::COPY_FRAMES, "Alt+C"),
        item(ops::PASTE_FRAMES, "Alt+V"),
        item(ops::DUPLICATE_FRAMES, "Shift+D"),
        item(ops::REVERSE, ""),
        item(ops::CYCLE[0], ""),
        item(ops::CYCLE[1], ""),
        item(ops::CYCLE[2], ""),
        item(ops::CYCLE_BACK, ""),
        item(ops::BOIL, ""),
    ]
}

pub(crate) fn ellipsize(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// A dark dropdown button: an optional icon, optional text, then ▾. Returns its width
/// (measuring only, when `at` is None) and its response.
fn dropdown(
    f: &mut Frame,
    name: &str,
    at: Option<(f32, f32)>,
    glyph: Option<(&str, f32)>,
    label: Option<&str>,
    bg: [f32; 4],
    fg: [f32; 4],
) -> (f32, Response, Rect) {
    let laid = label.map(|t| text(f, t, 12.0, 600, fg));
    let w = 8.0
        + glyph.map_or(0.0, |(_, sz)| sz + 4.0)
        + laid.as_ref().map_or(0.0, |l| l.width + 4.0)
        + 10.0
        + 8.0;
    let Some((x, cy)) = at else {
        return (w, Response::default(), Rect::default());
    };
    let r = Rect::new(x, cy - 15.0, w, 30.0);
    let res = pad(f, name, r, bg, 9.0);
    let mut ix = x + 8.0;
    if let Some((path, sz)) = glyph {
        if path == ONION_A {
            onion_icon(f, ix, cy, sz, fg);
        } else {
            icon(f, path, ix, cy - sz / 2.0, sz, fg);
        }
        ix += sz + 4.0;
    }
    if let Some(l) = &laid {
        text_at(f, l, ix, cy);
        ix += l.width + 4.0;
    }
    icon(f, CHEVRON_DOWN, ix, cy - 5.0, 10.0, fg);
    (w, res, r)
}

fn show_items(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Show in the timeline".into())];
    v.extend(
        SHOW.iter()
            .enumerate()
            .map(|(i, t)| item(t, check(s.strips.show == i))),
    );
    v
}

/// The stage view's menu: the presets, then stages picked one by one (a custom view).
fn stage_items(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Show on the canvas".into())];
    v.extend(
        frames::VIEW_PRESETS
            .iter()
            .map(|(id, n, _)| item(n, check(s.stage_view == *id))),
    );
    // (only the stages the project's layers are in)
    let used: Vec<&(&str, &str)> = frames::STAGE_NAMES
        .iter()
        .filter(|(k, _)| s.stages.values().any(|x| x == k))
        .collect();
    if used.is_empty() {
        return v;
    }
    v.push(M::Sep);
    v.push(M::Head("Or these stages".into()));
    v.extend(used.iter().map(|(k, n)| {
        item(
            &stage_layers(n),
            check(s.stage_view == "custom" && s.view_custom.iter().any(|c| c == k)),
        )
    }));
    // the light table: a stage the view leaves out, faintly under it
    let wanted = frames::view_stages(s);
    let under: Vec<&&(&str, &str)> = used
        .iter()
        .filter(|(k, _)| wanted.as_ref().is_some_and(|w| !w.iter().any(|x| x == k)))
        .collect();
    if under.is_empty() && s.table_stage.is_none() {
        return v;
    }
    v.push(M::Sep);
    v.push(M::Head("Light table under the view".into()));
    v.push(item(TABLE_OFF, check(s.table_stage.is_none())));
    v.extend(under.iter().map(|(k, n)| {
        item(
            &format!("{TABLE_UNDER}{n}"),
            check(s.table_stage.as_deref() == Some(*k)),
        )
    }));
    if s.table_stage.is_some() {
        v.extend(TABLE_OPACITIES.iter().map(|o| {
            item(
                &format!("{TABLE_AT}{}%", (o * 100.0).round()),
                check((s.table_opacity - o).abs() < 0.01),
            )
        }));
        // its lines' colour: non-photo blue, the colour being painted with, or their own
        let blue = Some(frames::NON_PHOTO_BLUE);
        v.push(M::Sep);
        v.push(item(TABLE_BLUE, check(s.table_tint == blue)));
        v.push(item(
            TABLE_PAINTING,
            check(s.table_tint.is_some() && s.table_tint != blue),
        ));
        v.push(item(TABLE_OWN, check(s.table_tint.is_none())));
    }
    v
}

const TABLE_BLUE: &str = "Light table in non-photo blue";
const TABLE_PAINTING: &str = "Light table in the colour you’re painting with";
const TABLE_OWN: &str = "Light table in the drawings’ own colours";

const TABLE_OFF: &str = "No light table";
const TABLE_UNDER: &str = "Under: ";
const TABLE_AT: &str = "Light table at ";
const TABLE_OPACITIES: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

/// A stage in the custom half of the stage menu ("Rough layers").
fn stage_layers(n: &str) -> String {
    match n {
        "Tone lines" => "Tone-line layers".into(),
        n => format!("{n} layers"),
    }
}

/// A stage view picked: a preset, or a stage put in (or out of) the custom view; the
/// active layer moved into the view when it's left out.
fn stage_picked(s: &mut State, p: &str) {
    if p == TABLE_OFF {
        s.table_stage = None;
        return;
    }
    if let Some(n) = p.strip_prefix(TABLE_UNDER) {
        s.table_stage = frames::STAGE_NAMES
            .iter()
            .find(|(_, x)| *x == n)
            .map(|(k, _)| k.to_string());
        return;
    }
    if p == TABLE_BLUE || p == TABLE_PAINTING || p == TABLE_OWN {
        let [r, g, b, _] = s.colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u32);
        s.table_tint = match p {
            TABLE_BLUE => Some(frames::NON_PHOTO_BLUE),
            TABLE_PAINTING => Some((r << 16) | (g << 8) | b),
            _ => None,
        };
        return;
    }
    if let Some(o) = p
        .strip_prefix(TABLE_AT)
        .and_then(|o| o.trim_end_matches('%').parse::<f32>().ok())
    {
        s.table_opacity = (o / 100.0).clamp(0.05, 1.0);
        return;
    }
    if let Some((id, ..)) = frames::VIEW_PRESETS.iter().find(|(_, n, _)| *n == p) {
        s.stage_view = id.to_string();
    } else if let Some((k, _)) = frames::STAGE_NAMES
        .iter()
        .find(|(_, n)| stage_layers(n) == p)
    {
        if s.stage_view != "custom" {
            // (from what the view shows now, as the current app's ticks)
            s.view_custom = frames::view_stages(s)
                .unwrap_or_else(|| ppstudio::STAGES.iter().map(|x| x.to_string()).collect());
            s.stage_view = "custom".into();
        }
        if let Some(i) = s.view_custom.iter().position(|c| c == k) {
            s.view_custom.remove(i);
        } else {
            s.view_custom.push(k.to_string());
        }
    }
    let hidden = frames::view_hidden_layers(s);
    let active = s.sheet.tracks.get(s.active_layer).map(|t| t.layer);
    if active.is_some_and(|a| hidden.contains(&a))
        // (the top paint layer it shows: not an adjustment layer)
        && let Some(i) = (0..s.sheet.tracks.len()).find(|&i| {
            !hidden.contains(&s.sheet.tracks[i].layer) && !s.layers.get(i).is_some_and(|l| l.adjust)
        })
    {
        s.active_layer = i;
    }
}

fn play_items(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Play".into())];
    v.extend(
        PLAY_RANGES
            .iter()
            .enumerate()
            .map(|(i, t)| item(t, check(s.strips.play_range == i))),
    );
    v.push(M::Sep);
    v.extend(
        PLAY_MODES
            .iter()
            .enumerate()
            .map(|(i, t)| item(t, check(s.strips.play_mode == i))),
    );
    v
}

fn fps_items(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Frame rate".into())];
    v.extend(
        FRAME_RATES
            .iter()
            .map(|r| item(&format!("{r} fps"), check(s.fps == *r))),
    );
    v
}

fn show_label(i: usize) -> &'static str {
    match i {
        1 => "Show: K + B",
        2 => "Show: Keys",
        _ => "Show: All",
    }
}

fn playback_bar(f: &mut Frame, b: Rect, strip: Rect, s: &mut State) {
    let cy = b.y + b.h / 2.0;
    let gap = 6.0;
    // measure: the view group, playback in the middle, the zoom at the end
    let onion_w = dropdown(f, "", None, Some((ONION_A, 16.0)), None, SUN, INK).0;
    let show = show_label(s.strips.show);
    let show_w = dropdown(f, "", None, None, Some(show), RAISED, ON_DARK).0;
    let cam_w = dropdown(f, "", None, Some((CAMERA, 16.0)), None, RAISED, ON_DARK).0;
    let stage = format!("Stage: {}", frames::view_name(s));
    let stage_w = dropdown(f, "", None, None, Some(&stage), RAISED, ON_DARK).0;
    let view_w = onion_w + show_w + stage_w + cam_w + 3.0 * gap;
    let loop_w = dropdown(f, "", None, Some((LOOP, 14.0)), None, RAISED, ON_DARK).0;
    let fps = format!("{} fps", s.fps);
    let fps_w = dropdown(f, "", None, None, Some(&fps), RAISED, ON_DARK).0;
    let secs = s.frame as f32 / s.fps.max(1) as f32;
    let now = text(f, &(s.frame + 1).to_string(), 13.0, 700, ON_DARK);
    let rest = text(
        f,
        &format!(" / {} · {:.2} s ·", s.frames, secs),
        13.0,
        500,
        MUTED,
    );
    let counter_w = 8.0 + now.width + rest.width + 8.0;
    let play_w = 30.0 + 40.0 + 30.0 + loop_w + counter_w + fps_w + 5.0 * gap;
    let zoom_w = 26.0 + 120.0 + 26.0 + 2.0 * gap;
    let (vx, px, zx) = three(b.x, b.right(), gap, view_w, play_w, zoom_w);

    // view: onion ▾, Show ▾, the camera ▾ (the light table's pin and Flip come back with
    // the features)
    let mut x = vx;
    let (onion_bg, onion_fg) = if s.onion {
        (SUN, INK)
    } else {
        (RAISED, ON_DARK)
    };
    let (w, res, r) = dropdown(
        f,
        "strips/onion",
        Some((x, cy)),
        Some((ONION_A, 16.0)),
        None,
        onion_bg,
        onion_fg,
    );
    hit(s, "strips/onion", r);
    // a click or a right-click: its settings in a little pop-up (on or off among them)
    onion_button(f, s, res, r);
    x += w + gap;
    let (_, res, r) = dropdown(
        f,
        "strips/show",
        Some((x, cy)),
        None,
        Some(show),
        RAISED,
        ON_DARK,
    );
    hit(s, "strips/show", r);
    menu_button(f, s, "strips/show-menu", res, &show_items(s), r, strip);
    x += show_w + gap;
    // the stage view (the canvas shows these stages' layers; layers with none always show)
    let (stage_bg, stage_fg) = if s.stage_view == "all" {
        (RAISED, ON_DARK)
    } else {
        (hex(0x3D6BFF), WHITE)
    };
    let (_, res, r) = dropdown(
        f,
        "strips/stage",
        Some((x, cy)),
        None,
        Some(&stage),
        stage_bg,
        stage_fg,
    );
    hit(s, "strips/stage", r);
    menu_button(f, s, "strips/stage-menu", res, &stage_items(s), r, strip);
    x += stage_w + gap;
    // the camera: its frame over the canvas on or off; ▾ or a right-click: the cut's camera
    // (the Cut window)
    let shown = s.cuts.show_camera && (s.cuts.open_cut().camera.is_some() || s.cuts.safe_areas);
    let (cam_bg, cam_fg) = if shown {
        (hex(0x3D6BFF), WHITE)
    } else {
        (RAISED, ON_DARK)
    };
    let (_, res, r) = dropdown(
        f,
        "strips/camera",
        Some((x, cy)),
        Some((CAMERA, 16.0)),
        None,
        cam_bg,
        cam_fg,
    );
    hit(s, "strips/camera", r);
    if res.hovered {
        tooltip(
            f,
            id("strips/camera"),
            "Camera: the part of the canvas this cut shows (playback shows only that)",
            r,
        );
    }
    let on_chevron = f.pointer().x >= r.right() - 18.0;
    if (res.clicked && on_chevron) || res.context {
        crate::shell::scenes_ui::open_cut_settings(s);
    } else if res.clicked {
        s.cuts.show_camera = !s.cuts.show_camera;
    }

    // playback: previous, Play, next, play options ▾, the frame counter, fps ▾
    let mut x = px;
    let prev = Rect::new(x, cy - 15.0, 30.0, 30.0);
    hit(s, "strips/previous-frame", prev);
    if icon_pad(
        f,
        "strips/previous-frame",
        prev,
        RAISED,
        PREVIOUS,
        13.0,
        ON_DARK,
    )
    .clicked
    {
        s.actions.push(Action::PreviousFrame);
    }
    x += 30.0 + gap;
    let play = Rect::new(x, cy - 15.0, 40.0, 30.0);
    hit(s, "strips/play", play);
    let play_icon = if s.playing { PAUSE } else { PLAY };
    if icon_pad(f, "strips/play", play, CORAL, play_icon, 13.0, WHITE).clicked {
        s.actions.push(if s.playing {
            Action::Stop
        } else {
            Action::Play
        });
    }
    x += 40.0 + gap;
    let next = Rect::new(x, cy - 15.0, 30.0, 30.0);
    hit(s, "strips/next-frame", next);
    if icon_pad(f, "strips/next-frame", next, RAISED, NEXT, 13.0, ON_DARK).clicked {
        s.actions.push(Action::NextFrame);
    }
    x += 30.0 + gap;
    let (w, res, r) = dropdown(
        f,
        "strips/play-options",
        Some((x, cy)),
        Some((LOOP, 14.0)),
        None,
        RAISED,
        ON_DARK,
    );
    hit(s, "strips/play-options", r);
    menu_button(f, s, "strips/play-menu", res, &play_items(s), r, strip);
    x += w + gap;
    text_at(f, &now, x + 8.0, cy);
    text_at(f, &rest, x + 8.0 + now.width, cy);
    x += counter_w + gap;
    let (_, res, r) = dropdown(
        f,
        "strips/fps",
        Some((x, cy)),
        None,
        Some(&fps),
        RAISED,
        ON_DARK,
    );
    hit(s, "strips/fps", r);
    menu_button(f, s, "strips/fps-menu", res, &fps_items(s), r, strip);

    // the hint, before the zoom (when there's room)
    let hint = text(
        f,
        "Right-click a frame, layer or the ruler for more",
        11.0,
        500,
        MUTED,
    );
    let hx = zx - 2.0 * gap - hint.width;
    if hx >= px + play_w + gap {
        hit(s, "strips/hint", Rect::new(hx, cy - 8.0, hint.width, 16.0));
        text_at(f, &hint, hx, cy);
    }

    // the zoom: narrower, the slider, wider
    let mut x = zx;
    let small = Rect::new(x, cy - 13.0, 26.0, 26.0);
    hit(s, "strips/zoom-out", small);
    let res = pad(f, "strips/zoom-out", small, alpha(RAISED, 0.0), 8.0);
    icon_in(f, MOUNTAIN, small, 12.0, MUTED);
    if res.clicked {
        s.frame_width = (s.frame_width - ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX);
    }
    x += 26.0 + gap;
    let slider = Rect::new(x, cy - 13.0, 120.0, 26.0);
    hit(s, "strips/zoom", slider);
    zoom_slider(f, slider, &mut s.frame_width);
    x += 120.0 + gap;
    let big = Rect::new(x, cy - 13.0, 26.0, 26.0);
    hit(s, "strips/zoom-in", big);
    let res = pad(f, "strips/zoom-in", big, alpha(RAISED, 0.0), 8.0);
    icon_in(f, MOUNTAIN, big, 22.0, MUTED);
    if res.clicked {
        s.frame_width = (s.frame_width + ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX);
    }

    // the menus
    onion_popup(f, s);
    if let Some(p) = show_menu(f, "strips/show-menu", &show_items(s)) {
        s.strips.show = SHOW.iter().position(|t| *t == p).unwrap_or(0);
    }
    if let Some(p) = show_menu(f, "strips/stage-menu", &stage_items(s)) {
        stage_picked(s, &p);
    }
    if let Some(p) = show_menu(f, "strips/play-menu", &play_items(s)) {
        if let Some(i) = PLAY_RANGES.iter().position(|t| *t == p) {
            s.strips.play_range = i;
        }
        if let Some(i) = PLAY_MODES.iter().position(|t| *t == p) {
            s.strips.play_mode = i;
        }
    }
    if let Some(p) = show_menu(f, "strips/fps-menu", &fps_items(s))
        && let Some(rate) = p.strip_suffix(" fps").and_then(|v| v.parse().ok())
    {
        s.fps = rate;
    }
}

/// The timeline's zoom: a light knob on a dark track (as the design's range input).
fn zoom_slider(f: &mut Frame, r: Rect, value: &mut f32) {
    let res = act(f, id("strips/zoom"), r);
    let inner = Rect::new(r.x + 7.0, r.y, r.w - 14.0, r.h);
    if res.held {
        let u = ((f.pointer().x - inner.x) / inner.w).clamp(0.0, 1.0);
        *value = (ZOOM_MIN + u * (ZOOM_MAX - ZOOM_MIN)).round();
    }
    let u = ((*value - ZOOM_MIN) / (ZOOM_MAX - ZOOM_MIN)).clamp(0.0, 1.0);
    let cy = r.y + r.h / 2.0;
    put(
        f,
        Quad::rect(inner.x, cy - 2.0, inner.w, 4.0, TRACK).radius(2.0),
    );
    put(
        f,
        Quad::rect(inner.x, cy - 2.0, inner.w * u, 4.0, ON_DARK).radius(2.0),
    );
    let k = if res.held || res.hovered { 16.0 } else { 14.0 };
    let kx = inner.x + inner.w * u;
    put(
        f,
        Quad::rect(kx - k / 2.0, cy - k / 2.0, k, k, ON_DARK).radius(k / 2.0),
    );
}

// ---- Draw: the frame strip ----

fn frame_strip(f: &mut Frame, r: Rect, s: &mut State) {
    let cy = r.y + r.h / 2.0;
    let gap = 8.0;
    let (x0, x1) = (r.x + 12.0, r.right() - 12.0);
    let layer = s
        .layers
        .get(s.active_layer)
        .map_or(String::new(), |l| l.name.clone());
    let ll = text(f, &layer, 13.0, 600, ON_DARK);
    let layer_w = 12.0 + 16.0 + 8.0 + ll.width + 12.0;
    let left_w = layer_w + gap + 40.0;
    let n = s.drawings as usize;
    let cells_w = n as f32 * 44.0 + n.saturating_sub(1) as f32 * 4.0;
    let mid_w = 36.0 + gap + cells_w + gap + 36.0;
    let ds = layer_drawings(s);
    // where the current drawing shows (its first exposure)
    let span = ds.get(s.drawing as usize).and_then(|d| {
        spans(s, s.active_layer)
            .into_iter()
            .find(|c| c.3 == *d)
            .map(|(a, h, ..)| (a + 1, a + h))
    });
    let here = text(f, &format!("Drawing {}", s.drawing + 1), 13.0, 700, ON_DARK);
    let frames_l = span.map(|(a, b)| text(f, &format!(" · frames {a}–{b}"), 13.0, 500, MUTED));
    let new_l = text(f, "New", 13.0, 600, WHITE);
    let new_w = 12.0 + 16.0 + 6.0 + new_l.width + 12.0;
    let info_w = here.width + frames_l.as_ref().map_or(0.0, |l| l.width);
    let right_w = info_w + gap + new_w;
    let (lx, mx, rx) = three(x0, x1, gap, left_w, mid_w, right_w);

    // the layer: a click picks another, a right-click opens its options
    let lr = Rect::new(lx, cy - 18.0, layer_w, 36.0);
    hit(s, "strips/layer", lr);
    let res = pad(f, "strips/layer", lr, RAISED, 10.0);
    icon(f, LAYERS, lr.x + 12.0, cy - 8.0, 16.0, ON_DARK);
    text_at(f, &ll, lr.x + 12.0 + 16.0 + 8.0, cy);
    let pick_items = layer_pick(s);
    menu_button(f, s, "strips/layer-pick", res, &pick_items, lr, r);
    if res.context {
        s.strips.menu_layer = s.active_layer;
        let items = layer_options(s, s.active_layer);
        open_above(f, "strips/layer-options", &items, lr.x, lr.y, r);
    }
    // onion skin
    let or = Rect::new(lx + layer_w + gap, cy - 18.0, 40.0, 36.0);
    hit(s, "strips/onion", or);
    let (bg, fg) = if s.onion {
        (SUN, INK)
    } else {
        (RAISED, ON_DARK)
    };
    let res = pad(f, "strips/onion", or, bg, 10.0);
    onion_icon(f, or.x + 12.0, cy, 16.0, fg);
    onion_button(f, s, res, or);

    // previous, the drawings in this cut, next
    let mut x = mx;
    let pr = Rect::new(x, cy - 18.0, 36.0, 36.0);
    hit(s, "strips/previous-drawing", pr);
    if icon_pad(
        f,
        "strips/previous-drawing",
        pr,
        RAISED,
        PREVIOUS,
        14.0,
        ON_DARK,
    )
    .clicked
    {
        s.actions.push(Action::PreviousDrawing);
    }
    x += 36.0 + gap;
    for i in 0..n {
        let c = Rect::new(x, cy - 18.0, 44.0, 36.0);
        let name = format!("strips/drawing/{i}");
        hit(s, &name, c);
        let res = act(f, id(&name), c);
        let current = i == s.drawing as usize;
        let fill = if res.hovered && !current {
            mix(ON_DARK, INK, 0.08)
        } else {
            ON_DARK
        };
        put(f, Quad::rect(c.x, c.y, c.w, c.h, fill).radius(8.0));
        let d = ds.get(i).copied().unwrap_or(0);
        thumb(f, s.sheet.thumbs.get(&d), d, c.inset(3.0), 6.0);
        if current {
            put(
                f,
                Quad::rect(c.x, c.y, c.w, c.h, alpha(CORAL, 0.0))
                    .radius(8.0)
                    .border(3.0, CORAL),
            );
        }
        let nl = text(f, &(i + 1).to_string(), 9.0, 700, INK);
        put(
            f,
            Quad::rect(
                c.x + 3.0,
                c.bottom() - 3.0 - 12.0,
                nl.width + 6.0,
                12.0,
                alpha(ON_DARK, 0.85),
            )
            .radius(4.0),
        );
        text_at(f, &nl, c.x + 6.0, c.bottom() - 9.0);
        if res.clicked && !current {
            s.drawing = i as u32;
            if let Some(fr) = first_frame(s, d) {
                go_to(s, fr);
            }
        }
        // a right-click: its menu (Delete frame)
        if res.context && d != 0 {
            s.strips.menu_strip_drawing = d;
            let items = drawing_menu(i);
            open_above(f, "strips/drawing-menu", &items, c.x, c.y, r);
        }
        x += 44.0 + 4.0;
    }
    x += gap - 4.0;
    let nr = Rect::new(x, cy - 18.0, 36.0, 36.0);
    hit(s, "strips/next-drawing", nr);
    if icon_pad(f, "strips/next-drawing", nr, RAISED, NEXT, 14.0, ON_DARK).clicked {
        s.actions.push(Action::NextDrawing);
    }

    // where you are, and New
    text_at(f, &here, rx, cy);
    if let Some(l) = &frames_l {
        text_at(f, l, rx + here.width, cy);
    }
    let new = Rect::new(rx + info_w + gap, cy - 18.0, new_w, 36.0);
    hit(s, "strips/new-drawing", new);
    let res = pad(f, "strips/new-drawing", new, CORAL, 10.0);
    icon(f, PLUS, new.x + 12.0, cy - 8.0, 16.0, WHITE);
    text_at(f, &new_l, new.x + 12.0 + 16.0 + 6.0, cy);
    if res.clicked {
        s.actions.push(Action::NewDrawing);
    }

    // the menus
    if let Some(p) = show_menu(f, "strips/layer-pick", &layer_pick(s)) {
        if let Some(i) = s.layers.iter().position(|l| l.name == p) {
            s.active_layer = i;
        } else {
            s.actions.push(Action::NewLayer);
        }
    }
    if let Some(p) = show_menu(
        f,
        "strips/layer-options",
        &layer_options(s, s.strips.menu_layer),
    ) {
        layer_option_picked(s, s.strips.menu_layer, &p);
    }
    onion_popup(f, s);
    let d = s.strips.menu_strip_drawing;
    let at = ds.iter().position(|x| *x == d).unwrap_or(0);
    if let Some(p) = show_menu(f, "strips/drawing-menu", &drawing_menu(at))
        && p == DELETE_FRAME
    {
        if s.settings.ask_delete_frame {
            s.strips.delete_ask = Some(d);
            s.strips.delete_dont_ask = false;
        } else {
            delete_drawing(s, d);
        }
    }
}

/// The ruler's in and out handles: where playback starts and ends (the loop range; faint
/// at the cut's ends while there's none). Dragged along the frames, they set it.
fn in_out(f: &mut Frame, s: &mut State, g: Rect, left: f32, cw: f32, clip: [f32; 4]) {
    if s.frames < 2 {
        return;
    }
    let last = s.frames - 1;
    let (a, b) = s.sheet.loop_range.unwrap_or((0, last));
    let set = s.sheet.loop_range.is_some();
    let p = f.pointer();
    for (is_in, at) in [(true, a), (false, b + 1)] {
        let x = left + at as f32 * cw;
        // (no range yet: only their flags take a press, the frames under them still click)
        let r = Rect::new(x - 6.0, g.y, 12.0, if set { RULER_H } else { HANDLE_FLAG });
        let name = if is_in {
            "strips/loop-in"
        } else {
            "strips/loop-out"
        };
        hit(s, name, r);
        let res = act(f, id(name), r);
        if res.held && p.pressed {
            s.strips.range_drag = Some(is_in);
        }
        let on = set || res.hovered || s.strips.range_drag == Some(is_in);
        let c = alpha(SUN, if on { 1.0 } else { 0.45 });
        put(
            f,
            Quad::rect(x - 1.0, g.y + 2.0, 2.0, RULER_H - 4.0, c).clip(clip),
        );
        let fx = if is_in { x } else { x - 6.0 };
        put(
            f,
            Quad::rect(fx, g.y + 2.0, 6.0, 7.0, c)
                .radius(2.0)
                .clip(clip),
        );
        if res.hovered || s.strips.range_drag == Some(is_in) {
            f.want_resize_cursor();
            f.tooltip(
                id(name),
                if is_in {
                    "In: playback starts here (drag it)"
                } else {
                    "Out: playback ends here (drag it)"
                },
                r,
            );
        }
    }
    if let Some(is_in) = s.strips.range_drag {
        let x = (p.x - left) / cw;
        let (na, nb) = if is_in {
            ((x.floor().max(0.0) as u32).min(b), b)
        } else {
            (a, ((x.round() as i64 - 1).max(a as i64) as u32).min(last))
        };
        // (once a frame: the input pass, not the drawing one)
        if (na, nb) != (a, b) && !drawing() {
            s.actions
                .push(Action::Other(format!("{}{na} {nb}", frames::ops::SET_LOOP)));
        }
        if !p.down {
            s.strips.range_drag = None;
        }
    }
}

/// The drawings strip's right-click item.
const DELETE_FRAME: &str = "Delete frame";

fn drawing_menu(i: usize) -> Vec<M> {
    vec![M::Head(format!("Frame {}", i + 1)), item(DELETE_FRAME, "")]
}

/// Every exposure of drawing `d` taken out of the active layer (one step: Ctrl+Z).
fn delete_drawing(s: &mut State, d: u32) {
    s.actions
        .push(Action::Other(format!("{}{d}", ops::DELETE_DRAWING)));
}

/// "Are you sure you want to delete frame?", with "Don't ask me again" (Settings › General
/// › Ask before deleting a frame turns it back on).
pub fn confirm_delete_frame(f: &mut Frame, win: Rect, s: &mut State) {
    let Some(d) = s.strips.delete_ask else {
        s.strips.delete_was = false;
        return;
    };
    let mut open = true;
    let mut was = s.strips.delete_was;
    let mut answer = None;
    let mut dont = s.strips.delete_dont_ask;
    crate::shell::kit::modal(
        f,
        "dialog/delete-frame",
        &mut open,
        &mut was,
        win,
        (460.0, 250.0),
        "Delete frame?",
        |f| {
            let t = f.theme();
            crate::shell::kit::text(
                f,
                "Are you sure you want to delete frame?",
                14.0,
                t.ink,
                500,
            );
            f.alloc(0.0, 4.0);
            // the tick: a box, ✓ in coral when on
            let row = f.alloc(0.0, 28.0);
            let l = f.lay_out(
                "Don’t ask me again",
                &krayumi_ui::text::Style::body(13.0, t.ink).weight(600),
                None,
            );
            let hit_r = Rect::new(row.x, row.y, 30.0 + l.width, row.h);
            let res = f.interact(id("delete-frame/dont-ask"), hit_r);
            let b = Rect::new(row.x, row.y + 4.0, 20.0, 20.0);
            if dont {
                f.put(Quad::rect(b.x, b.y, b.w, b.h, t.coral).radius(5.0));
                f.icon_stroked(
                    "M5 12l5 5 9-10",
                    b.x + 2.0,
                    b.y + 2.0,
                    16.0,
                    t.on_coral,
                    2.6,
                );
            } else {
                f.put(
                    Quad::rect(b.x, b.y, b.w, b.h, alpha(t.coral, 0.0))
                        .radius(5.0)
                        .border(2.0, if res.hovered { t.ink } else { t.line }),
                );
            }
            f.put_text(&l, row.x + 30.0, row.y + (row.h - l.height) / 2.0);
            if res.clicked {
                dont = !dont;
            }
            f.alloc(0.0, 8.0);
            f.row(44.0, |f| {
                f.then_right();
                if f.button("delete-frame/yes", "Delete", krayumi_ui::ui::Kind::Primary)
                    .clicked
                {
                    answer = Some(true);
                }
                if f.button("delete-frame/no", "Cancel", krayumi_ui::ui::Kind::Ghost)
                    .clicked
                {
                    answer = Some(false);
                }
            });
        },
    );
    s.strips.delete_was = was;
    s.strips.delete_dont_ask = dont;
    if !open || answer.is_some() {
        s.strips.delete_ask = None;
        s.strips.delete_was = false;
        if answer == Some(true) {
            if dont {
                s.settings.ask_delete_frame = false;
            }
            delete_drawing(s, d);
        }
    }
}

/// Go to a frame: at once in the state (what the strips show follows it in this pass),
/// and for the engine (which shows that frame's drawings).
fn go_to(s: &mut State, frame: u32) {
    s.frame = frame.min(s.frames.saturating_sub(1));
    s.actions.push(Action::GoToFrame(s.frame));
    frames::derive(s);
}

/// The active layer's drawings, in the order they first show.
fn layer_drawings(s: &State) -> Vec<u32> {
    s.sheet
        .tracks
        .get(s.active_layer)
        .map(|t| t.drawings())
        .unwrap_or_default()
}

/// The first frame a drawing of the active layer shows on.
fn first_frame(s: &State, d: u32) -> Option<u32> {
    s.sheet.tracks.get(s.active_layer)?.first_frame_of(d)
}

fn layer_pick(s: &State) -> Vec<M> {
    let mut v = vec![M::Head("Layer".into())];
    v.extend(
        s.layers
            .iter()
            .enumerate()
            .map(|(i, l)| item(&l.name, check(i == s.active_layer))),
    );
    v.push(M::Sep);
    v.push(item("New layer", ""));
    v
}

// ---- Colour: the drawings to colour ----

fn status_of(c: ColourStatus) -> (&'static str, [f32; 4]) {
    match c {
        ColourStatus::ToDo => ("To do", MUTED),
        ColourStatus::Flatted => ("Flatted", SUN),
        ColourStatus::Done => ("Done", LEAF),
    }
}

fn to_colour(f: &mut Frame, r: Rect, s: &mut State) {
    let (x0, x1) = (r.x + 12.0, r.right() - 12.0);
    // the head: where, how far along, the progress bar, a hint
    let cy = r.y + 10.0 + 9.0;
    let layer = s
        .layers
        .get(s.active_layer)
        .map_or(String::new(), |l| l.name.clone());
    let cut = s.cut_name.clone();
    let title = text(f, &format!("{cut} · {layer} layer"), 13.0, 700, ON_DARK);
    text_at(f, &title, x0, cy);
    let total = s.to_colour.len();
    let done = s
        .to_colour
        .iter()
        .filter(|c| **c == ColourStatus::Done)
        .count();
    let count = text(
        f,
        &format!("{done} of {total} drawings coloured"),
        12.0,
        500,
        MUTED,
    );
    let mut x = x0 + title.width + 10.0;
    text_at(f, &count, x, cy);
    x += count.width + 10.0;
    put(f, Quad::rect(x, cy - 3.0, 140.0, 6.0, TRACK).radius(3.0));
    let u = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };
    if u > 0.0 {
        put(
            f,
            Quad::rect(x, cy - 3.0, 140.0 * u, 6.0, LEAF)
                .radius(3.0)
                .clip([x, cy - 3.0, x + 140.0, cy + 3.0]),
        );
    }
    hit(s, "strips/progress", Rect::new(x, cy - 3.0, 140.0 * u, 6.0));
    let hint = text(
        f,
        "Right-click a drawing to copy its colours to the next ones",
        11.0,
        500,
        MUTED,
    );
    if x + 140.0 + 20.0 + hint.width <= x1 {
        text_at(f, &hint, x1 - hint.width, cy);
    }

    // the drawings, as cards
    let top = r.y + 10.0 + 18.0 + 8.0;
    let card_h = (r.bottom() - 10.0 - top).max(60.0);
    let thumb_h = (card_h - 2.0 * 2.0 - 2.0 * 6.0 - 6.0 - 16.0).clamp(24.0, 56.0);
    // "Drawing 4" on every card, or just "4" on every card when a status needs the room
    let widest = (0..total)
        .map(|i| text(f, status_of(s.to_colour[i]).0, 11.0, 500, MUTED).width)
        .fold(0.0, f32::max);
    let name_w = text(f, &format!("Drawing {total}"), 12.0, 600, ON_DARK).width;
    let full_names = name_w + 4.0 + 12.0 + widest <= 104.0;
    let ds = layer_drawings(s);
    let mut x = x0;
    for i in 0..total {
        if x + 120.0 > x1 {
            break;
        }
        let c = Rect::new(x, top, 120.0, card_h);
        let name = format!("strips/card/{i}");
        hit(s, &name, c);
        let res = act(f, id(&name), c);
        let current = i == s.drawing as usize;
        let fill = if res.hovered {
            mix(TRAY_OPEN, ON_DARK, 0.06)
        } else {
            TRAY_OPEN
        };
        put(
            f,
            Quad::rect(c.x, c.y, c.w, c.h, fill)
                .radius(12.0)
                .border(2.0, if current { CORAL } else { alpha(CORAL, 0.0) }),
        );
        let th = Rect::new(c.x + 8.0, c.y + 8.0, 104.0, thumb_h);
        let d = ds.get(i).copied().unwrap_or(0);
        thumb(f, s.sheet.thumbs.get(&d), d, th, 8.0);
        let ly = th.bottom() + 6.0 + 8.0;
        let (st, sc) = status_of(s.to_colour[i]);
        let sl = text(f, st, 11.0, 500, sc);
        let sx = c.right() - 8.0 - sl.width;
        text_at(f, &sl, sx, ly);
        let label = if full_names {
            format!("Drawing {}", i + 1)
        } else {
            (i + 1).to_string()
        };
        let nl = text(f, &label, 12.0, 600, ON_DARK);
        text_at(f, &nl, c.x + 8.0, ly);
        put(
            f,
            Quad::rect(sx - 4.0 - 8.0, ly - 4.0, 8.0, 8.0, sc).radius(4.0),
        );
        if res.clicked && !current {
            s.drawing = i as u32;
            if let Some(fr) = first_frame(s, d) {
                go_to(s, fr);
            }
        }
        if res.context {
            s.strips.menu_drawing = i;
            let items = card_menu(s, i);
            let p = f.pointer();
            open_above(f, "strips/card-menu", &items, p.x, p.y, r);
        }
        x += 120.0 + 8.0;
    }
    let items = card_menu(s, s.strips.menu_drawing);
    if let Some(p) = show_menu(f, "strips/card-menu", &items) {
        let i = s.strips.menu_drawing;
        let set = match p.as_str() {
            "Mark as to do" => Some(ColourStatus::ToDo),
            "Mark as flatted" => Some(ColourStatus::Flatted),
            "Mark as done" => Some(ColourStatus::Done),
            _ => None,
        };
        match (set, s.to_colour.get_mut(i), ds.get(i)) {
            (Some(st), Some(c), Some(d)) => {
                *c = st;
                s.sheet.status.insert(*d, st);
            }
            _ => s.actions.push(Action::Other(p)),
        }
    }
}

fn card_menu(s: &State, i: usize) -> Vec<M> {
    let st = s.to_colour.get(i).copied().unwrap_or(ColourStatus::ToDo);
    vec![
        M::Head(format!("Drawing {}", i + 1)),
        item("Copy its colours to the next ones", ""),
        M::Sep,
        item("Mark as to do", check(st == ColourStatus::ToDo)),
        item("Mark as flatted", check(st == ColourStatus::Flatted)),
        item("Mark as done", check(st == ColourStatus::Done)),
    ]
}

// ---- Review: the review player ----

fn time(secs: f32) -> String {
    let m = (secs / 60.0).floor();
    format!("{}:{:05.2}", m as u32, secs - m * 60.0)
}

fn review_player(f: &mut Frame, r: Rect, s: &mut State) {
    let (x0, x1) = (r.x + 14.0, r.right() - 14.0);
    let top = r.y + ((r.h - (28.0 + 10.0 + 36.0)) / 2.0).max(10.0);
    let frames = s.frames.max(1);
    let at = |fr: u32| x0 + (x1 - x0) * ((fr + 1) as f32 / frames as f32).clamp(0.0, 1.0);

    // the scrub track: dragging goes to the frame under the pointer
    let track = Rect::new(x0, top, x1 - x0, 28.0);
    hit(s, "strips/scrub", track);
    let res = act(f, id("strips/scrub"), track);
    if res.held {
        let u = ((f.pointer().x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        let fr = ((u * frames as f32).round() as u32).saturating_sub(1);
        if s.strips.scrub_last != Some(fr) && fr != s.frame {
            s.actions.push(Action::GoToFrame(fr));
        }
        s.strips.scrub_last = Some(fr);
    } else {
        s.strips.scrub_last = None;
    }
    put(
        f,
        Quad::rect(x0, top + 11.0, x1 - x0, 6.0, TRACK).radius(3.0),
    );
    let px = at(s.frame);
    put(
        f,
        Quad::rect(x0, top + 11.0, px - x0, 6.0, CORAL).radius(3.0),
    );
    // the notes, then the knob over them (as the design)
    for n in &s.notes {
        let mx = at(n.frame);
        // a pin: round but for its bottom-left corner
        put(f, Quad::rect(mx - 9.0, top, 18.0, 18.0, INK).radius(9.0));
        put(
            f,
            Quad::rect(mx - 9.0, top + 9.0, 9.0, 9.0, INK).radius(3.0),
        );
        put(
            f,
            Quad::rect(mx - 7.0, top + 2.0, 14.0, 14.0, n.colour).radius(7.0),
        );
        put(
            f,
            Quad::rect(mx - 7.0, top + 9.0, 7.0, 7.0, n.colour).radius(2.0),
        );
    }

    put(
        f,
        Quad::rect(px - 11.0, top + 3.0, 22.0, 22.0, CORAL).radius(11.0),
    );
    put(
        f,
        Quad::rect(px - 8.0, top + 6.0, 16.0, 16.0, WHITE).radius(8.0),
    );
    // previous note, Play, next note, the time; asking for changes, approving
    let cy = top + 28.0 + 10.0 + 18.0;
    let mut x = x0;
    let pr = Rect::new(x, cy - 18.0, 36.0, 36.0);
    hit(s, "strips/previous-note", pr);
    if icon_pad(
        f,
        "strips/previous-note",
        pr,
        RAISED,
        PREVIOUS,
        14.0,
        ON_DARK,
    )
    .clicked
        && let Some(fr) = s
            .notes
            .iter()
            .map(|n| n.frame)
            .filter(|fr| *fr < s.frame)
            .max()
    {
        s.actions.push(Action::GoToFrame(fr));
    }
    x += 36.0 + 8.0;
    let play = Rect::new(x, cy - 18.0, 52.0, 36.0);
    hit(s, "strips/play", play);
    let play_icon = if s.playing { PAUSE } else { PLAY };
    let res = pad(f, "strips/play", play, CORAL, 10.0);
    icon_in(f, play_icon, play, 15.0, WHITE);
    if res.clicked {
        s.actions.push(if s.playing {
            Action::Stop
        } else {
            Action::Play
        });
    }
    x += 52.0 + 8.0;
    let nr = Rect::new(x, cy - 18.0, 36.0, 36.0);
    hit(s, "strips/next-note", nr);
    if icon_pad(f, "strips/next-note", nr, RAISED, NEXT, 14.0, ON_DARK).clicked
        && let Some(fr) = s
            .notes
            .iter()
            .map(|n| n.frame)
            .filter(|fr| *fr > s.frame)
            .min()
    {
        s.actions.push(Action::GoToFrame(fr));
    }
    x += 36.0 + 8.0;
    let fps = s.fps.max(1) as f32;
    let now = text(f, &time(s.frame as f32 / fps), 13.0, 700, ON_DARK);
    let rest = text(
        f,
        &format!(" / {} · frame {}", time(s.frames as f32 / fps), s.frame + 1),
        13.0,
        500,
        MUTED,
    );
    text_at(f, &now, x + 8.0, cy);
    text_at(f, &rest, x + 8.0 + now.width, cy);
    let info_end = x + 8.0 + now.width + rest.width + 8.0;

    let approve_l = text(f, "Approve cut", 13.0, 700, INK);
    let ask_l = text(f, "Ask for changes", 13.0, 600, ON_DARK);
    let aw = approve_l.width + 28.0;
    let kw = ask_l.width + 28.0;
    let ar = Rect::new(x1 - aw, cy - 18.0, aw, 36.0);
    let kr = Rect::new(ar.x - 8.0 - kw, cy - 18.0, kw, 36.0);
    hit(s, "strips/approve", ar);
    hit(s, "strips/ask", kr);
    if pad(f, "strips/ask", kr, RAISED, 10.0).clicked {
        s.actions.push(Action::Other("Ask for changes".into()));
    }
    text_at(f, &ask_l, kr.x + 14.0, cy);
    if pad(f, "strips/approve", ar, LEAF, 10.0).clicked {
        s.actions.push(Action::Other("Approve cut".into()));
    }
    text_at(f, &approve_l, ar.x + 14.0, cy);
    let hint = text(
        f,
        "Right-click the player for speed, loop and side-by-side",
        11.0,
        500,
        MUTED,
    );
    if info_end + 16.0 + hint.width <= kr.x - 8.0 {
        text_at(f, &hint, kr.x - 8.0 - hint.width, cy);
    }
    // a right-click anywhere on the player: speed, loop, side by side
    let p = f.pointer();
    if !drawing() && p.context && p.inside && r.contains(p.x, p.y) && !f.is_open_any() {
        open_above(f, "strips/player-menu", &player_menu(), p.x, p.y, r);
    }
    if let Some(p) = show_menu(f, "strips/player-menu", &player_menu()) {
        s.actions.push(Action::Other(p));
    }
}

fn player_menu() -> Vec<M> {
    vec![
        M::Head("Player".into()),
        item("Speed", "1×"),
        item("Loop", ""),
        item("Side by side", ""),
    ]
}

/// Whether any of the strips' menus is open (the pointer is theirs then).
trait OpenAny {
    fn is_open_any(&self) -> bool;
}

impl OpenAny for Frame<'_> {
    fn is_open_any(&self) -> bool {
        [
            "strips/layer-options",
            "strips/frame",
            "strips/ruler-menu",
            "strips/onion-pop",
            "strips/drawing-menu",
            "strips/show-menu",
            "strips/stage-menu",
            "strips/play-menu",
            "strips/fps-menu",
            "strips/layer-pick",
            "strips/card-menu",
            "strips/player-menu",
        ]
        .iter()
        .any(|m| self.is_open(m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::layout;
    use krayumi_gpu::{Error, Gpu, Renderer2d};
    use krayumi_ui::ui::Ui;

    /// The strip alone, at the design's 1440 × 900, with simulated input.
    struct H {
        ui: Ui,
        r: Renderer2d,
        _gpu: Gpu,
        s: State,
    }

    impl H {
        fn new(ws: Workspace) -> Option<H> {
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
            s.workspace = ws;
            // (trays open at once; their slide has a check of its own)
            s.strips.tray_secs = 0.0;
            let mut h = H {
                ui,
                r,
                _gpu: gpu,
                s,
            };
            h.pass();
            Some(h)
        }
        fn strip(&self) -> Rect {
            layout::regions(1440.0, 900.0, self.s.workspace).strip
        }
        /// A pass; whether it drew anything.
        fn pass(&mut self) -> bool {
            let strip = self.strip();
            let s = &mut self.s;
            self.ui
                .pass(&mut self.r, 1440.0, 900.0, |f| build(f, strip, s))
                .is_some()
        }
        fn at(&self, name: &str) -> Rect {
            *self
                .s
                .strips
                .hits
                .get(name)
                .unwrap_or_else(|| panic!("no {name} in this pass"))
        }
        fn has(&self, name: &str) -> bool {
            self.s.strips.hits.contains_key(name)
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
        fn right_click(&mut self, name: &str) {
            let r = self.at(name);
            self.ui.pointer_moved(r.x + r.w / 2.0, r.y + r.h / 2.0);
            self.pass();
            self.ui.pointer_context();
            self.pass();
            self.pass();
        }
        /// Click item `index` (counting heads and separators) of a menu opened above
        /// (`x`, `y`) with `items`.
        fn pick(&mut self, items: &[M], x: f32, y: f32, index: usize) {
            let strip = self.strip();
            let x = x.min(strip.right() - 280.0).max(strip.x);
            let mut iy = y - 6.0 - menu_height(items) + 6.0;
            for it in &items[..index] {
                iy += match it {
                    M::Head(_) => 26.0,
                    M::Item(..) => 32.0,
                    M::Sep => 9.0,
                };
            }
            assert!(matches!(items[index], M::Item(..)), "an item to pick");
            self.click_at(x + 30.0, iy + 16.0);
        }
        /// With `PP_SAVE` set (a folder), what's on screen as a PPM there.
        fn save(&mut self, name: &str) {
            let Ok(dir) = std::env::var("PP_SAVE") else {
                return;
            };
            let frame = krayumi_gpu::DmabufImage::new(&self._gpu, 1440, 900, &[]).unwrap();
            self.r
                .draw(&self._gpu, &frame, self.ui.theme.paper, self.ui.shown())
                .unwrap();
            let px = self._gpu.read_back(&frame).unwrap();
            let mut ppm = format!("P6\n{} {}\n255\n", frame.width, frame.height).into_bytes();
            ppm.extend(px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
            std::fs::write(format!("{dir}/{name}.ppm"), ppm).unwrap();
        }
        fn take(&mut self) -> Vec<Action> {
            std::mem::take(&mut self.s.actions)
        }
        /// Away from everything, then idle: nothing more to draw.
        fn settles(&mut self) -> bool {
            self.ui.pointer_moved(4.0, 4.0);
            self.pass();
            !self.pass() && !self.pass()
        }
    }

    #[test]
    fn a_right_click_on_a_frame_deletes_it_asking_first_unless_told_not_to() {
        let Some(mut h) = H::new(Workspace::Draw) else {
            return;
        };
        let ds = layer_drawings(&h.s);
        assert!(ds.len() > 2);
        let c = h.at("strips/drawing/1");
        h.right_click("strips/drawing/1");
        let items = drawing_menu(1);
        h.pick(&items, c.x, c.y, 1);
        // asked first: nothing deleted yet
        assert_eq!(h.s.strips.delete_ask, Some(ds[1]));
        assert!(
            !h.take()
                .iter()
                .any(|a| matches!(a, Action::Other(n) if n.starts_with(ops::DELETE_DRAWING)))
        );
        // "Don't ask me again" off in Settings: it goes at once
        h.s.strips.delete_ask = None;
        h.s.settings.ask_delete_frame = false;
        h.right_click("strips/drawing/1");
        h.pick(&items, c.x, c.y, 1);
        assert_eq!(h.s.strips.delete_ask, None);
        let want = format!("{}{}", ops::DELETE_DRAWING, ds[1]);
        assert!(h.take().iter().any(|a| *a == Action::Other(want.clone())));
    }

    #[test]
    fn trays_open_pick_fold_back_and_stay_one_at_a_time() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        assert_eq!(h.s.strips.open_tray, None);
        assert!(!h.has("strips/tray/Scene/New scene"), "closed: no options");
        h.click("strips/tray/Scene");
        assert_eq!(h.s.strips.open_tray, Some(0), "the icon opened its tray");
        assert!(h.has("strips/tray/Scene/New scene"), "its options show");
        // another tray: the first folds back
        h.click("strips/tray/Hold");
        assert_eq!(h.s.strips.open_tray, Some(3), "only one tray at a time");
        assert!(!h.has("strips/tray/Scene/New scene"));
        assert!(h.has("strips/tray/Hold/Hold on 1s"));
        h.save("strips-tray-open");
        // picking: it's done, it becomes the tray's icon, the tray folds back
        h.click("strips/tray/Hold/Hold on 1s");
        assert_eq!(h.s.strips.picked[3], 0);
        assert_eq!(h.s.strips.open_tray, None, "picking folded it back");
        assert!(!h.has("strips/tray/Hold/Hold on 1s"));
        assert_eq!(h.take(), vec![Action::Other("Hold on 1s".into())]);
        // New drawing from the New tray
        h.click("strips/tray/New");
        h.click("strips/tray/New/Duplicate drawing");
        assert_eq!(h.s.strips.picked[2], 1);
        h.click("strips/tray/New");
        h.click("strips/tray/New/New drawing");
        assert_eq!(
            h.take(),
            vec![
                Action::Other("Duplicate drawing".into()),
                Action::NewDrawing
            ]
        );
        // + New beside the trays: a new drawing in one click
        h.click("strips/new-drawing");
        assert_eq!(h.take(), vec![Action::NewDrawing]);
        h.save("strips-animate-new");
        // tapping the icon again closes it without changing anything
        h.click("strips/tray/Frames");
        assert_eq!(h.s.strips.open_tray, Some(5));
        h.click("strips/tray/Frames");
        assert_eq!(h.s.strips.open_tray, None);
        assert_eq!(h.s.strips.picked[5], 0);
        assert!(h.take().is_empty());
        assert!(h.settles(), "idle draws nothing");
    }

    #[test]
    fn shift_click_picks_frames_and_the_frame_keys_ask_for_their_tools() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        // a plain click on a cel: no range
        h.click("strips/cel/1/0");
        assert_eq!(h.s.strips.range, None);
        let from = h.s.frame;
        // Shift+click on a later cel: from the playhead to the frame clicked
        h.ui.set_mods(krayumi_ui::ui::Held {
            shift: true,
            ..Default::default()
        });
        let r = h.at("strips/cel/1/2");
        h.click_at(r.x + 2.0, r.y + r.h / 2.0);
        h.ui.set_mods(Default::default());
        let (layer, picked) = h.s.strips.range.expect("picked");
        assert_eq!(layer, 1);
        assert_eq!(picked.from, from);
        assert!(picked.to > picked.from, "{picked:?}");
        h.take();
        // the cel menu says so; the frame tools are there
        h.right_click("strips/cel/1/2");
        let items = frame_menu(&h.s, 1, 2);
        assert!(
            matches!(&items[0], M::Head(t) if t.starts_with("Frames ")),
            "{:?}",
            items[0]
        );
        for name in [
            ops::DUPLICATE_FRAMES,
            ops::REVERSE,
            ops::CYCLE[0],
            ops::CYCLE_BACK,
        ] {
            assert!(
                items
                    .iter()
                    .any(|m| matches!(m, M::Item(n, ..) if n == name)),
                "{name} in the menu"
            );
        }
        h.ui.pointer_moved(4.0, 4.0);
        h.ui.key(krayumi_ui::ui::Key {
            name: "Escape".into(),
            text: None,
            ctrl: false,
            shift: false,
            alt: false,
        });
        h.pass();
        h.pass();
        // Alt+C, Alt+V, Shift+D
        let key = |h: &mut H, name: &str, shift: bool, alt: bool| {
            h.ui.key(krayumi_ui::ui::Key {
                name: name.into(),
                text: None,
                ctrl: false,
                shift,
                alt,
            });
            h.pass();
        };
        h.take();
        key(&mut h, "i", false, true);
        key(&mut h, "o", false, true);
        key(&mut h, "c", false, true);
        key(&mut h, "v", false, true);
        key(&mut h, "D", true, false);
        assert_eq!(
            h.take(),
            vec![
                Action::Other(ops::LOOP_FROM.into()),
                Action::Other(ops::LOOP_TO.into()),
                Action::Other(ops::COPY_FRAMES.into()),
                Action::Other(ops::PASTE_FRAMES.into()),
                Action::Other(ops::DUPLICATE_FRAMES.into()),
            ]
        );
        // Shift+K: the next mark for the drawing here
        let here = h.s.sheet.tracks[h.s.active_layer]
            .at(h.s.frame)
            .map(|(i, _)| h.s.sheet.tracks[h.s.active_layer].cels[i]);
        key(&mut h, "K", true, false);
        if let Some(c) = here.filter(|c| c.drawing != 0) {
            let want = match c.mark {
                Mark::None => ops::KEY,
                Mark::Key => ops::BREAKDOWN,
                Mark::Breakdown => ops::IN_BETWEEN,
                Mark::InBetween => ops::CLEAR_MARK,
            };
            assert_eq!(h.take(), vec![Action::Other(want.into())]);
        }
        // Shift+M: a marker here
        h.take();
        key(&mut h, "M", true, false);
        assert_eq!(h.take(), vec![Action::Other(ops::MARKER.into())]);
        // Escape lets the picked frames go
        h.s.strips.range = Some((1, frames::FrameRange { from: 0, to: 3 }));
        key(&mut h, "Escape", false, false);
        assert_eq!(h.s.strips.range, None);
    }

    #[test]
    fn a_tray_slides_open_and_folds_back() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        h.s.strips.tray_secs = TRAY_SECS;
        let folded = h.s.strips.tray_p;
        h.click("strips/tray/Hold");
        // just after: on its way, the trays right of it still moving
        let p = h.s.strips.tray_p[3];
        assert!(p > 0.0 && p < 1.0, "sliding open: {p}");
        assert!(h.ui.next_pass_at().is_some(), "more passes asked for");
        std::thread::sleep(std::time::Duration::from_millis(250));
        h.pass();
        assert_eq!(h.s.strips.tray_p[3], 1.0, "open");
        assert!(h.has("strips/tray/Hold/Hold on 1s"));
        h.save("strips-tray-slid-open");
        // folded back the same way
        h.click("strips/tray/Hold");
        let p = h.s.strips.tray_p[3];
        assert!(p > 0.0 && p < 1.0, "folding back: {p}");
        assert!(
            !h.has("strips/tray/Hold/Hold on 1s"),
            "its options no longer picked"
        );
        std::thread::sleep(std::time::Duration::from_millis(250));
        h.pass();
        assert_eq!(h.s.strips.tray_p, folded);
    }

    #[test]
    fn a_cels_edge_shows_the_resize_arrows_and_a_pen_press_drags_it() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        let r = h.at("strips/cel/1/1");
        let hold0 = spans(&h.s, 1)[1].1;
        let cw = h.s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
        let y = r.y + r.h / 2.0;
        // its middle: the arrow; its edge: the left-right arrows
        h.ui.pointer_moved(r.x + r.w / 2.0, y);
        h.pass();
        assert!(!h.ui.resize_cursor());
        h.ui.pointer_moved(r.right() - 3.0, y);
        h.pass();
        assert!(h.ui.resize_cursor(), "the edge's arrows");
        h.ui.pointer_moved(r.x + r.w / 2.0, y);
        h.pass();
        // a pen comes down on the edge: the move and the press in one pass
        h.ui.pointer_moved(r.right() - 3.0, y);
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        assert!(h.s.strips.dragging_cel(), "dragged from the edge");
        h.ui.pointer_moved(r.right() - 3.0 + 3.0 * cw, y);
        h.pass();
        assert!(h.ui.resize_cursor(), "the arrows while dragging");
        assert_eq!(
            h.take(),
            vec![Action::Other(format!("{}1 {}", ops::SET_HOLD, hold0 + 3))],
        );
        h.ui.pointer_button(false);
        h.pass();
        assert!(!h.s.strips.dragging_cel());
    }

    /// Zoomed all the way out, a one- or two-frame cel is narrower than two grips: its last
    /// third is its grip (the arrows there, a drag sets its hold), the rest still moves it
    /// (the whole cel was a grip: a short cel couldn't be moved, and showed no grip).
    #[test]
    fn a_short_cel_zoomed_out_still_moves_and_its_edge_still_sizes() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        h.s.frame_width = ZOOM_MIN;
        // (a cel two frames long)
        h.s.sheet.tracks[1].cels[1].hold = 2;
        assert_eq!(spans(&h.s, 1)[1].1, 2);
        h.pass();
        h.pass();
        let r = h.at("strips/cel/1/1");
        let hold0 = spans(&h.s, 1)[1].1;
        assert!(r.w < 2.0 * EDGE + 20.0, "a short cel: {r:?}");
        let y = r.y + r.h / 2.0;
        h.ui.pointer_moved(r.right() - 1.0, y);
        h.pass();
        assert!(h.ui.resize_cursor(), "its edge's arrows");
        h.ui.pointer_moved(r.x + 1.0, y);
        h.pass();
        assert!(!h.ui.resize_cursor(), "its left: no arrows");
        // its edge dragged: the hold
        h.ui.pointer_moved(r.right() - 1.0, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        h.ui.pointer_moved(r.right() - 1.0 + 2.0 * ZOOM_MIN, y);
        h.pass();
        assert_eq!(
            h.take(),
            vec![Action::Other(format!("{}1 {}", ops::SET_HOLD, hold0 + 2))],
        );
        h.ui.pointer_button(false);
        h.pass();
        h.take();
        // its left part dragged: it moves (not its hold)
        let r = h.at("strips/cel/1/1");
        h.ui.pointer_moved(r.x + 1.0, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        assert!(
            h.s.strips.cel_drag.is_some_and(|d| !d.hold),
            "a move, not a hold"
        );
        h.ui.pointer_button(false);
        h.pass();
        h.take();
    }

    #[test]
    fn a_cel_being_moved_shows_its_lifted_copy_and_where_it_lands() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        let r = h.at("strips/cel/1/0");
        let cw = h.s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
        let (x, y) = (r.x + 2.0, r.y + r.h / 2.0);
        h.ui.pointer_moved(x, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        let still = h.ui.shown().len();
        // dragged three frames on: the slot, its bar, a shadow and the lifted copy show
        h.ui.pointer_moved(x + 3.0 * cw, y);
        h.pass();
        assert!(h.s.strips.cel_drag.is_some_and(|d| !d.hold && d.by == 3));
        assert!(
            h.ui.shown().len() >= still + 4,
            "the drag shows: {} quads, {still} before",
            h.ui.shown().len()
        );
        // let go: gone again
        h.ui.pointer_button(false);
        h.pass();
        h.take();
        h.pass();
        assert!(h.ui.shown().len() < still + 4);
    }

    #[test]
    fn ctrl_click_picks_cels_to_hold_and_move_together() {
        use krayumi_ui::ui::{Held, Key};
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        let click = |h: &mut H, name: &str| {
            let r = h.at(name);
            h.ui.pointer_moved(r.x + 3.0, r.y + r.h / 2.0);
            h.pass();
            h.ui.pointer_button(true);
            h.pass();
            h.ui.pointer_button(false);
            h.pass();
        };
        // Ctrl+click layer 1's first and third cels
        h.ui.set_mods(Held {
            ctrl: true,
            ..Held::default()
        });
        click(&mut h, "strips/cel/1/0");
        click(&mut h, "strips/cel/1/2");
        h.ui.set_mods(Held::default());
        assert_eq!(picked_cels(&h.s, 1), vec![0, 2]);
        h.take();
        // F5: each picked one a frame longer, one step
        let holds: Vec<u32> = h.s.sheet.tracks[1].cels.iter().map(|c| c.hold).collect();
        h.ui.key(Key {
            name: "F5".into(),
            text: None,
            ctrl: false,
            shift: false,
            alt: false,
        });
        h.pass();
        assert_eq!(
            h.take(),
            vec![Action::Other(format!(
                "{}0:{} 2:{}",
                ops::SET_HOLDS,
                holds[0] + 1,
                holds[2] + 1
            ))]
        );
        // dragged by the first, to the end: the block moves together, still picked
        let r = h.at("strips/cel/1/0");
        let cw = h.s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
        let (x, y) = (r.x + 3.0, r.y + r.h / 2.0);
        h.ui.pointer_moved(x, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        let total: u32 = h.s.sheet.tracks[1].cels.iter().map(|c| c.hold).sum();
        h.ui.pointer_moved(x + total as f32 * cw, y);
        h.pass();
        h.ui.pointer_button(false);
        h.pass();
        let n = h.s.sheet.tracks[1].cels.len();
        let acts = h.take();
        assert_eq!(
            acts.last(),
            Some(&Action::Other(format!("{}{} 0 2", ops::MOVE_CELS, n - 2))),
            "{acts:?}"
        );
        assert_eq!(
            h.s.strips.picks.as_ref().map(|p| p.1.clone()),
            Some(vec![n - 2, n - 1]),
            "still picked, in their new places"
        );
    }

    #[test]
    fn the_rulers_in_and_out_handles_drag_the_loop_range() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        h.s.sheet.loop_range = None;
        h.pass();
        let cw = h.s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
        // the in handle at the cut's start, dragged four frames on
        let r = h.at("strips/loop-in");
        let (x, y) = (r.x + r.w / 2.0, r.y + 4.0);
        h.ui.pointer_moved(x, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        h.ui.pointer_moved(x + 4.0 * cw + cw / 2.0, y);
        h.pass();
        let acts = h.take();
        let last = h.s.frames - 1;
        assert_eq!(
            acts,
            vec![Action::Other(format!("{}4 {last}", ops::SET_LOOP))],
            "once, from frame 5"
        );
        h.ui.pointer_button(false);
        h.pass();
        h.take();
        assert!(h.s.strips.range_drag.is_none());
    }

    #[test]
    fn cels_are_dragged_by_their_edge_or_whole_and_the_ruler_scrubs() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        // layer 1's second drawing: its right edge dragged two frames right
        let r = h.at("strips/cel/1/1");
        let hold0 = spans(&h.s, 1)[1].1;
        let cw = h.s.frame_width.clamp(ZOOM_MIN, ZOOM_MAX);
        let y = r.y + r.h / 2.0;
        h.ui.pointer_moved(r.right() - 2.0, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        h.ui.pointer_moved(r.right() - 2.0 + 2.0 * cw, y);
        h.pass();
        assert!(h.s.strips.dragging_cel());
        assert_eq!(
            h.take(),
            vec![Action::Other(format!("{}1 {}", ops::SET_HOLD, hold0 + 2))],
            "held two frames longer, live"
        );
        h.ui.pointer_button(false);
        h.pass();
        assert!(!h.s.strips.dragging_cel());
        assert!(
            h.take().is_empty(),
            "letting go of a hold drag asks for nothing more"
        );
        // the same cel by its middle, back past the first one's middle: dropped before it
        let r = h.at("strips/cel/1/1");
        let x = r.x + r.w / 2.0;
        let first = spans(&h.s, 1)[0].1 as f32;
        h.ui.pointer_moved(x, y);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.ui.pointer_moved(x - (first / 2.0 + 2.0) * cw - r.w / 2.0, y);
        h.pass();
        h.take();
        h.ui.pointer_button(false);
        h.pass();
        assert_eq!(
            h.take(),
            vec![Action::Other(format!("{}1 0", ops::MOVE_CEL))]
        );
        // a press and let go without moving is still a click (to the cel's first frame)
        h.click("strips/cel/1/2");
        assert!(h.take().iter().any(|a| matches!(a, Action::GoToFrame(_))));
        // the ruler: dragged along, the frame follows
        let r = h.at("strips/ruler");
        let left = r.x;
        h.ui.pointer_moved(left + 3.5 * cw, r.y + r.h / 2.0);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.take();
        for k in [5.5, 9.5, 12.5] {
            h.ui.pointer_moved(left + k * cw, r.y + r.h / 2.0);
            h.pass();
        }
        h.ui.pointer_button(false);
        h.pass();
        let frames: Vec<u32> = h
            .take()
            .into_iter()
            .filter_map(|a| match a {
                Action::GoToFrame(f) => Some(f),
                _ => None,
            })
            .collect();
        assert!(frames.len() >= 2, "{frames:?}");
    }

    #[test]
    fn the_scene_and_cut_trays_list_and_switch_them() {
        use crate::shell::engine::frames::cuts::ops as cops;
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        // the demo: Scene 1, with Cut 1 and Cut 2 (open)
        h.click("strips/tray/Cut");
        assert!(h.has("strips/tray/Cut/New cut"));
        let one = cut_label(&h.s, 0, 0);
        assert!(one.starts_with("Cut 1 · "), "{one}");
        assert!(h.has(&format!("strips/tray/Cut/{one}")));
        h.click(&format!("strips/tray/Cut/{one}"));
        assert_eq!(
            h.take(),
            vec![Action::Other(cops::name(cops::GO, 0, 0, ""))]
        );
        h.click("strips/tray/Cut");
        h.click("strips/tray/Cut/New cut");
        assert_eq!(
            h.take(),
            vec![Action::Other(cops::name(cops::NEW_CUT, 0, 1, ""))]
        );
        h.click("strips/tray/Scene");
        h.click("strips/tray/Scene/New scene");
        assert_eq!(
            h.take(),
            vec![Action::Other(cops::name(cops::NEW_SCENE, 0, 1, ""))]
        );
        // a right-click on the Cut tray: the cut's menu; Delete cut asks the engine
        h.right_click("strips/tray/Cut");
        let items = crate::shell::scenes_ui::menu_items(&h.s, h.s.strips.menu_cut);
        assert!(matches!(&items[0], crate::shell::scenes_ui::Item::Head(t) if t == "Cut 2"));
        crate::shell::scenes_ui::menu_picked(&mut h.s, (0, 1, false), "Delete cut");
        crate::shell::scenes_ui::menu_picked(&mut h.s, (0, 1, false), "→ Dissolve");
        assert_eq!(
            h.take(),
            vec![
                Action::Other(cops::name(cops::DELETE, 0, 1, "")),
                Action::Other(cops::name(cops::TRANSITION, 0, 1, "dissolve")),
            ]
        );
        // Cut settings… opens the Cut window on it
        crate::shell::scenes_ui::menu_picked(&mut h.s, (0, 1, false), "Cut settings…");
        assert!(h.s.dialogs.cut.open);
        assert_eq!(h.s.dialogs.cut.name, "Cut 2");
        assert_eq!(h.s.dialogs.cut.length, "48");
        // the camera button: its frame on and off
        let was = h.s.cuts.show_camera;
        h.click_at(h.at("strips/camera").x + 6.0, h.at("strips/camera").y + 6.0);
        assert_eq!(h.s.cuts.show_camera, !was);
    }

    #[test]
    fn play_and_the_frame_buttons_push_their_actions() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        h.click("strips/play");
        h.click("strips/previous-frame");
        h.click("strips/next-frame");
        assert_eq!(
            h.take(),
            vec![Action::Play, Action::PreviousFrame, Action::NextFrame]
        );
        h.s.playing = true;
        h.click("strips/play");
        assert_eq!(h.take(), vec![Action::Stop], "playing: Play stops");
        // the ruler: frame 20
        let r = h.at("strips/ruler");
        let cw = h.s.frame_width;
        h.click_at(r.x + 19.5 * cw, r.y + 10.0);
        assert_eq!(h.take(), vec![Action::GoToFrame(19)]);
        // a cel: its first frame (Clean's drawing 2 starts at frame 7)
        h.click("strips/cel/0/1");
        assert_eq!(h.take(), vec![Action::GoToFrame(6)]);
        // (pin and flip aren't there until they do something; the camera is)
        assert!(!h.has("strips/pin") && !h.has("strips/flip"));
        assert!(h.has("strips/camera"));
        assert!(h.settles());
    }

    #[test]
    fn the_zoom_changes_frame_width_and_the_grid_follows() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        let cel = |h: &H| h.at("strips/cel/0/1"); // Clean's drawing 2: frames 7 to 12
        let before = cel(&h);
        assert!((before.w - (6.0 * 22.0 - 2.0)).abs() < 0.01);
        // drag the slider to three quarters
        let r = h.at("strips/zoom");
        let inner_x = r.x + 7.0;
        let inner_w = r.w - 14.0;
        h.ui.pointer_moved(r.x + r.w / 2.0, r.y + r.h / 2.0);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.ui.pointer_moved(inner_x + 0.75 * inner_w, r.y + 40.0); // it follows off the track
        h.pass();
        h.ui.pointer_button(false);
        h.pass();
        assert_eq!(h.s.frame_width, 35.0, "8 + 3/4 of 36");
        let after = cel(&h);
        assert!(
            (after.w - (6.0 * 35.0 - 2.0)).abs() < 0.01,
            "the cel widened: {after:?}"
        );
        assert!(after.x > before.x, "and moved along");
        // the mountains: wider, wider (to the end), narrower
        h.click("strips/zoom-in");
        assert_eq!(h.s.frame_width, 41.0);
        h.click("strips/zoom-in");
        assert_eq!(h.s.frame_width, ZOOM_MAX);
        h.click("strips/zoom-out");
        assert_eq!(h.s.frame_width, 38.0);
        assert!((cel(&h).w - (6.0 * 38.0 - 2.0)).abs() < 0.01);
        // the wheel over the grid scrolls it
        let r = h.at("strips/ruler");
        h.ui.pointer_moved(r.x + 100.0, r.y + 60.0);
        h.pass();
        h.ui.scrolled(120.0);
        h.pass();
        assert_eq!(h.s.strips.scroll_x, 120.0);
        assert!(h.settles());
    }

    #[test]
    fn the_light_table_colour_comes_from_the_colour_painted_with() {
        let mut s = State::demo();
        s.colour = [1.0, 0.0, 1.0, 1.0];
        // the light table: blue to start with, the colour painted with, the drawings' own
        assert_eq!(s.table_tint, Some(frames::NON_PHOTO_BLUE));
        stage_picked(&mut s, TABLE_PAINTING);
        assert_eq!(s.table_tint, Some(0xFF00FF));
        stage_picked(&mut s, TABLE_OWN);
        assert_eq!(s.table_tint, None);
        stage_picked(&mut s, TABLE_BLUE);
        assert_eq!(s.table_tint, Some(frames::NON_PHOTO_BLUE));
    }

    #[test]
    fn onion_skin_opens_its_settings() {
        for ws in [Workspace::Animate, Workspace::Draw] {
            let Some(mut h) = H::new(ws) else {
                return;
            };
            assert!(h.s.onion);
            h.click("strips/onion");
            assert!(h.s.onion, "a click doesn't turn it off");
            assert!(h.ui.overlay_open(), "its pop-up");
            assert!(h.s.strips.onion_pop.is_some());
            h.click("strips/onion");
            assert!(!h.ui.overlay_open(), "a second press puts it away");
            assert!(h.settles());
        }
    }

    #[test]
    fn the_timeline_menus_open_above_and_pick() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        // fps ▾: opens, a second press closes it, then 30 fps
        h.click("strips/fps");
        assert!(h.ui.overlay_open());
        h.click("strips/fps");
        assert!(!h.ui.overlay_open(), "pressed again: closed");
        h.click("strips/fps");
        h.save("strips-fps-menu");
        let r = h.at("strips/fps");
        let items = fps_items(&h.s);
        h.pick(&items, r.x, r.y, 4); // head, 12, 24, 25, 30
        assert_eq!(h.s.fps, 30);
        // Show ▾: keys only
        h.click("strips/show");
        let r = h.at("strips/show");
        let items = show_items(&h.s);
        h.pick(&items, r.x, r.y, 3);
        assert_eq!(h.s.strips.show, 2);
        // Stage ▾: Final (a preset), then the custom view's stages
        // (the harness has no engine: the layers given ids)
        for (i, t) in h.s.sheet.tracks.iter_mut().enumerate() {
            t.layer = 100 + i as u32;
        }
        let (l0, l1) = (h.s.sheet.tracks[0].layer, h.s.sheet.tracks[1].layer);
        h.s.stages.insert(l0, "rough".into());
        h.s.stages.insert(l1, "clean".into());
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        let at = |items: &[M], t: &str| {
            items
                .iter()
                .position(|m| matches!(m, M::Item(x, _) if x == t))
                .unwrap_or_else(|| panic!("{t} in {items:?}"))
        };
        h.pick(&items, r.x, r.y, at(&items, "Final"));
        assert_eq!(h.s.stage_view, "final");
        h.pass();
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        h.pick(&items, r.x, r.y, at(&items, "Rough layers"));
        assert_eq!(h.s.stage_view, "custom");
        // (ticked from Final: its stages and the roughs, as the current app's)
        assert_eq!(
            h.s.view_custom,
            ["clean", "flats", "shade", "comp", "rough"]
        );
        // the light table: the roughs under a clean-up view
        h.pass();
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        h.pick(&items, r.x, r.y, at(&items, "Clean-up"));
        h.pass();
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        h.pick(&items, r.x, r.y, at(&items, "Under: Rough"));
        assert_eq!(h.s.table_stage.as_deref(), Some("rough"));
        h.pass();
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        h.pick(&items, r.x, r.y, at(&items, "Light table at 25%"));
        assert_eq!(h.s.table_opacity, 0.25);
        h.pass();
        h.click("strips/stage");
        let r = h.at("strips/stage");
        let items = stage_items(&h.s);
        h.pick(&items, r.x, r.y, at(&items, "All"));
        assert_eq!(h.s.stage_view, "all");
        // a layer's name: a click picks it, a right-click opens its options
        h.click("strips/layer/2");
        assert_eq!(h.s.active_layer, 2);
        h.right_click("strips/layer/1");
        assert!(h.ui.overlay_open());
        let r = h.at("strips/layer/1");
        let items = layer_options(&h.s, 1);
        h.pick(&items, r.x + r.w / 2.0, r.y + r.h / 2.0, 1);
        assert!(h.s.layers[1].locked, "Lock layer");
        assert!(h.settles());
    }

    #[test]
    fn the_frame_strip_buttons_do_what_they_say() {
        let Some(mut h) = H::new(Workspace::Draw) else {
            return;
        };
        h.click("strips/previous-drawing");
        h.click("strips/next-drawing");
        h.click("strips/new-drawing");
        assert_eq!(
            h.take(),
            vec![
                Action::PreviousDrawing,
                Action::NextDrawing,
                Action::NewDrawing
            ]
        );
        assert_eq!(h.at("strips/drawing/0").w, 44.0);
        assert_eq!(h.at("strips/drawing/0").h, 36.0);
        h.click("strips/drawing/5");
        assert_eq!(h.s.drawing, 5);
        assert_eq!(
            h.take(),
            vec![Action::GoToFrame(32)],
            "drawing 6's first frame"
        );
        // the layer: a click lists the layers to pick from
        h.click("strips/layer");
        assert!(h.ui.overlay_open());
        let r = h.at("strips/layer");
        let items = layer_pick(&h.s);
        h.pick(&items, r.x, r.y, 2); // head, Clean, Tie-down
        assert_eq!(h.s.active_layer, 1);
        // a right-click: the layer's options
        h.right_click("strips/layer");
        assert!(h.ui.overlay_open());
        let items = layer_options(&h.s, 1);
        h.pick(&items, r.x, r.y, 4); // head, lock, sep, cel, static
        assert_eq!(h.s.layers[1].kind, 'S');
        assert!(h.settles());
    }

    #[test]
    fn the_drawings_to_colour_pick_and_mark() {
        let Some(mut h) = H::new(Workspace::Colour) else {
            return;
        };
        let bar = h.at("strips/progress").w;
        assert!(
            (bar - 140.0 * 3.0 / 6.0).abs() < 0.01,
            "3 of Clean's 6 done"
        );
        assert_eq!(h.at("strips/card/0").w, 120.0);
        assert!(!h.has("strips/card/6"), "a card per drawing");
        h.click("strips/card/4");
        assert_eq!(h.s.drawing, 4);
        assert_eq!(h.take(), vec![Action::GoToFrame(24)]);
        h.right_click("strips/card/5");
        assert!(h.ui.overlay_open());
        let r = h.at("strips/card/5");
        let items = card_menu(&h.s, 5);
        h.pick(&items, r.x + r.w / 2.0, r.y + r.h / 2.0, 5); // head, copy, sep, to do, flatted, done
        assert_eq!(h.s.to_colour[5], ColourStatus::Done);
        assert_eq!(
            h.s.sheet.status.get(&6),
            Some(&ColourStatus::Done),
            "on the sheet"
        );
        let bar = h.at("strips/progress").w;
        assert!((bar - 140.0 * 4.0 / 6.0).abs() < 0.01, "4 of 6 done");
        assert!(h.settles());
    }

    #[test]
    fn the_review_player_plays_scrubs_and_jumps_between_notes() {
        let Some(mut h) = H::new(Workspace::Review) else {
            return;
        };
        h.click("strips/play");
        assert_eq!(h.take(), vec![Action::Play]);
        // frame 15 (index 14): the next note is Rin's at 22; none before
        h.click("strips/next-note");
        h.click("strips/previous-note");
        assert_eq!(h.take(), vec![Action::GoToFrame(22)]);
        h.s.frame = 30;
        h.click("strips/previous-note");
        assert_eq!(h.take(), vec![Action::GoToFrame(22)]);
        // the scrub: halfway is frame 24 (index 23), and a drag asks once per frame
        let t = h.at("strips/scrub");
        h.ui.pointer_moved(t.x + t.w / 2.0, t.y + 14.0);
        h.pass();
        h.ui.pointer_button(true);
        h.pass();
        h.pass();
        h.ui.pointer_moved(t.x + t.w * 0.75, t.y + 14.0);
        h.pass();
        h.ui.pointer_button(false);
        h.pass();
        assert_eq!(h.take(), vec![Action::GoToFrame(23), Action::GoToFrame(35)]);
        h.click("strips/ask");
        h.click("strips/approve");
        assert_eq!(
            h.take(),
            vec![
                Action::Other("Ask for changes".into()),
                Action::Other("Approve cut".into())
            ]
        );
        assert!(h.settles());
    }

    #[test]
    fn every_strip_is_idle_when_nothing_happens() {
        for ws in Workspace::ALL {
            let Some(mut h) = H::new(ws) else {
                return;
            };
            assert!(!h.pass(), "{ws:?}: the second pass draws nothing");
            h.ui.pointer_moved(700.0, 880.0); // over the strip, on nothing in particular
            h.pass();
            assert!(h.settles(), "{ws:?}");
        }
    }

    /// The strip with the engine behind it: each pass's actions carried out, as the window
    /// does.
    fn run(h: &mut H, e: &mut crate::shell::engine::Engine) {
        for a in h.take() {
            e.apply(&mut h.s, &a);
        }
        e.tick(&mut h.s, std::time::Instant::now());
        e.picture(&h.s);
        h.pass();
    }

    fn engine_for(h: &mut H) -> crate::shell::engine::Engine {
        h.s.sheet.demo = false;
        let mut e = crate::shell::engine::Engine::new(256, 128);
        e.tick(&mut h.s, std::time::Instant::now());
        h.pass();
        e
    }

    #[test]
    fn the_timeline_drives_the_layers_and_the_sheet() {
        let Some(mut h) = H::new(Workspace::Animate) else {
            return;
        };
        let mut e = engine_for(&mut h);
        assert!(h.has("strips/hint"), "the hint shows at 1440 wide");
        // + : a new layer, in the painter, above Clean and active
        h.click("strips/new-layer");
        run(&mut h, &mut e);
        assert_eq!(e.painter.layers().len(), 5);
        assert_eq!(h.s.layers.len(), 5);
        assert_eq!(h.s.active_layer, 0);
        assert!(h.has("strips/layer/4"), "a row for it");
        // the eye hides Clean (now row 1) in the painter
        h.click("strips/eye/1");
        run(&mut h, &mut e);
        let clean = h.s.sheet.tracks[1].layer;
        let props = |e: &crate::shell::engine::Engine| {
            e.painter
                .layers()
                .iter()
                .find(|l| l.id == clean)
                .unwrap()
                .props
                .clone()
        };
        assert!(!props(&e).visible);
        // undo shows it again, and the eye follows
        e.apply(&mut h.s, &Action::Undo);
        run(&mut h, &mut e);
        assert!(h.s.layers[1].visible);
        // the New tray's New drawing: on the new layer, at the current frame (15)
        h.click("strips/tray/New");
        h.click("strips/tray/New/New drawing");
        run(&mut h, &mut e);
        assert_eq!(h.s.sheet.tracks[0].drawings().len(), 1);
        assert!(h.has("strips/cel/0/1"), "a blank, then the new drawing");
        // a right-click on Clean's drawing 3: Hold longer
        h.right_click("strips/cel/1/2");
        let r = h.at("strips/cel/1/2");
        let items = frame_menu(&h.s, 1, 2);
        h.pick(&items, r.x + r.w / 2.0, r.y + r.h / 2.0, 2);
        run(&mut h, &mut e);
        assert_eq!(h.s.sheet.tracks[1].cels[2].hold, 7, "held one longer");
        assert_eq!(h.s.active_layer, 1);
        assert_eq!(h.s.frame, 12, "on the drawing right-clicked");
        // the ruler's menu: loop from frame 21
        let r = h.at("strips/ruler");
        let cw = h.s.frame_width;
        let (x, y) = (r.x + 20.5 * cw, r.y + 10.0);
        h.ui.pointer_moved(x, y);
        h.pass();
        h.ui.pointer_context();
        h.pass();
        h.pass();
        assert!(h.ui.overlay_open(), "the ruler's menu");
        let items = ruler_menu(&h.s, 20);
        h.pick(&items, x, y, 1);
        run(&mut h, &mut e);
        assert_eq!(h.s.sheet.loop_range, Some((20, 48)));
        // keys: N a new drawing, → the next frame, Enter plays
        let key = |h: &mut H, name: &str| {
            h.ui.key(krayumi_ui::ui::Key {
                name: name.into(),
                text: None,
                ctrl: false,
                shift: false,
                alt: false,
            });
            h.pass();
        };
        let before = h.s.sheet.tracks[1].drawings().len();
        key(&mut h, "n");
        run(&mut h, &mut e);
        assert_eq!(h.s.sheet.tracks[1].drawings().len(), before + 1);
        let f = h.s.frame;
        key(&mut h, "Right");
        run(&mut h, &mut e);
        assert_eq!(h.s.frame, f + 1);
        key(&mut h, "Return");
        run(&mut h, &mut e);
        assert!(h.s.playing);
        key(&mut h, "Return");
        run(&mut h, &mut e);
        assert!(!h.s.playing);
        h.save("strips-timeline-engine");
    }

    #[test]
    fn the_draw_strip_shows_the_drawings_thumbnails() {
        let Some(mut h) = H::new(Workspace::Draw) else {
            return;
        };
        h.s.sheet.demo = true;
        let mut e = crate::shell::engine::Engine::new(480, 270);
        // (thumbnails are made one a tick)
        for _ in 0..32 {
            e.tick(&mut h.s, std::time::Instant::now());
        }
        h.pass();
        assert_eq!(h.s.sheet.thumbs.len(), 14, "a thumbnail per drawing");
        let quads = h.ui.shown().len();
        h.save("strips-draw-thumbs");
        // one picture (one quad) for each of Clean's six drawings
        h.s.sheet.thumbs.clear();
        h.pass();
        assert_eq!(h.ui.shown().len() + 6, quads);
        // a click on drawing 2: its first frame
        h.click("strips/drawing/1");
        run(&mut h, &mut e);
        assert_eq!(h.s.frame, 6);
        assert!(h.settles());
    }
}
