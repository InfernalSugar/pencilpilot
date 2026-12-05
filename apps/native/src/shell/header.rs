//! The header: the mark and the project's title, the File and View menus, the workspace
//! tabs, Undo and Redo, Draw together and Export (the design's FullApp header), and the bug
//! button in the top-right corner (Report a bug, `shell/bug_ui.rs`).

use krayumi_gpu::Quad;
use krayumi_ui::text::{Laid, Style};
use krayumi_ui::theme::alpha;
use krayumi_ui::ui::{Frame, Rect, id};

use crate::shell::engine::files;
use crate::state::{Action, State};

// (the theme's colours: light or dark, as Settings says)
fn disabled() -> [f32; 4] {
    krayumi_ui::theme::current().disabled
}
fn tab_off() -> [f32; 4] {
    krayumi_ui::theme::current().label
}
fn lilac() -> [f32; 4] {
    krayumi_ui::theme::current().lilac
}
fn pressed() -> [f32; 4] {
    krayumi_ui::theme::current().pressed
}
fn subtle() -> [f32; 4] {
    krayumi_ui::theme::current().subtle
}
fn tablist() -> [f32; 4] {
    krayumi_ui::theme::current().tablist
}

/// Tabs' widths to fit `avail`: as they are when they fit; else the longest cut back to one
/// width (the short ones whole), each at least 44 (unless even that doesn't fit: then all
/// the same).
pub(crate) fn fit_widths(natural: &[f32], avail: f32) -> Vec<f32> {
    if natural.iter().sum::<f32>() <= avail || natural.is_empty() {
        return natural.to_vec();
    }
    let least = 44f32.min(avail / natural.len() as f32);
    let total = |cap: f32| natural.iter().map(|w| w.min(cap).max(least)).sum::<f32>();
    let (mut lo, mut hi) = (least, natural.iter().copied().fold(least, f32::max));
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if total(mid) > avail {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    natural.iter().map(|w| w.min(lo).max(least)).collect()
}

/// `text` on one line, cut short with "…" to fit `max` wide.
pub(crate) fn fit(f: &mut Frame, text: &str, style: &Style, max: f32) -> Laid {
    fit_text(f, text, style, max).1
}

/// [`fit`], with the text as cut.
pub(crate) fn fit_text(f: &mut Frame, text: &str, style: &Style, max: f32) -> (String, Laid) {
    let l = f.lay_out(text, style, None);
    if l.width <= max {
        return (text.to_string(), l);
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let cut: String = chars[..n].iter().collect::<String>().trim_end().to_string() + "…";
        let l = f.lay_out(&cut, style, None);
        if l.width <= max {
            return (cut, l);
        }
    }
    ("…".into(), f.lay_out("…", style, None))
}

/// The workspace tabs' right-click menu.
const WORKSPACE_MENU: &str = "header/workspaces";
/// The mark's pencil, Undo's and Redo's arrows.
pub const PENCIL: &str = "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z";
pub(crate) const UNDO: &str = "M9 14 4 9l5-5 M4 9h11a5 5 0 0 1 0 10h-3";
pub(crate) const REDO: &str = "m15 14 5-5-5-5 M20 9H9a5 5 0 0 0 0 10h3";

const FILE_MENU: &str = "header/file";
const VIEW_MENU: &str = "header/view";
const HELP_MENU: &str = "header/help";

/// The File menu: (item, shortcut); an empty item is a separator. Each item is pushed as
/// [`Action::File`] with its text. The recent files go after Open… (each pushed as
/// [`files::OPEN_RECENT`] and its path).
pub const FILE_ITEMS: &[(&str, &str)] = &[
    ("New…", "Ctrl+N"),
    ("Open…", "Ctrl+O"),
    ("", ""),
    ("Save", "Ctrl+S"),
    ("Save as…", "Ctrl+Shift+S"),
    ("Versions…", ""),
    ("", ""),
    ("Import…", "Ctrl+I"),
    ("Place linked picture…", ""),
    ("Image sequence…", ""),
    ("Video frames…", ""),
    ("Film of the drawing…", ""),
    ("Export…", "Ctrl+E"),
    ("Actions…", ""),
    ("", ""),
    ("Project settings…", ""),
    ("Canvas size…", ""),
    ("Crop to selection", ""),
    ("Convert colours to Display P3", ""),
    ("Convert colours to sRGB", ""),
    ("Read the colours as the other space", ""),
    ("Settings…", "Ctrl+,"),
    ("", ""),
    ("Start page", ""),
    ("Quit", "Ctrl+Q"),
];

/// The Help menu: (item, shortcut); an empty item is a separator. (Guide mode, tours,
/// practice and What's new join it as they're built: docs/planning/HELP_AND_TOURS.md.)
pub const HELP_ITEMS: &[(&str, &str)] = &[
    (HELP, "F1"),
    (GUIDE, "Shift+F1"),
    (TOURS, ""),
    (PRACTICE, ""),
    (SHORTCUTS, ""),
    ("", ""),
    (ABOUT, ""),
];
pub const HELP: &str = "Help…";
pub const GUIDE: &str = "Guide mode";
pub const TOURS: &str = "Take a tour…";
pub const PRACTICE: &str = "Practice…";
pub const SHORTCUTS: &str = "Keyboard shortcuts…";

/// The File menu's items the shell carries out itself (its own windows), not the engine.
pub const NEW_DIALOG: &str = "New…";
pub const SETTINGS: &str = "Settings…";
pub const ABOUT: &str = "About Krayumi";
pub const PROJECT_SETTINGS: &str = "Project settings…";
pub const CANVAS_SIZE: &str = "Canvas size…";
pub const START_PAGE: &str = "Start page";

/// The View menu (Onion skin flips [`State::onion`]; Full screen is the window's; the rest
/// go to the canvas's view, as its own menu and keys do: `canvas::view_item`).
pub const VIEW_ITEMS: &[(&str, &str)] = &[
    ("Zoom in", "="),
    ("Zoom out", "−"),
    ("Fit to window", "0"),
    ("Actual size", "1"),
    ("", ""),
    ("Rotate view", "15°"),
    ("Flip view", "H"),
    ("Reset view", ""),
    ("", ""),
    ("Onion skin", "O"),
    ("Rulers", ""),
    (REFERENCE_SHOWN, "Alt+R"),
    (crate::shell::navigator_ui::ITEM, ""),
    (crate::shell::views_ui::ITEM, ""),
    (crate::shell::moodboard_ui::ITEM, ""),
    (crate::shell::notes_ui::ADD, ""),
    (crate::shell::notes_ui::ITEM, ""),
    (crate::shell::notes_ui::PINS, ""),
    ("", ""),
    (PANEL_SHOWN, ""),
    (TIMELINE_SHOWN, ""),
    (TOOLS_SHOWN, ""),
    ("Full screen", "F11"),
];

/// How many recent files the File menu lists.
pub const RECENT_IN_MENU: usize = 3;

/// View's switch for the reference pictures (in whichever place they show).
pub const REFERENCE_SHOWN: &str = "Reference pictures";
/// View's switches for the bars (Settings' layout keeps them).
pub const PANEL_SHOWN: &str = "Panel";
pub const TIMELINE_SHOWN: &str = "Timeline";
pub const TOOLS_SHOWN: &str = "Tools";

/// View › Full screen (and F11): the window goes full screen, or back.
pub const FULL_SCREEN: &str = "Full screen";

// the design's colours that the theme doesn't name

/// Where the header's parts were drawn in the last pass.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HeaderLayout {
    pub mark: Rect,
    pub file: Rect,
    pub view: Rect,
    pub help: Rect,
    pub tablist: Rect,
    /// in Settings' order (the four the app comes with first, in [`Workspace::ALL`] order)
    pub tabs: [Rect; crate::settings::MAX_WORKSPACES],
    pub undo: Rect,
    pub redo: Rect,
    pub together: Rect,
    pub export: Rect,
    /// Report a bug, in the corner
    pub bug: Rect,
}

/// This piece's own state.
#[derive(Debug, Clone)]
pub struct HeaderState {
    /// the project's name, and where it is (scene, cut, saved or not)
    pub title: String,
    pub subtitle: String,
    /// whether the menu under a press was open at the press (clicking its button again
    /// then closes it rather than opening it again)
    open_at_press: bool,
    pub layout: HeaderLayout,
    /// a View menu item picked, for the canvas to carry out (it knows the card)
    pub view_item: Option<String>,
}

impl Default for HeaderState {
    fn default() -> Self {
        HeaderState {
            title: "Ember".into(),
            subtitle: "Scene 1 · Cut 2 · saved".into(),
            open_at_press: false,
            layout: HeaderLayout::default(),
            view_item: None,
        }
    }
}

pub fn build(f: &mut Frame, r: Rect, s: &mut State) {
    let t = f.theme();
    let cy = r.y + r.h / 2.0;
    let mut l = HeaderLayout::default();
    let label = |c| Style::body(14.0, c).weight(600);
    // the project's name, and where it is and whether it's saved
    s.header.title = s.project.name.clone();
    s.header.subtitle = s.project.subtitle(&s.cut_name);
    // the File menu's shortcuts (not while typing)
    if !f.typing() {
        let shift_s = f
            .keys()
            .iter()
            .any(|k| k.ctrl && k.shift && k.name.eq_ignore_ascii_case("s"));
        // (Ctrl+Shift+I is the selection's invert, not Import)
        let shift_i = f
            .keys()
            .iter()
            .any(|k| k.ctrl && k.shift && k.name.eq_ignore_ascii_case("i"));
        for (key, item) in [
            ("o", files::OPEN),
            ("s", if shift_s { files::SAVE_AS } else { files::SAVE }),
            ("q", files::QUIT),
            ("i", files::IMPORT),
        ] {
            if key == "i" && shift_i {
                continue;
            }
            if f.take_key(key, true) {
                s.actions.push(Action::File(item.into()));
            }
        }
        if f.take_key("n", true) {
            s.dialogs.new_project.show(&s.settings);
        }
        if f.take_key("comma", true) {
            s.dialogs.settings.open = true;
        }
        if f.take_key("F11", false) {
            s.actions.push(Action::Other(FULL_SCREEN.into()));
        }
        // Shift+F1: guide mode; F1: Help, on what's being used
        if f.take_shift_key("F1") {
            crate::shell::guide::toggle(s);
        }
        if f.take_key("F1", false) {
            crate::shell::help_ui::open_here(s);
        }
    }

    // ---- left: the mark, the title, File and View ----
    l.mark = Rect::new(r.x, cy - 22.0, 44.0, 44.0);
    let mark = f.interact(id("header/mark"), l.mark);
    if mark.clicked {
        s.home.show_from_studio();
    }
    if mark.hovered {
        f.tooltip(id("header/mark"), "Start page", l.mark);
    }
    let coral = if mark.held {
        mix(t.coral, t.ink, 0.15)
    } else if mark.hovered {
        mix(t.coral, t.ink, 0.07)
    } else {
        t.coral
    };
    f.put(Quad::rect(l.mark.x, l.mark.y, 44.0, 44.0, coral).radius(14.0));
    f.icon(PENCIL, l.mark.x + 12.0, l.mark.y + 12.0, 20.0, t.on_coral);
    // (a long name is cut short with …: File, View, the workspace tabs and the buttons on
    // the right keep their room)
    let taken = {
        let w = |f: &mut Frame, text: &str| f.lay_out(text, &label(t.ink), None).width;
        let tabs: f32 = s
            .settings
            .workspaces
            .iter()
            .take(crate::settings::MAX_WORKSPACES)
            .map(|d| w(f, &d.name) + 32.0 + 4.0)
            .sum::<f32>()
            + 8.0;
        let together = match &s.together.info {
            Some(i) => format!("Together · {}", i.members.len()),
            None => "Draw together".to_string(),
        };
        let right = 2.0 * (44.0 + 8.0) + w(f, &together) + 32.0 + 8.0 + w(f, "Export") + 36.0;
        let file_view = w(f, "File") + w(f, "View") + w(f, "Help") + 3.0 * 28.0 + 8.0 + 24.0;
        56.0 + file_view + tabs + right + 2.0 * 24.0
    };
    let title_max = (r.w - taken).clamp(120.0, 360.0);
    let title = fit(
        f,
        &s.header.title,
        &Style::display(20.0, t.ink).weight(800),
        title_max,
    );
    let sub = fit(
        f,
        &s.header.subtitle,
        &Style::body(12.0, subtle()).weight(600),
        title_max,
    );
    let tx = l.mark.right() + 12.0;
    let th = title.height + sub.height;
    f.put_text(&title, tx, cy - th / 2.0);
    f.put_text(&sub, tx, cy - th / 2.0 + title.height);
    let file_text = f.lay_out("File", &label(t.ink), None);
    let view_text = f.lay_out("View", &label(t.ink), None);
    l.file = Rect::new(
        tx + title.width.max(sub.width) + 24.0,
        cy - 20.0,
        file_text.width + 28.0,
        40.0,
    );
    l.view = Rect::new(
        l.file.right() + 4.0,
        cy - 20.0,
        view_text.width + 28.0,
        40.0,
    );
    let help_text = f.lay_out("Help", &label(t.ink), None);
    l.help = Rect::new(
        l.view.right() + 4.0,
        cy - 20.0,
        help_text.width + 28.0,
        40.0,
    );
    menu_button(f, s, FILE_MENU, l.file, &file_text);
    menu_button(f, s, VIEW_MENU, l.view, &view_text);
    menu_button(f, s, HELP_MENU, l.help, &help_text);

    // ---- right: Undo, Redo, Draw together, Export, and the bug in the corner ----
    let export_text = f.lay_out("Export", &label(t.on_coral), None);
    // (in a session: how many are here)
    let together = match &s.together.info {
        Some(i) => format!("Together · {}", i.members.len()),
        None => "Draw together".to_string(),
    };
    let together_text = f.lay_out(&together, &label(t.ink), None);
    l.bug = Rect::new(r.right() - 44.0, cy - 22.0, 44.0, 44.0);
    let ew = export_text.width + 36.0;
    l.export = Rect::new(l.bug.x - 8.0 - ew, cy - 22.0, ew, 44.0);
    let tw = together_text.width + 32.0;
    l.together = Rect::new(l.export.x - 8.0 - tw, cy - 22.0, tw, 44.0);
    l.redo = Rect::new(l.together.x - 8.0 - 44.0, cy - 22.0, 44.0, 44.0);
    l.undo = Rect::new(l.redo.x - 8.0 - 44.0, cy - 22.0, 44.0, 44.0);
    if icon_button(f, "header/undo", l.undo, UNDO, "Undo (Ctrl+Z)", s.can_undo) {
        s.actions.push(Action::Undo);
    }
    let redo = "Redo (Ctrl+Shift+Z)";
    if icon_button(f, "header/redo", l.redo, REDO, redo, s.can_redo) {
        s.actions.push(Action::Redo);
    }
    if text_button(f, "header/together", l.together, &together_text, lilac()) {
        s.actions.push(Action::Other("Draw together".into()));
    }
    if text_button(f, "header/export", l.export, &export_text, t.coral) {
        s.actions.push(Action::File("Export…".into()));
    }
    crate::shell::bug_ui::button(f, l.bug, s);

    // ---- the workspace tabs, midway between the two (the design's space-between) ----
    // (the workspaces in Settings: the four the app comes with, then the person's own)
    let defs: Vec<(String, String)> = s
        .settings
        .workspaces
        .iter()
        .take(crate::settings::MAX_WORKSPACES)
        .map(|w| (w.id.clone(), w.name.clone()))
        .collect();
    // (between Help, the last menu, and Undo)
    let room = (l.undo.x - l.help.right() - 24.0).max(120.0);
    let natural: Vec<f32> = defs
        .iter()
        .map(|(_, n)| f.lay_out(n, &label(t.ink), None).width + 32.0)
        .collect();
    let gaps = (defs.len().saturating_sub(1)) as f32 * 4.0 + 8.0;
    let widths = fit_widths(&natural, room - gaps);
    let total = widths.iter().sum::<f32>() + gaps;
    let free = (l.undo.x - l.help.right() - total).max(0.0);
    l.tablist = Rect::new(l.help.right() + free / 2.0, cy - 24.0, total, 48.0);
    let tl = l.tablist;
    f.put(Quad::rect(tl.x, tl.y, tl.w, tl.h, tablist()).radius(16.0));
    // a right-click: Customise workspaces…
    f.context_area(WORKSPACE_MENU, tl);
    if f.menu(WORKSPACE_MENU, |m| {
        m.item("Customise workspaces…", "");
    })
    .is_some()
    {
        s.dialogs.workspaces.open = true;
    }
    let mut x = tl.x + 4.0;
    l.tabs = [Rect::default(); crate::settings::MAX_WORKSPACES];
    for (i, (wid, name)) in defs.iter().enumerate() {
        let tab = Rect::new(x, tl.y + 4.0, widths[i], 40.0);
        l.tabs[i] = tab;
        x += widths[i] + 4.0;
        let res = f.interact(id(&format!("header/tab/{i}")), tab);
        if res.clicked {
            crate::shell::workspaces::switch(s, wid);
        }
        let current = s.settings.workspace == *wid;
        let (bg, fg) = if current {
            (t.ink, t.on_ink)
        } else if res.held {
            (alpha(t.card, 0.9), tab_off())
        } else if res.hovered {
            (alpha(t.card, 0.6), tab_off())
        } else {
            (alpha(t.card, 0.0), tab_off())
        };
        f.put(Quad::rect(tab.x, tab.y, tab.w, tab.h, bg).radius(12.0));
        // (a name too long for its tab is cut short, on one line)
        let text = fit(f, name, &label(fg), tab.w - 12.0);
        f.put_text(
            &text,
            tab.x + (tab.w - text.width) / 2.0,
            tab.y + (tab.h - text.height) / 2.0,
        );
    }

    // ---- the menus (overlays) ----
    let recent = s.project.recent.clone();
    let mut recent_picked = Vec::new();
    // (Versions… only for a project with a file)
    let has_file = s.project.path.is_some();
    let picked = f.menu(FILE_MENU, |m| {
        for (text, hint) in FILE_ITEMS {
            if text.is_empty() {
                m.separator();
            } else if *text == files::VERSIONS && !has_file {
                continue;
            } else {
                m.item(text, hint);
            }
            // the recent files, after Open…
            if *text == "Open…" && !recent.is_empty() {
                m.separator();
                m.head("Recent");
                // (the latest three: the start page lists more)
                for p in recent.iter().take(RECENT_IN_MENU) {
                    let name = p
                        .file_stem()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    let dir = p
                        .parent()
                        .and_then(|d| d.file_name())
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    recent_picked.push((m.item(&name, &dir), p.clone()));
                }
            }
        }
    });
    if let Some((_, p)) = recent_picked.iter().find(|(k, _)| k.get()) {
        s.actions.push(Action::File(format!(
            "{}{}",
            files::OPEN_RECENT,
            p.to_string_lossy()
        )));
    } else if let Some(item) = picked {
        match item.as_str() {
            NEW_DIALOG => s.dialogs.new_project.show(&s.settings),
            SETTINGS => s.dialogs.settings.open = true,
            ABOUT => s.dialogs.about.open = true,
            PROJECT_SETTINGS => crate::shell::dialogs::open_project_settings(s),
            CANVAS_SIZE => s.dialogs.canvas.show(s.view.doc_w, s.view.doc_h),
            "Crop to selection" => s.actions.push(Action::Other(
                crate::shell::engine::canvas_size::CROP.into(),
            )),
            crate::shell::engine::colours::TO_P3
            | crate::shell::engine::colours::TO_SRGB
            | crate::shell::engine::colours::READ_AS_OTHER => s.actions.push(Action::Other(item)),
            START_PAGE => s.home.show_from_studio(),
            "Actions…" => s.actions_ui = true,
            _ => s.actions.push(Action::File(item)),
        }
    }
    let onion = s.onion;
    let rulers = s.settings.rulers;
    let navigator = s.settings.navigator;
    let split = s.split.is_some();
    let board = s.board.open;
    let pins = s.settings.note_pins;
    let reference = s.settings.reference.shown;
    let lay = s.settings.layout;
    let picked = f.menu(VIEW_MENU, |m| {
        for (text, hint) in VIEW_ITEMS {
            if text.is_empty() {
                m.separator();
            } else if *text == "Onion skin" {
                m.item(text, if onion { "✓" } else { "" });
            } else if *text == "Rulers" {
                m.item(text, if rulers { "✓" } else { "" });
            } else if *text == crate::shell::navigator_ui::ITEM {
                m.item(text, if navigator { "✓" } else { "" });
            } else if *text == crate::shell::views_ui::ITEM {
                m.item(text, if split { "✓" } else { "" });
            } else if *text == crate::shell::moodboard_ui::ITEM {
                m.item(text, if board { "✓" } else { "" });
            } else if *text == crate::shell::notes_ui::PINS {
                m.item(text, if pins { "✓" } else { "" });
            } else if *text == REFERENCE_SHOWN {
                m.item(text, if reference { "✓ Alt+R" } else { "Alt+R" });
            } else if [PANEL_SHOWN, TIMELINE_SHOWN, TOOLS_SHOWN].contains(text) {
                let on = match *text {
                    PANEL_SHOWN => lay.dock,
                    TIMELINE_SHOWN => lay.bottom,
                    _ => lay.rail,
                };
                m.item(text, if on { "✓" } else { "" });
            } else {
                m.item(text, hint);
            }
        }
    });
    match picked.as_deref() {
        Some("Onion skin") => s.onion = !s.onion,
        Some("Rulers") => s.settings.rulers = !s.settings.rulers,
        Some(crate::shell::navigator_ui::ITEM) => s.settings.navigator = !s.settings.navigator,
        Some(crate::shell::views_ui::ITEM) => crate::shell::views_ui::toggle(s),
        Some(crate::shell::moodboard_ui::ITEM) => crate::shell::moodboard_ui::toggle(s),
        Some(crate::shell::notes_ui::ITEM) => s.notes_ui.open = !s.notes_ui.open,
        Some(crate::shell::notes_ui::ADD) => {
            crate::shell::notes_ui::canvas_item(s, crate::shell::notes_ui::ADD);
        }
        Some(crate::shell::notes_ui::PINS) => s.settings.note_pins = !s.settings.note_pins,
        Some(REFERENCE_SHOWN) => crate::shell::refs::toggle(s),
        Some(PANEL_SHOWN) => s.settings.layout.dock = !s.settings.layout.dock,
        Some(TIMELINE_SHOWN) => s.settings.layout.bottom = !s.settings.layout.bottom,
        Some(TOOLS_SHOWN) => s.settings.layout.rail = !s.settings.layout.rail,
        Some(FULL_SCREEN) => s.actions.push(Action::Other(FULL_SCREEN.into())),
        // (the canvas's own menu's items, carried out there: `canvas::view_item`)
        Some(item) => s.header.view_item = Some(item.to_string()),
        None => {}
    }
    let picked = f.menu(HELP_MENU, |m| {
        for (text, hint) in HELP_ITEMS {
            if text.is_empty() {
                m.separator();
            } else {
                m.item(text, hint);
            }
        }
    });
    match picked.as_deref() {
        Some(HELP) => crate::shell::help_ui::open_here(s),
        Some(GUIDE) => crate::shell::guide::toggle(s),
        Some(TOURS) => s.tours_ui = true,
        Some(PRACTICE) => s.practice_ui = true,
        Some(SHORTCUTS) => {
            s.dialogs.settings.open = true;
            s.dialogs.settings.section = 3;
        }
        Some(ABOUT) => s.dialogs.about.open = true,
        _ => {}
    }
    s.header.layout = l;
    // "Save first?" (New or Open with unsaved changes), over the window
    files::popup::build(f, Rect::new(r.x, r.y, r.w, r.w * 0.6), s);
}

/// A text button in the nav (File, View): it opens its menu under it, and closes it when
/// clicked again.
fn menu_button(f: &mut Frame, s: &mut State, menu: &str, rect: Rect, text: &Laid) {
    let t = f.theme();
    let res = f.interact(id(&format!("{menu}/button")), rect);
    if res.hovered && f.pointer().pressed {
        s.header.open_at_press = f.is_open(menu);
    }
    if res.clicked && !s.header.open_at_press {
        f.open(menu, rect.x, rect.bottom() + 6.0);
    }
    let bg = if f.is_open(menu) || res.held {
        pressed()
    } else if res.hovered {
        tablist()
    } else {
        alpha(t.card, 0.0)
    };
    f.put(Quad::rect(rect.x, rect.y, rect.w, rect.h, bg).radius(12.0));
    put_centred(f, text, rect);
}

/// A 44 × 44 white button with an icon (Undo, Redo): true when clicked while enabled.
fn icon_button(
    f: &mut Frame,
    name: &str,
    rect: Rect,
    path: &str,
    tip: &str,
    enabled: bool,
) -> bool {
    let t = f.theme();
    let res = f.interact(id(name), rect);
    let bg = match (enabled, res.held, res.hovered) {
        (true, true, _) => pressed(),
        (true, false, true) => tablist(),
        _ => t.card,
    };
    f.put(Quad::rect(rect.x, rect.y, rect.w, rect.h, bg).radius(14.0));
    let fg = if enabled { t.ink } else { disabled() };
    f.icon(path, rect.x + 12.0, rect.y + 12.0, 20.0, fg);
    if res.hovered {
        f.tooltip(id(name), tip, rect);
    }
    enabled && res.clicked
}

/// A 44-tall filled button with text (Draw together, Export): true when clicked.
fn text_button(f: &mut Frame, name: &str, rect: Rect, text: &Laid, fill: [f32; 4]) -> bool {
    let t = f.theme();
    let res = f.interact(id(name), rect);
    let bg = if res.held {
        mix(fill, t.ink, 0.15)
    } else if res.hovered {
        mix(fill, t.ink, 0.07)
    } else {
        fill
    };
    f.put(Quad::rect(rect.x, rect.y, rect.w, rect.h, bg).radius(14.0));
    put_centred(f, text, rect);
    res.clicked
}

fn put_centred(f: &mut Frame, text: &Laid, rect: Rect) {
    f.put_text(
        text,
        rect.x + (rect.w - text.width) / 2.0,
        rect.y + (rect.h - text.height) / 2.0,
    );
}

pub(crate) fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// Drives the header and the tool column with simulated input, as the app would (for this
/// file's tests and the tool column's).
#[cfg(test)]
pub(crate) mod harness {
    use krayumi_gpu::{DmabufImage, Error, Gpu, Quad, Renderer2d};
    use krayumi_ui::ui::{Key, Rect, Ui};

    use crate::shell::layout;
    use crate::state::State;

    pub const W: f32 = 1440.0;
    pub const H: f32 = 900.0;

    /// (the renderer goes before the GPU it was made on: fields drop in order)
    pub struct Harness {
        pub r: Renderer2d,
        pub ui: Ui,
        pub s: State,
        pub gpu: Gpu,
    }

    impl Harness {
        /// None (and a note) without Vulkan.
        pub fn new() -> Option<Harness> {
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
            Some(Harness {
                r,
                ui,
                s: State::demo(),
                gpu,
            })
        }

        /// One pass of the header and the tool column (where the workspace has one).
        pub fn pass(&mut self) -> Option<Vec<Quad>> {
            let s = &mut self.s;
            self.ui.pass(&mut self.r, W, H, |f| {
                let reg = layout::regions(W, H, s.workspace);
                super::build(f, reg.header, s);
                if let Some(t) = reg.tools {
                    crate::shell::tools::build(f, t, s);
                }
            })
        }

        pub fn click(&mut self, x: f32, y: f32) {
            self.ui.pointer_moved(x, y);
            self.pass();
            self.ui.pointer_button(true);
            self.pass();
            self.ui.pointer_button(false);
            self.pass();
        }

        pub fn click_in(&mut self, r: Rect) {
            self.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
        }

        pub fn right_click(&mut self, x: f32, y: f32) {
            self.ui.pointer_moved(x, y);
            self.pass();
            self.ui.pointer_context();
            self.pass();
            // the first pass with the menu open marks its area
            self.pass();
        }

        pub fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
            self.ui.pointer_moved(from.0, from.1);
            self.pass();
            self.ui.pointer_button(true);
            self.pass();
            self.ui.pointer_moved(to.0, to.1);
            self.pass();
            self.ui.pointer_button(false);
            self.pass();
        }

        pub fn key(&mut self, name: &str, text: Option<&str>) {
            self.ui.key(Key {
                name: name.into(),
                text: text.map(Into::into),
                ctrl: false,
                shift: false,
                alt: false,
            });
        }

        /// One pass of the header alone in a window `w` wide (a half screen, say).
        pub fn pass_at(&mut self, w: f32) {
            let s = &mut self.s;
            self.ui.pass(&mut self.r, w, H, |f| {
                let reg = layout::regions(w, H, s.workspace);
                super::build(f, reg.header, s);
            });
        }

        /// Settled: a pass with no input draws nothing.
        pub fn idle(&mut self) -> bool {
            self.pass();
            self.pass().is_none()
        }

        /// What's on screen, as PNG in the `PP_SAVE` folder (if set).
        pub fn save(&mut self, name: &str) {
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
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&rgba).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::harness::Harness;
    use super::*;
    use crate::state::Workspace;

    /// The y of a menu item's middle: the menu opens at `top`; padding 6, items 32 tall,
    /// separators 9 (the toolkit's menu).
    fn item_y(top: f32, items: &[(&str, &str)], text: &str) -> f32 {
        let mut y = top + 6.0;
        for (t, _) in items {
            if t.is_empty() {
                y += 9.0;
            } else if *t == text {
                return y + 16.0;
            } else {
                y += 32.0;
            }
        }
        panic!("no item {text}");
    }

    #[test]
    fn header_lays_out_as_the_design() {
        let Some(mut h) = Harness::new() else { return };
        assert!(h.pass().is_some(), "the first pass draws");
        let l = h.s.header.layout;
        assert_eq!((l.mark.w, l.mark.h), (44.0, 44.0));
        assert_eq!((l.undo.w, l.undo.h, l.redo.w), (44.0, 44.0, 44.0));
        assert_eq!(l.tablist.h, 48.0);
        assert!(l.tabs.iter().take(4).all(|t| t.h == 40.0));
        assert!(l.file.right() < l.view.x && l.view.right() < l.tablist.x);
        assert!(l.tablist.right() < l.undo.x && l.undo.right() < l.redo.x);
        assert!(l.redo.right() < l.together.x && l.together.right() < l.export.x);
        assert!(l.export.right() < l.bug.x && (l.bug.w, l.bug.h) == (44.0, 44.0));
        assert!(
            (l.bug.right() - W_RIGHT).abs() < 0.01,
            "the bug is in the corner"
        );
        assert!(h.idle(), "idle: nothing drawn");
    }
    const W_RIGHT: f32 = super::harness::W - 16.0;

    #[test]
    fn tabs_switch_the_workspace() {
        let Some(mut h) = Harness::new() else { return };
        h.pass();
        for (i, w) in Workspace::ALL.into_iter().enumerate().rev() {
            let tab = h.s.header.layout.tabs[i];
            h.click_in(tab);
            assert_eq!(h.s.workspace, w, "the {} tab picks it", w.name());
        }
        assert!(h.idle());
    }

    #[test]
    fn twelve_workspaces_fit_the_header_their_names_cut_short() {
        let Some(mut h) = Harness::new() else { return };
        // (the five the app comes with, and seven of one's own)
        for i in 1..=7 {
            h.s.settings.workspaces.push(crate::settings::WorkspaceDef {
                id: format!("own-{i}"),
                name: format!("A workspace with a long name {i}"),
                base: "colour".into(),
                ..Default::default()
            });
        }
        assert_eq!(
            h.s.settings.workspaces.len(),
            crate::settings::MAX_WORKSPACES
        );
        h.pass();
        let l = h.s.header.layout;
        assert!(l.view.right() <= l.tablist.x && l.tablist.right() <= l.undo.x);
        for (i, t) in l.tabs.iter().enumerate() {
            assert!(t.w >= 20.0 && t.h == 40.0, "tab {i}: {t:?}");
            assert!(t.x >= l.tablist.x && t.right() <= l.tablist.right() + 0.5);
            if i > 0 {
                assert!(
                    l.tabs[i - 1].right() <= t.x,
                    "tabs {} and {i} overlap",
                    i - 1
                );
            }
        }
        // each name on one line, inside its tab
        let mut fits = Vec::new();
        let names: Vec<String> =
            h.s.settings
                .workspaces
                .iter()
                .map(|w| w.name.clone())
                .collect();
        h.ui.pass(&mut h.r, 400.0, 100.0, |f| {
            for (i, n) in names.iter().enumerate() {
                let s = Style::body(14.0, [0.0, 0.0, 0.0, 1.0]).weight(600);
                let one = f.lay_out("Ag", &s, None).height;
                let laid = fit(f, n, &s, l.tabs[i].w - 12.0);
                fits.push((laid.width <= l.tabs[i].w - 12.0, laid.height <= one + 0.5));
            }
        });
        assert!(fits.iter().all(|(w, h)| *w && *h), "{fits:?}");
        // the last one picked: one's own, in use
        h.click_in(l.tabs[11]);
        assert_eq!(h.s.settings.workspace, "own-7");
    }

    /// On half a screen (and narrower), the workspace tabs stay between Help and Undo:
    /// nothing covers the menus.
    #[test]
    fn the_workspace_tabs_never_cover_the_menus() {
        let Some(mut h) = Harness::new() else { return };
        for w in [2560.0, 1440.0, 1240.0, 1100.0, 1000.0] {
            h.pass_at(w);
            h.pass_at(w);
            let l = h.s.header.layout;
            assert!(
                l.tablist.x >= l.help.right(),
                "{w}: {:?} over Help {:?}",
                l.tablist,
                l.help
            );
            assert!(
                l.tablist.right() <= l.undo.x,
                "{w}: {:?} over Undo {:?}",
                l.tablist,
                l.undo
            );
        }
    }

    #[test]
    fn undo_and_redo_push_actions_when_they_can() {
        let Some(mut h) = Harness::new() else { return };
        h.s.can_undo = true;
        h.pass();
        let l = h.s.header.layout;
        h.click_in(l.undo);
        assert_eq!(h.s.actions, vec![Action::Undo]);
        h.s.actions.clear();
        // nothing to redo: Redo does nothing
        h.click_in(l.redo);
        assert!(h.s.actions.is_empty(), "{:?}", h.s.actions);
        h.s.can_redo = true;
        h.click_in(l.redo);
        assert_eq!(h.s.actions, vec![Action::Redo]);
        h.s.actions.clear();
        h.click_in(l.export);
        assert_eq!(h.s.actions, vec![Action::File("Export…".into())]);
        assert!(h.idle());
    }

    fn ctrl(h: &mut Harness, name: &str, shift: bool) {
        h.ui.key(krayumi_ui::ui::Key {
            name: name.into(),
            text: None,
            ctrl: true,
            shift,
            alt: false,
        });
        h.pass();
    }

    /// The title and the line under it follow the project; Ctrl+O, Ctrl+S, Ctrl+Shift+S,
    /// Ctrl+I and Ctrl+Q push the File menu's items; Ctrl+N opens New project, Ctrl+,
    /// Settings; the recent files are in the menu.
    #[test]
    fn the_project_in_the_header_and_its_shortcuts() {
        let Some(mut h) = Harness::new() else { return };
        h.s.project.name = "Fox chase".into();
        h.s.project.unsaved = true;
        h.pass();
        assert_eq!(h.s.header.title, "Fox chase");
        assert_eq!(h.s.header.subtitle, "Scene 1 · Cut 2 · unsaved");
        h.s.project.unsaved = false;
        h.pass();
        assert_eq!(h.s.header.subtitle, "Scene 1 · Cut 2 · saved");
        ctrl(&mut h, "n", false);
        assert!(h.s.actions.is_empty() && h.s.dialogs.new_project.open);
        ctrl(&mut h, "comma", false);
        assert!(h.s.dialogs.settings.open);
        for (k, shift, item) in [
            ("i", false, files::IMPORT),
            ("o", false, files::OPEN),
            ("s", false, files::SAVE),
            ("S", true, files::SAVE_AS),
            ("q", false, files::QUIT),
        ] {
            ctrl(&mut h, k, shift);
            assert_eq!(h.s.actions, vec![Action::File(item.into())], "{k}");
            h.s.actions.clear();
        }
        // the recent files, under Open…
        h.s.project.recent = vec![
            "/home/a/films/fox.ppstudio".into(),
            "/home/a/old/crow.ppstudio".into(),
        ];
        let file = h.s.header.layout.file;
        h.click_in(file);
        h.pass();
        h.save("header-file-menu-recent");
        let top = file.bottom() + 6.0;
        // New, Open…, a separator, the "Recent" head, then the files
        let crow = top + 6.0 + 32.0 * 2.0 + 9.0 + 26.0 + 32.0 + 16.0;
        h.click(file.x + 60.0, crow);
        assert_eq!(
            h.s.actions,
            vec![Action::File(format!(
                "{}/home/a/old/crow.ppstudio",
                files::OPEN_RECENT
            ))]
        );
        h.s.actions.clear();
        // and the items after them where they were, moved down
        h.click_in(file);
        h.pass();
        let save = item_y(top, FILE_ITEMS, "Save") + 9.0 + 26.0 + 64.0;
        h.click(file.x + 60.0, save);
        assert_eq!(h.s.actions, vec![Action::File("Save".into())]);
        assert!(h.idle());
    }

    fn save_first() -> files::Question {
        use krayumi_ui::ui::Kind;
        files::Question {
            title: "Save the changes to Ember first?".into(),
            detail: "Your changes are lost if you don’t save them.".into(),
            buttons: vec![
                ("Save".into(), files::CONFIRM_SAVE.into(), Kind::Primary),
                (
                    "Don’t save".into(),
                    files::CONFIRM_DISCARD.into(),
                    Kind::Secondary,
                ),
                ("Cancel".into(), files::CONFIRM_CANCEL.into(), Kind::Ghost),
            ],
            dismiss: files::CONFIRM_CANCEL.into(),
        }
    }

    /// "Save first?": Escape or a click outside cancels; its buttons answer.
    #[test]
    fn save_first_asks_and_answers() {
        let Some(mut h) = Harness::new() else { return };
        h.s.project.asking = Some(save_first());
        h.pass();
        h.pass();
        assert!(h.ui.overlay_open(), "the pop-up shows");
        h.save("header-save-first");
        h.key("Escape", None);
        h.pass();
        assert_eq!(
            h.s.actions,
            vec![Action::File(files::CONFIRM_CANCEL.into())]
        );
        h.s.actions.clear();
        // (the engine clears the question; ask again) a click outside cancels too
        h.s.project.asking = None;
        h.pass();
        h.s.project.asking = Some(save_first());
        h.pass();
        h.pass();
        assert!(h.ui.overlay_open());
        h.click(20.0, 880.0);
        h.pass();
        assert_eq!(
            h.s.actions,
            vec![Action::File(files::CONFIRM_CANCEL.into())]
        );
        h.s.actions.clear();
        h.s.project.asking = None;
        h.pass();
        // the buttons: Save, Don't save, Cancel along the bottom of the card
        for (i, answer) in [
            files::CONFIRM_SAVE,
            files::CONFIRM_DISCARD,
            files::CONFIRM_CANCEL,
        ]
        .into_iter()
        .enumerate()
        {
            h.s.project.asking = Some(save_first());
            h.pass();
            h.pass();
            let r = h.s.project.ask_buttons[i];
            h.click_in(r);
            assert_eq!(h.s.actions, vec![Action::File(answer.into())], "button {i}");
            assert!(!h.ui.overlay_open());
            h.s.actions.clear();
            h.s.project.asking = None;
            h.pass();
        }
        assert!(h.idle());
    }

    #[test]
    fn the_file_menu_opens_picks_and_closes() {
        let Some(mut h) = Harness::new() else { return };
        h.pass();
        let file = h.s.header.layout.file;
        h.click_in(file);
        assert!(h.ui.overlay_open(), "File opened its menu");
        h.pass();
        h.save("header-file-menu");
        let top = file.bottom() + 6.0;
        h.click(file.x + 60.0, item_y(top, FILE_ITEMS, "Save"));
        assert_eq!(h.s.actions, vec![Action::File("Save".into())]);
        assert!(!h.ui.overlay_open(), "picking closed it");
        h.s.actions.clear();

        // File again closes it; a click outside does too, and reaches nothing
        h.click_in(file);
        assert!(h.ui.overlay_open());
        h.click_in(file);
        assert!(!h.ui.overlay_open(), "File clicked again closed it");
        h.click_in(file);
        h.click(700.0, 600.0);
        assert!(!h.ui.overlay_open());
        assert!(h.s.actions.is_empty());

        // View: Onion skin flips it
        let view = h.s.header.layout.view;
        let onion = h.s.onion;
        h.click_in(view);
        h.pass();
        h.click(
            view.x + 60.0,
            item_y(view.bottom() + 6.0, VIEW_ITEMS, "Onion skin"),
        );
        assert_eq!(h.s.onion, !onion);
        assert!(h.idle());
    }
}
