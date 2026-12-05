//! The Help window (Help › Help…, F1): every feature by area, searchable. A card says what
//! the feature does, where it is (read from the app: the tool rail, the menus, the keys as
//! the user set them), how to use it, tips and related features. It opens on what you're
//! using: the current tool's card. (The catalogue: [`crate::shell::help`].)

use krayumi_gpu::Quad;
use krayumi_ui::text::Style;
use krayumi_ui::theme::alpha;
use krayumi_ui::ui::{Frame, Kind, Rect};

use crate::shell::help::{AREAS, Feature, catalogue};
use crate::shell::kit;
use crate::state::State;

/// The window's own state (in [`State`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HelpUi {
    pub open: bool,
    was: bool,
    /// the card showing (an entry's id)
    pub entry: Option<String>,
    pub search: String,
    /// the card's live preview
    pub player: crate::shell::demo::Player,
    /// the card the "where it is" preview plays for, and since when
    pub way_since: Option<(String, std::time::Instant)>,
    /// the list's areas unfolded (by id)
    pub unfolded: Vec<String>,
    /// the entry whose area was last unfolded for it (opening on an entry shows it)
    revealed: Option<String>,
}

impl HelpUi {
    /// Opens on entry `id` (None: as it was).
    pub fn show(&mut self, id: Option<&str>) {
        self.open = true;
        if let Some(id) = id {
            self.entry = Some(id.to_string());
            self.search.clear();
        }
    }
}

/// The entry for what's being used now: the current tool's.
pub fn context_entry(s: &State) -> Option<String> {
    let (name, _, _) = crate::shell::tools::tool_info(s.tool);
    catalogue()
        .covering(&format!("tool:{name}"))
        .next()
        .map(|f| f.id.clone())
}

/// Opens Help on what's being used (F1).
pub fn open_here(s: &mut State) {
    let id = context_entry(s);
    s.help.show(id.as_deref());
}

/// How well `f` answers `q` (0: not at all): its title first, then its keywords, summary
/// and steps; each word of the question must be found (a word may be a letter off).
pub fn score(f: &Feature, q: &str) -> u32 {
    let words: Vec<String> = q
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return 0;
    }
    let title = f.title.to_lowercase();
    let keys = f.keywords.join(" ").to_lowercase();
    let body = format!(
        "{} {} {} {} {} {}",
        f.summary,
        f.about.join(" "),
        f.how.join(" "),
        f.uses.join(" "),
        f.notes.join(" "),
        f.tips.join(" ")
    )
    .to_lowercase();
    let mut total = 0;
    for w in &words {
        let s = if title.starts_with(w.as_str()) {
            40
        } else if title.contains(w.as_str()) {
            30
        } else if keys.contains(w.as_str()) {
            20
        } else if body.contains(w.as_str()) {
            10
        } else if w.len() >= 4
            && title
                .split(|c: char| !c.is_alphanumeric())
                .chain(keys.split_whitespace())
                .any(|t| near(t, w))
        {
            8
        } else {
            return 0;
        };
        total += s;
    }
    total
}

/// Whether `a` and `b` are one letter apart (a letter changed, added, left out, or two
/// swapped).
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 || a.is_empty() {
        return false;
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        if i + 1 < a.len() && j + 1 < b.len() && a[i] == b[j + 1] && a[i + 1] == b[j] {
            i += 2;
            j += 2;
        } else if a.len() > b.len() {
            i += 1;
        } else if b.len() > a.len() {
            j += 1;
        } else {
            i += 1;
            j += 1;
        }
    }
    edits + (a.len() - i) + (b.len() - j) <= 1
}

/// The entries answering `q`, best first.
pub fn search(q: &str) -> Vec<&'static Feature> {
    let mut hits: Vec<(u32, &Feature)> = catalogue()
        .features
        .iter()
        .map(|f| (score(f, q), f))
        .filter(|h| h.0 > 0)
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits.into_iter().map(|h| h.1).collect()
}

const MAX: (f32, f32) = (1040.0, 720.0);
const LIST_W: f32 = 280.0;

pub fn window(f: &mut Frame, win: Rect, s: &mut State) {
    let mut open = s.help.open;
    let mut was = s.help.was;
    let size = (
        MAX.0.min(win.w - 48.0).max(560.0),
        MAX.1.min(win.h - 48.0).max(420.0),
    );
    let inner = kit::modal_content(win, size);
    let keys = s.settings.keys.clone();
    let mut pick: Option<String> = None;
    // the card's Show me (where the feature is, lit up)
    let show = s
        .help
        .entry
        .as_deref()
        .and_then(|id| catalogue().get(id))
        .and_then(|x| crate::shell::spotlight::plan(x, s));
    let mut show_me = false;
    let try_spot = s
        .help
        .entry
        .as_deref()
        .and_then(|id| catalogue().get(id))
        .and_then(|x| crate::shell::spotlight::try_it(x, s));
    let mut try_me = false;
    let practice = s
        .help
        .entry
        .as_deref()
        .and_then(crate::shell::tour::practice_for);
    let mut practise = false;
    // the card's live preview, played on to now
    let still = s.settings.reduce_motion;
    let preview: Option<Preview> = s
        .help
        .entry
        .as_deref()
        .and_then(|id| catalogue().get(id))
        .and_then(|x| x.demo.clone())
        .and_then(|d| {
            let g = s.help.player.play(&d, still)?;
            let (w, h) = g.0.size();
            Some(Preview {
                w,
                h,
                rgba: g.0.picture.clone(),
                pointer: g.0.pointer,
                caption: g.0.caption.clone(),
                ended: g.0.ended,
            })
        });
    let mut replay = false;
    // no demo: the way there, played (from when the card opened)
    let way = match (
        &preview,
        s.help.entry.as_deref().and_then(|id| catalogue().get(id)),
    ) {
        (None, Some(x)) => crate::shell::path_preview::way(x, s).map(|w| {
            let now = std::time::Instant::now();
            let since = match &s.help.way_since {
                Some((id, at)) if *id == x.id => *at,
                _ => {
                    s.help.way_since = Some((x.id.clone(), now));
                    now
                }
            };
            (w, now.duration_since(since).as_secs_f32())
        }),
        _ => None,
    };
    let h = &mut s.help;
    if h.entry.is_none() {
        h.entry = catalogue().features.first().map(|f| f.id.clone());
    }
    kit::modal(
        f,
        "dialog/help",
        &mut open,
        &mut was,
        win,
        size,
        "Help",
        |f| {
            let t = f.theme();
            let _ = f.alloc(0.0, inner.h);
            // ---- left: search, then the areas and their features (or what the search found)
            let left = Rect::new(inner.x, inner.y, LIST_W, inner.h);
            f.column_in(left, 8.0, |f| {
                f.text_field("help/search", &mut h.search, "Search help", LIST_W);
                // the card's area unfolded when the card is another (opened on it)
                if h.revealed != h.entry
                    && let Some(x) = h.entry.as_deref().and_then(|id| catalogue().get(id))
                {
                    if !h.unfolded.contains(&x.area) {
                        h.unfolded.push(x.area.clone());
                    }
                    h.revealed = h.entry.clone();
                }
                let list_h = inner.h - 52.0;
                if h.search.trim().is_empty() {
                    area_list(f, h, list_h, &mut pick);
                } else {
                    let found = search(&h.search);
                    if found.is_empty() {
                        let l = f.lay_out(
                            "Nothing found. Try another word.",
                            &Style::body(13.0, kit::subtle()),
                            Some(LIST_W),
                        );
                        let r = f.alloc(LIST_W, l.height);
                        f.put_text(&l, r.x, r.y);
                    }
                    let content = found.len() as f32 * (ROW_H + t.gap) + 8.0;
                    f.scroll_area("help/list", list_h, content, |f| {
                        for x in &found {
                            let r = f.alloc(LIST_W - 12.0, ROW_H);
                            if entry_row(f, r, &x.id, &x.title, h.entry.as_deref(), 1.0) {
                                pick = Some(x.id.clone());
                            }
                        }
                    });
                }
            });
            // ---- right: the card
            let right = Rect::new(
                inner.x + LIST_W + 24.0,
                inner.y,
                inner.w - LIST_W - 24.0,
                inner.h,
            );
            f.put(Quad::rect(right.x - 12.0, right.y, 1.0, right.h, t.line));
            let Some(x) = h.entry.as_deref().and_then(|id| catalogue().get(id)) else {
                return;
            };
            let cw = right.w - 16.0;
            // the card's buttons, right to left at its top
            let mut acts: Vec<(&'static str, &'static str, Kind)> = Vec::new();
            if show.is_some() {
                acts.push(("help/show-me", "Show me", Kind::Primary));
                if try_spot.is_some() {
                    acts.push(("help/try-it", "Try it", Kind::Secondary));
                }
                if practice.is_some() {
                    acts.push(("help/practice", "Practice", Kind::Secondary));
                }
            }
            let mut acted: Option<&'static str> = None;
            f.column_in(right, 10.0, |f| {
                let content = card_height(f, x, cw, &keys, &acts)
                    + preview.as_ref().map_or(0.0, |p| preview_height(f, p, cw))
                    + way.as_ref().map_or(0.0, |_| WAY_H + 12.0);
                f.scroll_area("help/card", right.h, content, |f| {
                    acted = card(
                        f,
                        x,
                        cw,
                        &keys,
                        &acts,
                        &mut pick,
                        preview.as_ref(),
                        &mut replay,
                        way.as_ref().map(|(w, t)| (w, *t, still)),
                    );
                });
            });
            match acted {
                Some("help/show-me") => show_me = true,
                Some("help/try-it") => try_me = true,
                Some("help/practice") => practise = true,
                _ => {}
            }
        },
    );
    let h = &mut s.help;
    if let Some(p) = pick {
        h.entry = Some(p);
    }
    h.open = open;
    h.was = was;
    if replay {
        s.help.player.restart();
    }
    // (a preview playing: the next frame soon)
    if s.help.open && (preview.is_some() || way.is_some()) && !still {
        f.again_at(std::time::Instant::now() + std::time::Duration::from_millis(33));
    }
    if practise && let Some((set, at)) = practice {
        f.close();
        s.help.was = false;
        crate::shell::tour::practise(s, set, at);
        return;
    }
    if try_me && let Some(spot) = try_spot {
        f.close();
        s.help.was = false;
        crate::shell::spotlight::start(s, spot);
        return;
    }
    if show_me && let Some(spot) = show {
        f.close();
        s.help.was = false;
        crate::shell::spotlight::start(s, spot);
    }
}

/// A row in the list.
const ROW_H: f32 = 32.0;
/// An area's heading in the list.
const HEAD_H: f32 = 36.0;
/// How long an area takes to fold or unfold (s).
const FOLD_SECS: f32 = 0.22;

/// The areas, each a heading that folds and unfolds (smoothly) the features in it: a
/// feature added later shows under its area's heading. Sets `pick` to a feature clicked.
fn area_list(f: &mut Frame, h: &mut HelpUi, list_h: f32, pick: &mut Option<String>) {
    let t = f.theme();
    let areas: Vec<(&str, &str, Vec<&Feature>)> = AREAS
        .iter()
        .map(|(id, name)| {
            let list: Vec<&Feature> = catalogue()
                .features
                .iter()
                .filter(|x| x.area == *id)
                .collect();
            (*id, *name, list)
        })
        .filter(|a| !a.2.is_empty())
        .collect();
    // how far each is open (0 to 1, eased)
    let open: Vec<f32> = areas
        .iter()
        .map(|(id, _, _)| {
            let to = if h.unfolded.iter().any(|u| u == id) {
                1.0
            } else {
                0.0
            };
            let v = f.eased(&format!("help/fold/{id}"), to, FOLD_SECS);
            v * v * (3.0 - 2.0 * v)
        })
        .collect();
    let body = |n: usize| n as f32 * (ROW_H + 2.0) + 4.0;
    // (as the column lays them out: each heading and its body, a gap after each)
    let gap = t.gap;
    let content: f32 = areas
        .iter()
        .zip(&open)
        .map(|(a, k)| {
            let shown = (body(a.2.len()) * k).round();
            let b = if shown < 1.0 { 4.0 } else { shown + 4.0 };
            HEAD_H + gap + b + gap
        })
        .sum::<f32>()
        + 8.0;
    let mut toggle: Option<&str> = None;
    f.scroll_area("help/list", list_h, content, |f| {
        for ((id, name, list), k) in areas.iter().zip(&open) {
            // the heading: the area's name, how many it has, a chevron that turns
            let r = f.alloc(LIST_W - 12.0, HEAD_H);
            let res = f.interact(krayumi_ui::ui::id(&format!("help/area/{id}")), r);
            if res.hovered {
                f.put(Quad::rect(r.x, r.y, r.w, r.h, alpha(t.ink, 0.05)).radius(10.0));
            }
            let chev = Rect::new(r.x + 10.0, r.y + (r.h - 10.0) / 2.0, 10.0, 10.0);
            chevron(f, chev, *k, kit::subtle());
            let l = f.lay_out(name, &Style::body(14.0, t.ink).weight(700), None);
            f.put_text(&l, r.x + 30.0, r.y + (r.h - l.height) / 2.0);
            let n = f.lay_out(
                &list.len().to_string(),
                &Style::body(12.0, kit::subtle()).weight(600),
                None,
            );
            f.put_text(&n, r.right() - 12.0 - n.width, r.y + (r.h - n.height) / 2.0);
            if res.clicked {
                toggle = Some(id);
            }
            // what's in it, revealed as it unfolds (sliding down, fading in)
            let full = body(list.len());
            let shown = (full * k).round();
            if shown < 1.0 {
                let _ = f.alloc(LIST_W - 12.0, 4.0);
                continue;
            }
            let bx = f.alloc(LIST_W - 12.0, shown + 4.0);
            let clip = Rect::new(bx.x - 2.0, bx.y, bx.w + 4.0, shown);
            let mark = f.here();
            let slide = (1.0 - k) * 14.0;
            for (i, x) in list.iter().enumerate() {
                let y = bx.y + 2.0 + i as f32 * (ROW_H + 2.0) - slide;
                if y > clip.bottom() {
                    break;
                }
                let row = Rect::new(bx.x + 12.0, y, bx.w - 12.0, ROW_H);
                // (only what's shown takes the pointer)
                if row.bottom() <= clip.bottom() + 0.5
                    && entry_row(f, row, &x.id, &x.title, h.entry.as_deref(), *k)
                {
                    *pick = Some(x.id.clone());
                } else if row.bottom() > clip.bottom() + 0.5 {
                    entry_look(
                        f,
                        row,
                        &x.title,
                        h.entry.as_deref() == Some(&x.id),
                        false,
                        *k,
                    );
                }
            }
            f.clip_from(mark, clip);
        }
    });
    if let Some(id) = toggle {
        if let Some(i) = h.unfolded.iter().position(|u| u == id) {
            h.unfolded.remove(i);
        } else {
            h.unfolded.push(id.to_string());
        }
    }
}

/// A chevron in `r`: pointing right when folded (`k` 0), down when open (1), turning between.
fn chevron(f: &mut Frame, r: Rect, k: f32, colour: [f32; 4]) {
    let a = k * std::f32::consts::FRAC_PI_2;
    let (c, s) = (a.cos(), a.sin());
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    // a ">" of two short strokes round the middle, turned by `a`
    let turn = |x: f32, y: f32| (cx + x * c - y * s, cy + x * s + y * c);
    let tip = turn(2.0, 0.0);
    for end in [turn(-2.0, -4.0), turn(-2.0, 4.0)] {
        f.put(Quad::segment(end, tip, 2.0, colour));
    }
}

/// `c` with its alpha times `k`.
fn fade(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * k]
}

/// A feature's row: clickable, lit when it's the card shown or hovered. Whether clicked.
fn entry_row(f: &mut Frame, r: Rect, eid: &str, title: &str, on: Option<&str>, k: f32) -> bool {
    let res = f.interact(krayumi_ui::ui::id(&format!("help/item/{eid}")), r);
    entry_look(f, r, title, on == Some(eid), res.hovered, k);
    res.clicked
}

fn entry_look(f: &mut Frame, r: Rect, title: &str, on: bool, hovered: bool, k: f32) {
    let t = f.theme();
    if on || hovered {
        f.put(
            Quad::rect(
                r.x,
                r.y,
                r.w,
                r.h,
                fade(if on { t.line } else { alpha(t.ink, 0.05) }, k),
            )
            .radius(10.0),
        );
    }
    let l = f.lay_out(
        title,
        &Style::body(14.0, fade(t.ink, k)).weight(if on { 700 } else { 500 }),
        None,
    );
    f.put_text(&l, r.x + 10.0, r.y + (r.h - l.height) / 2.0);
}

/// The card's buttons' height.
const PILL_H: f32 = 40.0;
/// Room under the heading, and under the summary (above what follows).
const HEAD_GAP: f32 = 0.0;
const SUMMARY_GAP: f32 = 6.0;

fn title_style(f: &Frame) -> Style {
    Style::display(26.0, f.theme().ink).weight(800)
}

fn summary_style(f: &Frame) -> Style {
    reading(f.theme().ink)
}

/// Line height of the card's reading text (a multiple of the size): room between the lines.
const LEADING: f32 = 1.6;
/// Extra room under each paragraph, step and bullet.
const ITEM_GAP: f32 = 6.0;

/// The card's reading text: body 15 with roomy lines.
fn reading(colour: [f32; 4]) -> Style {
    Style {
        line_height: LEADING,
        ..Style::body(15.0, colour)
    }
}

/// How wide the title may be: what the buttons leave.
fn title_width(f: &mut Frame, w: f32, acts: &[(&'static str, &'static str, Kind)]) -> f32 {
    let bw: f32 = acts.iter().map(|a| kit::pill_width(f, a.1) + 8.0).sum();
    (w - bw - 16.0).max(160.0)
}

/// The heading's height: the title's (wrapped beside the buttons), at least the buttons'.
fn head_height(
    f: &mut Frame,
    x: &Feature,
    w: f32,
    acts: &[(&'static str, &'static str, Kind)],
) -> f32 {
    let tw = title_width(f, w, acts);
    let st = title_style(f);
    f.lay_out(&x.title, &st, Some(tw)).height.max(PILL_H)
}

/// Section headings in the card.
fn section(f: &mut Frame, text: &str) {
    let l = f.lay_out(text, &Style::body(12.0, kit::subtle()).weight(700), None);
    let r = f.alloc(0.0, l.height + 4.0);
    f.put_text(&l, r.x, r.y + 4.0);
}

fn para(f: &mut Frame, text: &str, w: f32, x_off: f32, style: &Style) -> f32 {
    let l = f.lay_out(text, style, Some(w - x_off));
    let r = f.alloc(w, l.height + ITEM_GAP);
    f.put_text(&l, r.x + x_off, r.y);
    l.height
}

/// The card's height (laid out as [`card`] lays it out).
fn card_height(
    f: &mut Frame,
    x: &Feature,
    w: f32,
    keys: &crate::shell::shortcuts::Keymap,
    acts: &[(&'static str, &'static str, Kind)],
) -> f32 {
    let t = f.theme();
    let body = reading(t.ink);
    let mut hgt = head_height(f, x, w, acts) + 10.0 + HEAD_GAP + 10.0;
    hgt += f.lay_out(&x.summary, &summary_style(f), Some(w)).height
        + ITEM_GAP
        + 10.0
        + SUMMARY_GAP
        + 10.0;
    let chips = crate::shell::help::where_chips(&x.at, keys);
    hgt += 20.0 + chip_rows(f, &chips, w) * 40.0 + 10.0;
    if !x.about.is_empty() {
        hgt += 20.0;
        for p in &x.about {
            hgt += f.lay_out(p, &body, Some(w)).height + ITEM_GAP + 10.0;
        }
    }
    if !x.how.is_empty() {
        hgt += 20.0;
        for step in &x.how {
            hgt += f.lay_out(step, &body, Some(w - 34.0)).height + ITEM_GAP + 10.0;
        }
    }
    for list in [&x.uses, &x.notes, &x.tips] {
        if !list.is_empty() {
            hgt += 20.0;
            for b in list {
                hgt += f.lay_out(b, &body, Some(w - 22.0)).height + ITEM_GAP + 10.0;
            }
        }
    }
    if x.how.is_empty() {
        hgt += 40.0 + ITEM_GAP;
    }
    if !x.related.is_empty() {
        hgt += 20.0 + 54.0;
    }
    hgt + 24.0
}

/// How many rows the chips take `w` wide.
fn chip_rows(f: &mut Frame, chips: &[String], w: f32) -> f32 {
    let mut rows = 1.0;
    let mut x = 0.0;
    for c in chips {
        let cw = f
            .lay_out(c, &Style::body(13.0, [0.0; 4]).weight(600), None)
            .width
            + 24.0;
        if x > 0.0 && x + cw > w {
            rows += 1.0;
            x = 0.0;
        }
        x += cw + 8.0;
    }
    rows
}

/// The "where it is" preview's height in the card.
const WAY_H: f32 = 210.0;

/// A preview's frame, as the card shows it.
pub struct Preview {
    w: u32,
    h: u32,
    rgba: std::sync::Arc<Vec<u8>>,
    pointer: Option<(f32, f32, bool)>,
    caption: String,
    ended: bool,
}

/// The preview's size in a card `w` wide: (width, height of the picture).
fn preview_box(p: &Preview, w: f32) -> (f32, f32) {
    let k = (w / p.w as f32).min(240.0 / p.h as f32);
    (p.w as f32 * k, p.h as f32 * k)
}

fn preview_height(f: &mut Frame, p: &Preview, w: f32) -> f32 {
    let (_, h) = preview_box(p, w);
    let cap = f
        .lay_out(&p.caption, &Style::body(13.0, kit::subtle()), Some(w))
        .height;
    h + 8.0 + cap.max(16.0) + 16.0
}

/// The live preview: the demo's picture, the pointer where the hand is, its caption (with
/// ▶ when reduce motion stopped it).
fn preview(f: &mut Frame, p: &Preview, w: f32, replay: &mut bool) {
    let t = f.theme();
    let (pw, ph) = preview_box(p, w);
    let r = f.alloc(w, ph);
    let pic = Rect::new(r.x, r.y, pw, ph);
    f.picture("help/demo", p.w, p.h, &p.rgba, pic);
    f.put(Quad::rect(pic.x, pic.y, pic.w, pic.h, [0.0; 4]).border(1.0, t.line));
    if let Some((x, y, down)) = p.pointer.filter(|_| !p.ended) {
        let (sx, sy) = (pic.x + x / p.w as f32 * pw, pic.y + y / p.h as f32 * ph);
        if down {
            f.put(Quad::rect(sx - 14.0, sy - 14.0, 28.0, 28.0, alpha(t.coral, 0.25)).radius(14.0));
        }
        f.put(
            Quad::rect(
                sx - 7.0,
                sy - 7.0,
                14.0,
                14.0,
                if down { t.coral } else { t.card },
            )
            .radius(7.0)
            .border(2.0, t.ink),
        );
    }
    if p.ended {
        let bw = kit::pill_width(f, "▶ Play");
        if kit::pill(
            f,
            "help/demo-play",
            Rect::new(pic.right() - bw - 10.0, pic.bottom() - 50.0, bw, 40.0),
            "▶ Play",
            Kind::Secondary,
            true,
        ) {
            *replay = true;
        }
    }
    let cap = f.lay_out(&p.caption, &Style::body(13.0, kit::subtle()), Some(w));
    let r = f.alloc(w, cap.height.max(16.0));
    f.put_text(&cap, r.x, r.y);
}

#[allow(clippy::too_many_arguments)]
fn card(
    f: &mut Frame,
    x: &Feature,
    w: f32,
    keys: &crate::shell::shortcuts::Keymap,
    acts: &[(&'static str, &'static str, Kind)],
    pick: &mut Option<String>,
    shown: Option<&Preview>,
    replay: &mut bool,
    way: Option<(&crate::shell::path_preview::Way, f32, bool)>,
) -> Option<&'static str> {
    let t = f.theme();
    let body = reading(t.ink);
    // the heading: the title, its buttons beside it (centred on it), room under them
    let mut acted = None;
    let (st, tw) = (title_style(f), title_width(f, w, acts));
    let tl = f.lay_out(&x.title, &st, Some(tw));
    let hh = head_height(f, x, w, acts);
    let r = f.alloc(w, hh);
    f.put_text(&tl, r.x, r.y + (hh - tl.height) / 2.0);
    let mut bx = r.right();
    for (name, label, kind) in acts {
        let bw = kit::pill_width(f, label);
        bx -= bw;
        let b = Rect::new(bx, r.y + (hh - PILL_H) / 2.0, bw, PILL_H);
        if kit::pill(f, name, b, label, *kind, true) {
            acted = Some(*name);
        }
        bx -= 8.0;
    }
    let _ = f.alloc(w, HEAD_GAP);
    para(f, &x.summary, w, 0.0, &summary_style(f));
    let _ = f.alloc(w, SUMMARY_GAP);
    if let Some(p) = shown {
        preview(f, p, w, replay);
    }
    if let Some((way, t, still)) = way {
        let r = f.alloc(w, WAY_H);
        let pw = w.min(WAY_H * 360.0 / 220.0 * 1.15);
        crate::shell::path_preview::draw(f, Rect::new(r.x, r.y, pw, WAY_H), way, t, still);
    }
    // where it is
    section(f, "WHERE");
    let chips = crate::shell::help::where_chips(&x.at, keys);
    let rows = chip_rows(f, &chips, w);
    let area = f.alloc(w, rows * 40.0);
    let (mut cx, mut cy) = (area.x, area.y);
    for c in &chips {
        let l = f.lay_out(c, &Style::body(13.0, t.ink).weight(600), None);
        let cw = l.width + 24.0;
        if cx > area.x && cx + cw > area.x + w {
            cx = area.x;
            cy += 40.0;
        }
        f.put(Quad::rect(cx, cy, cw, 32.0, t.line).radius(16.0));
        f.put_text(&l, cx + 12.0, cy + (32.0 - l.height) / 2.0);
        cx += cw + 8.0;
    }
    if !x.about.is_empty() {
        section(f, "HOW IT WORKS");
        for p in &x.about {
            para(f, p, w, 0.0, &body);
        }
    }
    if !x.how.is_empty() {
        section(f, "HOW TO USE IT");
        for (i, step) in x.how.iter().enumerate() {
            let hgt = f.lay_out(step, &body, Some(w - 34.0)).height;
            let r = f.alloc(w, hgt + ITEM_GAP);
            f.put(Quad::rect(r.x, r.y + 1.0, 22.0, 22.0, t.coral).radius(11.0));
            let n = f.lay_out(
                &(i + 1).to_string(),
                &Style::body(12.0, t.on_coral).weight(700),
                None,
            );
            f.put_text(
                &n,
                r.x + (22.0 - n.width) / 2.0,
                r.y + 1.0 + (22.0 - n.height) / 2.0,
            );
            let l = f.lay_out(step, &body, Some(w - 34.0));
            f.put_text(&l, r.x + 34.0, r.y);
        }
    }
    for (head, list) in [
        ("GOOD FOR", &x.uses),
        ("GOOD TO KNOW", &x.notes),
        ("TIPS", &x.tips),
    ] {
        if list.is_empty() {
            continue;
        }
        section(f, head);
        for b in list {
            let hgt = f.lay_out(b, &body, Some(w - 22.0)).height;
            let r = f.alloc(w, hgt + ITEM_GAP);
            f.put(Quad::rect(r.x + 4.0, r.y + 9.0, 6.0, 6.0, t.ink).radius(3.0));
            let l = f.lay_out(b, &body, Some(w - 22.0));
            f.put_text(&l, r.x + 22.0, r.y);
        }
    }
    if x.how.is_empty() {
        para(
            f,
            "The steps for this are being written.",
            w,
            0.0,
            &Style::body(13.0, kit::subtle()),
        );
    }
    if !x.related.is_empty() {
        section(f, "SEE ALSO");
        f.row(44.0, |f| {
            for r in &x.related {
                if let Some(rf) = catalogue().get(r)
                    && f.button(&format!("help/related/{r}"), &rf.title, Kind::Secondary)
                        .clicked
                {
                    *pick = Some(r.clone());
                }
            }
        });
    }
    acted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_by_title_keyword_and_a_letter_off() {
        assert_eq!(search("brush")[0].id, "tool.brush");
        assert_eq!(search("bucket")[0].id, "tool.fill", "a keyword");
        assert_eq!(search("erasr")[0].id, "tool.eraser", "a letter left out");
        assert_eq!(search("smugde")[0].id, "tool.smudge", "two letters swapped");
        assert!(search("zzqqxx").is_empty());
        assert!(search("onion skin").iter().any(|f| f.id == "anim.onion"));
    }

    #[test]
    fn f1_opens_on_the_tool_in_use() {
        let mut s = State::demo();
        s.tool = crate::state::Tool::Gradient;
        open_here(&mut s);
        assert!(s.help.open);
        assert_eq!(s.help.entry.as_deref(), Some("tool.gradient"));
    }

    #[test]
    fn where_shows_the_keys_as_set() {
        use crate::shell::help::where_chips;
        let mut keys = crate::shell::shortcuts::defaults();
        let at = vec!["tool:Brush".to_string(), "key:brush".to_string()];
        assert_eq!(where_chips(&at, &keys), ["Tool rail › Brush", "B · Brush"]);
        keys.insert("brush".into(), "Ctrl+B".into());
        assert_eq!(where_chips(&at, &keys)[1], "Ctrl+B · Brush");
        let at = vec!["window:Export".to_string(), "file:Export…".to_string()];
        assert_eq!(where_chips(&at, &keys), ["File › Export…"]);
    }
}
