//! The canvas card: the white card the drawing sits in, and what's drawn over the drawing
//! (the design's pill and corner chip, review note pins) and its right-click menu.

use krayumi_gpu::Quad;
use krayumi_ui::text::Style;
use krayumi_ui::ui::{Frame, Rect, id};

use crate::shell::engine::frames::cuts::Camera;
use crate::shell::view::View;
use crate::state::{Action, State, Tool, Workspace};

// (the theme's colours: light or dark, as Settings says)
fn desk() -> [f32; 4] {
    krayumi_ui::theme::current().desk
}
fn label() -> [f32; 4] {
    krayumi_ui::theme::current().label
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

const MENU: &str = "canvas/menu";
const SETTINGS: &str =
    "M4 7h10M18 7h2M4 17h4M12 17h8M16 5a2 2 0 1 0 0.01 0ZM10 15a2 2 0 1 0 0.01 0Z";

/// The card and the document in it, through the view. Returns the document's area (the
/// card inside its edge), where the view is measured from.
pub fn card(f: &mut Frame, r: Rect, s: &mut State) -> Rect {
    let t = f.theme();
    f.put(Quad::rect(r.x, r.y, r.w, r.h, t.card).radius(24.0));
    let inner = r.inset(12.0);
    s.view.follow(inner);
    // smooth zoom: a step a pass until it's there
    if s.view.glide_step(inner) {
        f.again_at(std::time::Instant::now() + std::time::Duration::from_millis(6));
    }
    // playing through a camera: only what's inside it shows, fitted to the card
    if let Some((v, cam)) = play_view(s, inner) {
        played(f, r, inner, s, v, cam);
        return inner;
    }
    let v = s.view;
    // (how it looks, the pixels being moved too: they're part of the picture)
    let (look, squint, vision) = (s.look.shader(), s.look.squint, s.look.vision.index());
    // the whole card shows the view (the desk round the document), its corners rounded
    f.put(
        Quad::canvas(
            [r.x, r.y, r.w, r.h],
            v.inverse_affine(inner, 1.0),
            [v.doc_w as f32, v.doc_h as f32],
            desk(),
            v.zoom >= 2.0,
        )
        .radius(24.0)
        .look(look, squint)
        .vision(vision),
    );
    // wrap-around: the picture again on every side, so the tile's seams show joined
    if s.tooling.guides.wrap {
        let m = v.inverse_affine(inner, 1.0);
        let (w, h) = (v.doc_w as f32, v.doc_h as f32);
        for (dx, dy) in [
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
        ] {
            let mut n = m;
            n[4] -= dx * w;
            n[5] -= dy * h;
            f.put(
                Quad::canvas([r.x, r.y, r.w, r.h], n, [w, h], [0.0; 4], v.zoom >= 2.0)
                    .radius(24.0)
                    .look(look, squint)
                    .vision(vision),
            );
        }
    }
    // pixels being moved, over the document (the GPU moves them; nothing is redrawn):
    // distorted or warped, in projective pieces
    if let Some(mv) = s.moving
        && mv.shape != crate::shell::view::MoveShape::Plain
    {
        for (rect, h, src) in v.moving_pieces(inner, r, &mv) {
            f.put(
                Quad::second_projective(rect, h, src, [mv.w as f32, mv.h as f32], v.zoom >= 2.0)
                    .look(look, squint)
                    .vision(vision),
            );
        }
    } else if let Some(mv) = s.moving
        && let Some(map) = v.moving_affine(inner, 1.0, &mv)
    {
        f.put(
            Quad::canvas(
                [r.x, r.y, r.w, r.h],
                map,
                [mv.w as f32, mv.h as f32],
                [0.0; 4],
                v.zoom >= 2.0,
            )
            .radius(24.0)
            .second()
            .look(look, squint)
            .vision(vision),
        );
    }
    inner
}

/// While playing, the view that fits the camera in the card (upright, unflipped), and the
/// camera: the whole scene playing (every cut through its camera, the whole canvas for a cut
/// with none), or this cut when it has a camera. None: the view as it is.
pub fn play_view(s: &State, inner: Rect) -> Option<(View, Camera)> {
    if !s.playing {
        return None;
    }
    let cam = match &s.cuts.fx {
        Some(fx) => fx.camera,
        None => {
            let c = s.cuts.open_cut().camera?;
            Camera::of(Some(c), s.view.doc_w, s.view.doc_h)
        }
    };
    let margin = 24.0;
    let zoom = ((inner.w - 2.0 * margin).max(1.0) / cam.w as f32)
        .min((inner.h - 2.0 * margin).max(1.0) / cam.h as f32);
    let v = View {
        zoom,
        angle: 0.0,
        flip: false,
        pan: (
            (s.view.doc_w as f32 / 2.0 - (cam.x + cam.w / 2.0) as f32) * zoom,
            (s.view.doc_h as f32 / 2.0 - (cam.y + cam.h / 2.0) as f32) * zoom,
        ),
        fitted: false,
        ..s.view
    };
    Some((v, cam))
}

/// The frame playing through its camera: the desk round it, the camera's part of the canvas,
/// and over it a transition's darkening, white or held picture (a dissolve).
fn played(f: &mut Frame, r: Rect, inner: Rect, s: &State, v: View, cam: Camera) {
    f.put(Quad::rect(r.x, r.y, r.w, r.h, desk()).radius(24.0));
    let a = v.to_screen(inner, cam.x as f32, cam.y as f32);
    let b = v.to_screen(inner, (cam.x + cam.w) as f32, (cam.y + cam.h) as f32);
    let rr = [a.0, a.1, b.0 - a.0, b.1 - a.1];
    // (as it looks: grey, notan, a colour-blindness preview; playback too)
    f.put(
        Quad::canvas(
            rr,
            v.inverse_affine(inner, 1.0),
            [v.doc_w as f32, v.doc_h as f32],
            desk(),
            v.zoom >= 2.0,
        )
        .look(s.look.shader(), s.look.squint)
        .vision(s.look.vision.index()),
    );
    let Some(fx) = &s.cuts.fx else {
        return;
    };
    if let Some((held, alpha)) = &fx.held {
        // the held frame through its own camera, fitted in this one's place
        let hc = held.camera;
        let ([x, y, w, h], _) = hc.place((rr[2] as f64, rr[3] as f64));
        let (x, y) = (x + rr[0] as f64, y + rr[1] as f64);
        let kx = held.w as f64 / v.doc_w as f64;
        let ky = held.h as f64 / v.doc_h as f64;
        let (sx, sy) = (hc.w / w, hc.h / h);
        let map = [
            (sx * kx) as f32,
            0.0,
            0.0,
            (sy * ky) as f32,
            ((hc.x - x * sx) * kx) as f32,
            ((hc.y - y * sy) * ky) as f32,
        ];
        f.put(
            Quad::canvas(
                [x as f32, y as f32, w as f32, h as f32],
                map,
                [held.w as f32, held.h as f32],
                [0.0; 4],
                false,
            )
            .second_faded(*alpha),
        );
    }
    if let Some(d) = fx.dim {
        f.put(Quad::rect(
            rr[0],
            rr[1],
            rr[2],
            rr[3],
            [0.0, 0.0, 0.0, 1.0 - d],
        ));
    }
    if let Some(w) = fx.white {
        f.put(Quad::rect(rr[0], rr[1], rr[2], rr[3], [1.0, 1.0, 1.0, w]));
    }
}

/// The rulers: a strip along the card's top and left, numbered in Settings' units.
fn rulers(f: &mut Frame, card: Rect, s: &State) {
    use crate::shell::engine::tools::guides::ruler_ticks;
    let t = f.theme();
    let inner = card.inset(12.0);
    let v = s.view;
    let (x0, y0) = v.to_screen(inner, 0.0, 0.0);
    let (x1, y1) = v.to_screen(inner, 1.0, 1.0);
    let (sx, sy) = (x1 - x0, y1 - y0);
    const W: f32 = 20.0;
    let (unit, ppi) = (s.settings.units.as_str(), s.settings.ppi);
    let bg = krayumi_ui::theme::alpha(t.card, 0.92);
    f.put(Quad::rect(inner.x, inner.y, inner.w, W, bg));
    f.put(Quad::rect(inner.x, inner.y, W, inner.h, bg));
    let ink = krayumi_ui::theme::alpha(t.ink, 0.7);
    for (at, label) in ruler_ticks(x0 - inner.x, sx, inner.w, unit, ppi, 60.0) {
        let x = inner.x + at;
        if x < inner.x + W {
            continue;
        }
        let h = if label.is_some() { W * 0.6 } else { W * 0.3 };
        f.put(Quad::rect(x, inner.y + W - h, 1.0, h, ink));
        if let Some(l) = label {
            let lt = f.lay_out(&l, &Style::body(10.0, ink).weight(600), None);
            f.put_text(&lt, x + 3.0, inner.y + 1.0);
        }
    }
    for (at, label) in ruler_ticks(y0 - inner.y, sy, inner.h, unit, ppi, 60.0) {
        let y = inner.y + at;
        if y < inner.y + W {
            continue;
        }
        let w = if label.is_some() { W * 0.6 } else { W * 0.3 };
        f.put(Quad::rect(inner.x + W - w, y, w, 1.0, ink));
        if let Some(l) = label {
            let lt = f.lay_out(&l, &Style::body(10.0, ink).weight(600), None);
            f.put_text(&lt, inner.x + 2.0, y + 2.0);
        }
    }
}

/// What the pill says (for the checks).
#[cfg(test)]
pub fn pill_of(s: &State) -> (String, String, &'static str) {
    pill(s)
}

/// What the pill says in each workspace: its title, its line, its button's name.
fn pill(s: &State) -> (String, String, &'static str) {
    // the selection tools: which, and how they select
    let t = &s.tooling;
    let mode = ["New", "Add", "Subtract", "Intersect"][t.select_mode.min(3) as usize];
    match s.tool {
        Tool::Select => {
            let shape = if t.ellipse {
                "Ellipse select"
            } else {
                "Rectangle select"
            };
            return (shape.into(), mode.into(), "Selection settings");
        }
        Tool::Wand => {
            return (
                "Magic wand".into(),
                format!(
                    "{mode} · {}%{}",
                    (t.wand_tolerance * 100.0).round(),
                    if t.wand_contiguous {
                        ""
                    } else {
                        " · colour range"
                    }
                ),
                "Selection settings",
            );
        }
        Tool::Lasso if s.workspace != Workspace::Colour => {
            return ("Lasso select".into(), mode.into(), "Selection settings");
        }
        Tool::Lasso => {
            let how = if t.lasso_erase { "erase" } else { "fill" };
            let more = [
                (t.lasso_smoothing > 0.0)
                    .then(|| format!("smoothing {}%", (t.lasso_smoothing * 100.0).round())),
                t.lasso_hard.then(|| "hard edges".to_string()),
            ];
            let mut how = vec![how.to_string()];
            how.extend(more.into_iter().flatten());
            return ("Lasso fill".into(), how.join(" · "), "Lasso fill settings");
        }
        Tool::Smudge => {
            return (
                format!(
                    "Smudge · {}",
                    crate::shell::engine::brushes::name(s.paint_brush())
                ),
                format!("strength {}%", (t.smudge_strength * 100.0).round()),
                "Smudge settings",
            );
        }
        Tool::Clone => {
            let how = if t.clone_from.is_none() || t.clone_setting {
                "Alt+click to set the source".to_string()
            } else {
                [
                    t.clone_aligned.then_some("aligned"),
                    t.clone_all_layers.then_some("all layers"),
                    t.clone_heal.then_some("heal"),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
            };
            return ("Clone".into(), how, "Clone settings");
        }
        Tool::Text => {
            let st = t.text.as_ref().map_or(&t.text_style, |x| &x.spec);
            let how = format!(
                "{} · {} px{}{}",
                st.font,
                st.size.round(),
                if st.bold { " · bold" } else { "" },
                if st.italic { " · italic" } else { "" }
            );
            return ("Text".into(), how, "Text settings");
        }
        Tool::Lines => {
            let n = t.line_sel.as_ref().map_or(0, |x| x.ids.len());
            let how = if n == 0 {
                "Tap a line, or drag a box · Shift: add".to_string()
            } else {
                format!(
                    "{n} line{} picked · drag to move, corners to scale",
                    if n == 1 { "" } else { "s" }
                )
            };
            return ("Select line".into(), how, "Select line settings");
        }
        Tool::Measure => {
            let how = t
                .measure
                .map(crate::shell::engine::tools::measure_text)
                .unwrap_or_else(|| "Drag to measure · Shift: 15° steps".into());
            // (no settings: no button)
            return ("Measure".into(), how, "");
        }
        Tool::Pen => {
            let n = t.pen.anchors.len();
            let how = match n {
                0 => "Click for corners, drag for curves".to_string(),
                _ if t.pen.closed => format!("{n} points, closed · Enter: stroke"),
                _ => format!("{n} point{} · Enter: stroke", if n == 1 { "" } else { "s" }),
            };
            return ("Pen path".into(), how, "Pen path settings");
        }
        Tool::Gradient => {
            return (
                if t.gradient_radial {
                    "Radial gradient"
                } else {
                    "Linear gradient"
                }
                .into(),
                if t.gradient_end.is_some() {
                    "to a colour · Shift: 45° steps"
                } else {
                    "to see-through · Shift: 45° steps"
                }
                .into(),
                "Gradient settings",
            );
        }
        Tool::Liquify => {
            return (
                "Liquify".into(),
                format!(
                    "size {} · strength {}%",
                    t.liquify_size.round(),
                    (t.liquify_strength * 100.0).round()
                ),
                "Liquify settings",
            );
        }
        Tool::Transform => {
            use crate::shell::view::MoveShape;
            let how = match t.transform.map(|b| b.shape) {
                Some(MoveShape::Distort(_)) => "Distort: drag a corner",
                Some(MoveShape::Warp(_)) => "Warp: drag the grid's points",
                Some(MoveShape::Plain) => "Move, scale, turn · Ctrl+drag a corner: distort",
                None => "Nothing to move",
            };
            return ("Transform".into(), how.into(), "Transform settings");
        }
        _ => {}
    }
    match s.workspace {
        Workspace::Colour => (
            format!("Fill: {}", s.colour_name),
            "close gaps 3 px".into(),
            "Fill settings",
        ),
        Workspace::Review => (
            format!("{} · take 3", s.cut_name),
            "sent for review today".into(),
            "Review settings",
        ),
        _ => {
            let brush = crate::shell::engine::brushes::name(s.paint_brush());
            (
                brush,
                format!(
                    "{} · {}%",
                    crate::shell::engine::brushes::size_text(s.brush_px()),
                    s.panel.opacity.round()
                ),
                "Brush settings",
            )
        }
    }
}

/// The corner chip's text.
fn corner(s: &State) -> String {
    match s.workspace {
        Workspace::Colour => format!("Drawing {} of {}", s.drawing + 1, s.drawings),
        Workspace::Review => {
            let n = s.notes.iter().filter(|n| n.frame == s.frame).count();
            format!("{n} note{} on this frame", if n == 1 { "" } else { "s" })
        }
        Workspace::Draw | Workspace::Animate | Workspace::Everything if s.onion => {
            // as the engine shows it (frames::onion_entries)
            let o = &s.settings.onion;
            let mut t = format!("Onion skin: {} before · {} after", o.before, o.after);
            if o.all_layers() {
                t.push_str(" · every layer");
            }
            if o.keys_only {
                t.push_str(" · keys");
            }
            t
        }
        _ => "Onion skin off".into(),
    }
}

/// Over the drawing: the pill (top left), the corner chip (top right), the review pins,
/// and the right-click menu.
pub fn overlays(f: &mut Frame, card: Rect, s: &mut State) {
    let t = f.theme();
    // the header's View menu: its view items are this card's
    if let Some(item) = s.header.view_item.take() {
        view_item(s, card, &item);
    }
    // rulers along the top and the left (while the view isn't turned), in Settings' units
    if s.settings.rulers && s.view.angle.abs() < 1e-4 {
        rulers(f, card, s);
    }
    // the pill
    let (title, line, button) = pill(s);
    let tl = f.lay_out(&title, &Style::display(15.0, t.ink).weight(600), None);
    let ll = f.lay_out(&line, &Style::body(13.0, subtle()).weight(600), None);
    let h = 44.0;
    let has_button = !button.is_empty();
    let w = 14.0 + tl.width + 8.0 + ll.width + if has_button { 8.0 + 32.0 + 8.0 } else { 14.0 };
    let (x, y) = (card.x + 16.0, card.y + 14.0);
    f.put(Quad::rect(x, y, w, h, paper()).radius(h / 2.0));
    // (a press on the pill is its own: its button, never a dot under it)
    s.canvas_ui.push(Rect::new(x, y, w, h));
    f.put_text(&tl, x + 14.0, y + (h - tl.height) / 2.0);
    f.put_text(&ll, x + 14.0 + tl.width + 8.0, y + (h - ll.height) / 2.0);
    let b = Rect::new(x + w - 8.0 - 32.0, y + 6.0, 32.0, 32.0);
    let res = if has_button {
        f.interact(id("canvas/pill"), b)
    } else {
        Default::default()
    };
    if has_button {
        f.put(
            Quad::rect(
                b.x,
                b.y,
                b.w,
                b.h,
                if res.hovered { tablist() } else { t.card },
            )
            .radius(16.0),
        );
        f.icon_stroked(SETTINGS, b.x + 7.0, b.y + 7.0, 18.0, t.ink, 2.2);
    }
    if res.clicked {
        s.actions.push(Action::Other(button.into()));
    }
    if res.hovered {
        f.tooltip(id("canvas/pill"), button, b);
    }
    // the corner chip
    let cl = f.lay_out(&corner(s), &Style::body(13.0, label()).weight(600), None);
    let (cw, ch) = (cl.width + 28.0, cl.height + 16.0);
    let cx = card.right() - 16.0 - cw;
    f.put(Quad::rect(cx, card.y + 14.0, cw, ch, paper()).radius(ch / 2.0));
    f.put_text(&cl, cx + 14.0, card.y + 22.0);
    // review: the Comment button (as a review tool's: on, a click on the drawing leaves
    // a note right there), and pins for the notes on this frame where they were left
    // (every workspace: the pins while View › Note pins is on, and a note being left)
    let in_review = s.workspace == Workspace::Review;
    if in_review || s.settings.note_pins || s.panel.commenting {
        // (comment mode's area first: the button and pins over it, interacted later, win)
        let area = s
            .panel
            .commenting
            .then(|| f.interact(id("canvas/comment-area"), card));
        if in_review {
            comment_button(f, card, cx, s);
        }
        let shown = in_review || s.settings.note_pins;
        let here: Vec<usize> = (0..s.notes.len())
            .filter(|&i| shown && crate::shell::notes_ui::shows_on(&s.notes[i], s.frame))
            .collect();
        let mut spread = 0;
        for &i in &here {
            // (its tip, the square corner, on the place it was left; an older note with no
            // place: spread over the card)
            let (px, py) = match s.notes[i].at {
                Some((dx, dy)) => {
                    let (sx, sy) = s.view.to_screen(card, dx, dy);
                    (sx, sy - 32.0)
                }
                None => {
                    let k = spread as f32;
                    spread += 1;
                    (
                        card.x + card.w * (0.53 + 0.1 * k),
                        card.y + card.h * (0.38 + 0.32 * k),
                    )
                }
            };
            if !card.contains(px + 16.0, py + 16.0) {
                continue;
            }
            let r = Rect::new(px, py, 32.0, 32.0);
            s.canvas_ui.push(r);
            let res = f.interact(id(&format!("canvas/pin/{i}")), r);
            f.put(
                Quad::rect(r.x, r.y + 4.0, 32.0, 32.0, [0.09, 0.09, 0.1, 0.25])
                    .radius(16.0)
                    .shadow(6.0),
            );
            // a speech-bubble pin: round, with its bottom-left corner square
            f.put(Quad::rect(r.x, r.y, 32.0, 32.0, t.card).radius(16.0));
            f.put(Quad::rect(r.x, r.y + 16.0, 16.0, 16.0, t.card).radius(4.0));
            // (a note dealt with: faded)
            let pc = if s.notes[i].resolved {
                krayumi_ui::theme::alpha(s.notes[i].colour, 0.35)
            } else {
                s.notes[i].colour
            };
            f.put(Quad::rect(r.x + 3.0, r.y + 3.0, 26.0, 26.0, pc).radius(13.0));
            f.put(Quad::rect(r.x + 3.0, r.y + 16.0, 13.0, 13.0, pc).radius(2.0));
            let n = f.lay_out(
                &(i + 1).to_string(),
                &Style::body(13.0, t.card).weight(700),
                None,
            );
            f.put_text(
                &n,
                r.x + (32.0 - n.width) / 2.0,
                r.y + (32.0 - n.height) / 2.0,
            );
            if res.clicked {
                s.panel.note = Some(i);
                if !s.notes[i].whole {
                    s.actions.push(Action::GoToFrame(s.notes[i].frame));
                }
                // (outside Review, where no panel lists them: the Notes window)
                if !in_review {
                    s.notes_ui.open = true;
                }
            }
            if res.hovered {
                f.tooltip(
                    id(&format!("canvas/pin/{i}")),
                    &format!(
                        "Note {} by {}: {}",
                        i + 1,
                        s.notes[i].author,
                        s.notes[i].text
                    ),
                    r,
                );
            }
        }
        comment_here(f, card, s, area);
    } else {
        s.panel.commenting = false;
        s.panel.comment_at = None;
    }
    // right-click: the canvas menu; in Review, what to do with the frame being reviewed
    // (outside Review: the quick ring, whose "More" is this menu)
    if s.workspace == Workspace::Review {
        f.context_area(MENU, card);
    } else {
        f.context_area(crate::shell::ring::RING, card);
    }
    // the open cut's camera, then the tools' overlays, the selection's menu (instead of this
    // one inside it), their keys
    crate::shell::artboards_ui::outlines(f, card, card.inset(12.0), s);
    crate::shell::scenes_ui::overlay(f, card, card.inset(12.0), s);
    crate::shell::engine::tools::overlay::draw(f, card, s);
    drop_card(f, card, s);
    rasterize_card(f, card, s);
    import_card(f, card, s);
    let review = s.workspace == Workspace::Review;
    let pins = s.settings.note_pins;
    let hints = s.tooling.clone();
    let hint = |item: &str, fallback: &str| {
        hints
            .menu_hint(item)
            .unwrap_or_else(|| fallback.to_string())
    };
    let frame = s.frame + 1;
    let look = s.look;
    let wrap = s.tooling.guides.wrap;
    let (sym, copies) = (
        s.tooling.symmetry(),
        s.tooling.guides.symmetry.n.round() as u32,
    );
    crate::shell::ring::draw(f, s, MENU);
    crate::shell::ring::brushes(f, s);
    let kept: Vec<String> = s.selections.iter().map(|k| k.name.clone()).collect();
    let picked = f.menu(MENU, |m| {
        if review {
            m.head(&format!("Frame {frame}"));
            m.item("Add a note here", "N");
            m.item("Copy a link to this frame", "");
            m.separator();
            m.item(
                if pins {
                    "Hide note pins"
                } else {
                    "Show note pins"
                },
                "",
            );
            m.item("Reset view", "0");
            return;
        }
        m.head("Canvas");
        m.item("Paste", "Ctrl+V");
        m.item("Select all", "Ctrl+A");
        m.item(crate::shell::engine::tools::overlay::QUICK_MASK, "Q");
        crate::shell::engine::tools::overlay::load_menu(m, &kept);
        m.separator();
        m.item("Guides", &hint("Guides", "Grid · Perspective · Rulers ›"));
        m.item(crate::shell::artboards_ui::ITEM, "");
        m.item(crate::shell::paint3d_ui::ITEM, "");
        // (its choices beside the menu: the kind, and how many copies for radial)
        let tick = |on: bool| if on { "✓" } else { "" };
        let radial: Vec<String> = RADIAL_COPIES
            .iter()
            .map(|n| format!("Radial ×{n}"))
            .collect();
        let mut choices: Vec<(&str, &str)> = [
            crate::shell::engine::tools::Sym::Off,
            crate::shell::engine::tools::Sym::Vertical,
            crate::shell::engine::tools::Sym::Horizontal,
            crate::shell::engine::tools::Sym::Both,
        ]
        .iter()
        .map(|x| (x.name(), tick(*x == sym)))
        .collect();
        for (r, n) in radial.iter().zip(RADIAL_COPIES) {
            choices.push((
                r.as_str(),
                tick(sym == crate::shell::engine::tools::Sym::Radial && copies == n),
            ));
        }
        // (any count from 2 to 24: Guides settings' Copies slider)
        choices.push((
            RADIAL_CUSTOM,
            tick(
                sym == crate::shell::engine::tools::Sym::Radial && !RADIAL_COPIES.contains(&copies),
            ),
        ));
        let now = match sym {
            crate::shell::engine::tools::Sym::Radial => format!("Radial ×{copies}"),
            x => x.name().to_string(),
        };
        m.sub("Symmetry", &now, &choices);
        m.item("Snap to guides", &hint("Snap to guides", "✓"));
        m.item(
            crate::shell::engine::tools::WRAP,
            if wrap { "✓" } else { "" },
        );
        if wrap {
            m.item(crate::shell::engine::files::TILE_PREVIEW, "");
        }
        m.separator();
        m.sub(
            "Rotate view",
            "",
            &ROTATIONS.iter().map(|(t, _)| (*t, "")).collect::<Vec<_>>(),
        );
        m.item("Flip view", "H");
        m.item("Reset view", "0");
        m.separator();
        m.item("Grayscale view", if look.grey { "✓" } else { "" });
        m.sub(
            "Notan view",
            match look.notan {
                2 => "2 tones",
                3 => "3 tones",
                _ => "Off",
            },
            &[
                ("Off", tick(look.notan == 0)),
                ("2 tones", tick(look.notan == 2)),
                ("3 tones", tick(look.notan == 3)),
            ],
        );
        m.item("Squint view", if look.squint { "✓" } else { "" });
        {
            use colour::vision::Vision;
            let choices: Vec<(&str, &str)> = Vision::ALL
                .iter()
                .map(|v| (v.label(), tick(*v == look.vision)))
                .collect();
            let now = match look.vision {
                Vision::Normal => "Off",
                v => v.id(),
            };
            m.sub(COLOUR_BLIND, now, &choices);
        }
        m.separator();
        m.item("Record timelapse", &hint("Record timelapse", "●"));
        m.item("Watch the timelapse…", "");
    });
    if let Some(item) = picked
        && !view_item(s, card, &item)
        && !crate::shell::notes_ui::canvas_item(s, &item)
    {
        // (Guides: their settings, under the pill; Symmetry's choice: the engine's)
        let item = if item == "Guides" {
            "Guides settings".to_string()
        } else if item == format!("Symmetry › {RADIAL_CUSTOM}") {
            // radial on (keeping its count), and the settings with the Copies slider
            if sym != crate::shell::engine::tools::Sym::Radial {
                s.actions
                    .push(Action::Other(format!("Symmetry: radial {copies}")));
            }
            "Guides settings".to_string()
        } else if let Some(c) = item.strip_prefix("Symmetry › ") {
            match c.strip_prefix("Radial ×") {
                Some(n) => format!("Symmetry: radial {n}"),
                None => format!("Symmetry: {}", c.to_lowercase()),
            }
        } else {
            crate::shell::engine::tools::overlay::loaded_item(item)
        };
        s.actions.push(Action::Other(item));
    }
    // the brush's size keys (not while typing): ] bigger, [ smaller (×1.25, as the current
    // app)
    if !f.typing() {
        use crate::shell::engine::brushes as br;
        for (key, bigger) in [("bracketright", true), ("bracketleft", false)] {
            if f.take_key(key, false) {
                s.brush_scale = br::size_step(s.brush_scale, bigger, s.settings.max_brush_size);
            }
        }
    }
    // the view's keys (not while typing): 0 fits, 1 is 100 %, H flips, + and − zoom, 4 and
    // 6 turn it, 5 straightens it
    if !f.typing() {
        for (key, item) in [
            ("0", "Reset view"),
            ("1", "Actual size"),
            ("h", "Flip view"),
            ("plus", "Zoom in"),
            ("equal", "Zoom in"),
            ("KP_Add", "Zoom in"),
            ("minus", "Zoom out"),
            ("KP_Subtract", "Zoom out"),
            ("4", "Rotate left"),
            ("6", "Rotate right"),
            ("5", "Straighten view"),
        ] {
            if f.take_key(key, false) {
                view_item(s, card, item);
            }
        }
        // Ctrl+Y: grey on and off while painting (values at a glance)
        if f.take_key("y", true) {
            view_item(s, card, "Grayscale view");
        }
    }
}

/// The canvas menu's colour-blindness preview (its choices: `colour::vision::Vision`'s
/// labels).
pub const COLOUR_BLIND: &str = "Colour-blind view";

/// The Symmetry submenu's last choice: radial with any number of copies (Guides settings).
pub const RADIAL_CUSTOM: &str = "Radial: custom count…";

/// Radial symmetry's copies offered in the canvas menu.
const RADIAL_COPIES: [u32; 8] = [3, 4, 5, 6, 8, 12, 16, 24];

/// Rotate view's choices: how far (degrees, clockwise; none: straight again).
const ROTATIONS: [(&str, Option<f32>); 8] = [
    ("15° right", Some(15.0)),
    ("15° left", Some(-15.0)),
    ("45° right", Some(45.0)),
    ("45° left", Some(-45.0)),
    ("90° right", Some(90.0)),
    ("90° left", Some(-90.0)),
    ("180°", Some(180.0)),
    ("Straighten", None),
];

/// The view's menu items and keys. Returns whether `item` was one.
pub fn view_item(s: &mut State, card: Rect, item: &str) -> bool {
    let c = (card.x + card.w / 2.0, card.y + card.h / 2.0);
    let card = card.inset(12.0);
    match item {
        "Reset view" | "Fit to window" => s.view.reset(card),
        "Actual size" => s.view.set_zoom(card, 1.0),
        "Flip view" => s.view.flip_view(card),
        crate::shell::header::REFERENCE_SHOWN => crate::shell::refs::toggle(s),
        // how the canvas looks for checking light and dark (only on screen)
        "Grayscale view" => s.look.grey = !s.look.grey,
        "Notan view" => s.look.next_notan(),
        "Notan view › Off" => s.look.notan = 0,
        "Notan view › 2 tones" => s.look.notan = 2,
        "Notan view › 3 tones" => s.look.notan = 3,
        x if x.starts_with("Rotate view › ") => {
            let t = &x["Rotate view › ".len()..];
            match ROTATIONS.iter().find(|r| r.0 == t) {
                // (Straighten: upright again)
                Some((_, None)) => {
                    let a = s.view.angle;
                    let back = if a > std::f32::consts::PI {
                        std::f32::consts::TAU - a
                    } else {
                        -a
                    };
                    s.view.rotate_about(card, c, back);
                }
                Some((_, Some(deg))) => s.view.rotate_about(card, c, deg.to_radians()),
                None => return false,
            }
        }
        "Squint view" => s.look.squint = !s.look.squint,
        x if x.starts_with(COLOUR_BLIND) && x[COLOUR_BLIND.len()..].starts_with(" › ") => {
            let t = &x[COLOUR_BLIND.len() + " › ".len()..];
            match colour::vision::Vision::ALL.iter().find(|v| v.label() == t) {
                Some(v) => s.look.vision = *v,
                None => return false,
            }
        }
        COLOUR_BLIND => {
            // (the item itself: off, or back to the most common kind)
            use colour::vision::Vision;
            s.look.vision = if s.look.vision == Vision::Normal {
                Vision::Deuteranopia
            } else {
                Vision::Normal
            };
        }
        crate::shell::artboards_ui::ITEM => s.artboards_ui = true,
        crate::shell::paint3d_ui::ITEM => s.paint3d.open = true,
        x if x.starts_with(crate::shell::engine::artboards::SHOW) => {
            let i = x[crate::shell::engine::artboards::SHOW.len()..].parse::<usize>();
            let Some(a) = i.ok().and_then(|i| s.artboards.get(i)) else {
                return true;
            };
            let (x, y, w, h) = (a.x as f32, a.y as f32, a.w as f32, a.h as f32);
            s.view.show_part(card, x, y, w, h);
        }
        "Zoom in" | "Zoom out" => {
            let k = if item == "Zoom in" { 1.25 } else { 0.8 };
            if s.settings.smooth_zoom {
                s.view.zoom_glide(card, c, k);
            } else {
                s.view.zoom_at(card, c, k);
            }
        }
        "Rotate view" | "Rotate right" => s.view.rotate_about(card, c, 15f32.to_radians()),
        "Rotate left" => s.view.rotate_about(card, c, -15f32.to_radians()),
        "Straighten view" => {
            let a = s.view.angle;
            let back = if a > std::f32::consts::PI {
                std::f32::consts::TAU - a
            } else {
                -a
            };
            s.view.rotate_about(card, c, back);
        }
        _ => return false,
    }
    true
}

// ---- the brush's outline ----

/// Whether the pointer at `at` (logical) shows the brush's outline over the canvas.
pub fn wants_cursor(s: &State, card: Rect, at: Option<(f32, f32)>) -> bool {
    at.is_some_and(|(x, y)| card.contains(x, y))
        && crate::shell::engine::Engine::paints(s)
        && s.workspace != Workspace::Review
        && !s.home.shown
}

/// The brush's outline at `at` (logical): its size on screen and shape (a ring, dark
/// outside and light in, with a dot at its middle), a crosshair or a dot as Settings says,
/// kept inside the card; none while a stroke is drawn unless Settings keeps it. In device
/// pixels (`scale`), drawn over the interface in the frame that has the newest input, so it
/// keeps up with the pen at no cost to it.
pub fn cursor_quads(
    s: &State,
    card: Rect,
    at: Option<(f32, f32)>,
    stroking: bool,
    hidden: bool,
    scale: f32,
) -> Vec<Quad> {
    use crate::settings::Cursor;
    let Some((cx, cy)) = at else {
        return Vec::new();
    };
    if hidden || !wants_cursor(s, card, at) || (stroking && !s.settings.cursor_while_painting) {
        return Vec::new();
    }
    // (the radius the brush paints at, as the current app's outline: `PaintBrush::radius`)
    // (as it paints: Settings' largest, and following the zoom when Settings says)
    let painted = crate::shell::engine::brushes::diameter(
        s.paint_brush(),
        crate::shell::engine::tools::paint_scale(s),
    );
    let r = painted / 2.0 * s.view.zoom;
    let small = r < 3.0;
    let look = match s.settings.cursor {
        Cursor::Outline if small => {
            if s.settings.crosshair_when_small {
                Cursor::Crosshair
            } else {
                Cursor::Dot
            }
        }
        c => c,
    };
    let clip = [card.x, card.y, card.right(), card.bottom()];
    let dark = [0.09, 0.09, 0.1, 0.7];
    let light = [1.0, 1.0, 1.0, 0.9];
    let mut out = Vec::new();
    let ring = |r: f32, w: f32, c: [f32; 4]| {
        Quad::rect(cx - r, cy - r, 2.0 * r, 2.0 * r, [0.0; 4])
            .radius(r)
            .border(w, c)
    };
    match look {
        Cursor::Outline => {
            // (a ring at most as big as the card can show)
            let r = r.min(card.w.max(card.h) * 2.0);
            out.push(ring(r + 1.0, 2.0, dark));
            out.push(ring(r, 1.0, light));
            out.push(ring(1.5, 1.5, dark));
        }
        Cursor::Crosshair => {
            let (g, l) = (3.0, 10.0);
            for (x, y, w, h) in [
                (cx - l, cy - 0.5, l - g, 1.0),
                (cx + g, cy - 0.5, l - g, 1.0),
                (cx - 0.5, cy - l, 1.0, l - g),
                (cx - 0.5, cy + g, 1.0, l - g),
            ] {
                out.push(Quad::rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, dark));
                out.push(Quad::rect(x, y, w, h, light));
            }
        }
        Cursor::Dot => {
            out.push(ring(2.5, 2.5, light));
            out.push(ring(1.5, 1.5, dark));
        }
    }
    out.into_iter()
        .map(|q| q.clip(clip).scaled(scale))
        .collect()
}

/// A selection tool is in hand (its +/− badge shows by the pointer).
pub fn selecting(s: &State) -> bool {
    matches!(s.tool, Tool::Select | Tool::Lasso | Tool::Wand)
}

/// Review's Comment button, left of the corner chip (`chip_x`): on, the drawing takes clicks
/// as places for notes (C toggles it too).
fn comment_button(f: &mut Frame, card: Rect, chip_x: f32, s: &mut State) {
    let t = f.theme();
    let on = s.panel.commenting;
    let label = if on { "Commenting" } else { "Comment" };
    let l = f.lay_out(
        label,
        &Style::body(13.0, if on { t.on_ink } else { label_ink() }).weight(600),
        None,
    );
    let (w, h) = (l.width + 28.0 + 18.0, l.height + 16.0);
    let r = Rect::new(chip_x - 8.0 - w, card.y + 14.0, w, h);
    s.canvas_ui.push(r);
    let res = f.interact(id("canvas/comment"), r);
    let fill = match (on, res.hovered) {
        (true, _) => t.ink,
        (false, true) => mix_card(paper(), t.line),
        (false, false) => paper(),
    };
    f.put(Quad::rect(r.x, r.y, r.w, r.h, fill).radius(h / 2.0));
    // a speech bubble, then the word
    let (bx, by) = (r.x + 12.0, r.y + h / 2.0 - 7.0);
    let c = if on { t.on_ink } else { label_ink() };
    f.put(
        Quad::rect(bx, by, 14.0, 12.0, [0.0; 4])
            .radius(5.0)
            .border(1.8, c),
    );
    f.put(Quad::rect(bx + 2.0, by + 10.0, 4.0, 4.0, c).radius(1.0));
    f.put_text(&l, bx + 14.0 + 8.0, r.y + (h - l.height) / 2.0);
    let key = !f.typing() && f.take_plain_key("c");
    if res.clicked || key {
        s.panel.commenting = !on;
        s.panel.comment_at = None;
    }
    if res.hovered {
        f.tooltip(
            id("canvas/comment"),
            if on {
                "Click the drawing where the note goes (C or this button: stop)"
            } else {
                "Comment: click where on the drawing the note goes (C)"
            },
            r,
        );
    }
}

/// Comment mode: a click on the drawing picks the note's place, and a small card there
/// takes its text (Post or Enter leaves it on this frame; Cancel or Escape doesn't).
fn comment_here(f: &mut Frame, card: Rect, s: &mut State, area: Option<krayumi_ui::ui::Response>) {
    let Some(area) = area.filter(|_| s.panel.commenting) else {
        return;
    };
    let t = f.theme();
    // the hint while no place is picked
    if s.panel.comment_at.is_none() {
        let l = f.lay_out(
            "Click where the note goes",
            &Style::body(13.0, t.on_ink).weight(600),
            None,
        );
        let (w, h) = (l.width + 28.0, l.height + 14.0);
        let r = Rect::new(card.x + (card.w - w) / 2.0, card.bottom() - 16.0 - h, w, h);
        f.put(Quad::rect(r.x, r.y, r.w, r.h, t.ink).radius(h / 2.0));
        f.put_text(&l, r.x + 14.0, r.y + 7.0);
    }
    // a click on the drawing (not on a button, a pin or the open card): the place
    let p = f.pointer();
    let open_card = s
        .panel
        .comment_at
        .map(|at| note_card_rect(card, s.view.to_screen(card, at.0, at.1)));
    let free = card.contains(p.x, p.y)
        && !s.canvas_ui.iter().any(|r| r.contains(p.x, p.y))
        && !open_card.is_some_and(|r| r.contains(p.x, p.y));
    if area.clicked && free {
        s.panel.comment_at = Some(s.view.to_doc(card, p.x, p.y));
        s.panel.comment_draft.clear();
        f.focus("canvas/comment-text", 0);
    }
    let Some((dx, dy)) = s.panel.comment_at else {
        return;
    };
    // a marker on the place, the card beside it (kept inside the drawing's card)
    let (sx, sy) = s.view.to_screen(card, dx, dy);
    f.put(
        Quad::rect(sx - 6.0, sy - 6.0, 12.0, 12.0, t.coral)
            .radius(6.0)
            .border(2.0, t.card),
    );
    let r = note_card_rect(card, (sx, sy));
    let (w, h) = (r.w, r.h);
    s.canvas_ui.push(r);
    f.put(
        Quad::rect(r.x, r.y + 4.0, w, h, [0.0, 0.0, 0.0, 0.2])
            .radius(14.0)
            .shadow(10.0),
    );
    f.put(Quad::rect(r.x, r.y, w, h, t.card).radius(14.0));
    let mut draft = std::mem::take(&mut s.panel.comment_draft);
    f.row_in(
        Rect::new(r.x + 10.0, r.y + 10.0, w - 20.0, t.control_height),
        0.0,
        |f| {
            f.text_field(
                "canvas/comment-text",
                &mut draft,
                "Say what to change",
                w - 20.0,
            );
        },
    );
    let by = r.y + 10.0 + t.control_height + 8.0;
    let bw = 76.0;
    let post_r = Rect::new(r.right() - 10.0 - bw, by, bw, 30.0);
    let cancel_r = Rect::new(post_r.x - 8.0 - bw, by, bw, 30.0);
    let post = small_button(f, "canvas/comment-post", post_r, "Post", true)
        || (f.has_focus("canvas/comment-text") && f.take_key("Return", false));
    let cancel = small_button(f, "canvas/comment-cancel", cancel_r, "Cancel", false)
        || f.escaped()
        || (!f.typing() && f.take_key("Escape", false));
    // this frame's, or the whole project's
    let whole_r = Rect::new(r.x + 10.0, by, 128.0, 30.0);
    let whole = s.notes_ui.whole;
    if small_button(
        f,
        "canvas/comment-whole",
        whole_r,
        if whole {
            "✓ Every frame"
        } else {
            "Every frame"
        },
        false,
    ) {
        s.notes_ui.whole = !whole;
    }
    if post && !draft.trim().is_empty() {
        let n = crate::shell::notes_ui::new_note(s, &draft, s.frame, Some((dx, dy)), whole);
        crate::shell::notes_ui::add(s, n);
        s.notes_ui.whole = false;
        s.panel.note = Some(s.notes.len() - 1);
        s.actions.push(Action::Other("Post note".into()));
        s.panel.comment_at = None;
        draft.clear();
        f.unfocus();
    } else if cancel {
        s.panel.comment_at = None;
        draft.clear();
        f.unfocus();
    }
    s.panel.comment_draft = draft;
}

/// Where the note card for a place on screen (`at`) goes: beside it, kept inside the card.
fn note_card_rect(card: Rect, (sx, sy): (f32, f32)) -> Rect {
    let (w, h) = (300.0, 92.0);
    let x = (sx + 14.0).min(card.right() - w - 8.0).max(card.x + 8.0);
    let y = (sy - 10.0).min(card.bottom() - h - 8.0).max(card.y + 8.0);
    Rect::new(x, y, w, h)
}

/// A small rounded button: dark when it's the main one.
fn small_button(f: &mut Frame, name: &str, r: Rect, text: &str, main: bool) -> bool {
    let t = f.theme();
    let res = f.interact(id(name), r);
    let (fill, ink) = if main {
        (t.ink, t.on_ink)
    } else {
        (paper(), label_ink())
    };
    let fill = if res.hovered {
        mix_card(fill, t.line)
    } else {
        fill
    };
    f.put(Quad::rect(r.x, r.y, r.w, r.h, fill).radius(10.0));
    let l = f.lay_out(text, &Style::body(13.0, ink).weight(600), None);
    f.put_text(
        &l,
        r.x + (r.w - l.width) / 2.0,
        r.y + (r.h - l.height) / 2.0,
    );
    res.clicked
}

fn mix_card(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * 0.8 + b[0] * 0.2,
        a[1] * 0.8 + b[1] * 0.2,
        a[2] * 0.8 + b[2] * 0.2,
        a[3],
    ]
}

fn label_ink() -> [f32; 4] {
    label()
}

/// The selection tools' badge by the pointer: + while Shift adds to the selection, − while
/// Alt takes away, two rings while both keep only where they meet (or the mode the
/// settings say, when it isn't New). None for other tools, or off the canvas.
pub fn select_badge_quads(
    s: &State,
    card: Rect,
    at: Option<(f32, f32)>,
    (shift, alt): (bool, bool),
    hidden: bool,
    scale: f32,
) -> Vec<Quad> {
    let Some((px, py)) = at else {
        return Vec::new();
    };
    if hidden
        || !card.contains(px, py)
        || !selecting(s)
        || s.workspace == Workspace::Review
        || s.home.shown
    {
        return Vec::new();
    }
    let op = match (shift, alt) {
        (true, true) => 3,
        (true, false) => 1,
        (false, true) => 2,
        _ => s.tooling.select_mode.min(3),
    };
    if op == 0 {
        return Vec::new();
    }
    // a dark disc with a light rim, down and right of the pointer
    let (r, cx, cy) = (8.0, px + 18.0, py + 18.0);
    let dark = [0.09, 0.09, 0.1, 0.92];
    let light = [1.0, 1.0, 1.0, 0.95];
    let mut out = vec![
        Quad::rect(
            cx - r - 1.5,
            cy - r - 1.5,
            2.0 * r + 3.0,
            2.0 * r + 3.0,
            light,
        )
        .radius(r + 1.5),
        Quad::rect(cx - r, cy - r, 2.0 * r, 2.0 * r, dark).radius(r),
    ];
    let (l, w) = (4.5, 1.8);
    match op {
        1 => {
            out.push(Quad::rect(cx - l, cy - w / 2.0, 2.0 * l, w, light));
            out.push(Quad::rect(cx - w / 2.0, cy - l, w, 2.0 * l, light));
        }
        2 => out.push(Quad::rect(cx - l, cy - w / 2.0, 2.0 * l, w, light)),
        _ => {
            for dx in [-2.0, 2.0] {
                out.push(
                    Quad::rect(cx + dx - 3.5, cy - 3.5, 7.0, 7.0, [0.0; 4])
                        .radius(3.5)
                        .border(1.4, light),
                );
            }
        }
    }
    let clip = [card.x, card.y, card.right(), card.bottom()];
    out.into_iter()
        .map(|q| q.clip(clip).scaled(scale))
        .collect()
}

/// After a colour drop: Spread (how far the colour goes: it fills again as it moves),
/// Continue filling (presses fill with it), Done; while continuing, a note with Done.
fn drop_card(f: &mut Frame, card: Rect, s: &mut State) {
    use krayumi_ui::ui::Kind;
    let t = f.theme();
    if let Some((c, _)) = s.tooling.drop_continue {
        let r = Rect::new(
            card.x + (card.w - 300.0) / 2.0,
            card.bottom() - 70.0,
            300.0,
            52.0,
        );
        f.overlay(|f| {
            f.block(r);
            f.put(
                Quad::rect(r.x, r.y, r.w, r.h, t.card)
                    .radius(26.0)
                    .shadow(12.0),
            );
            f.put(Quad::rect(r.x + 12.0, r.y + 12.0, 28.0, 28.0, c).radius(14.0));
            let l = f.lay_out("Tap to fill", &Style::body(13.0, t.ink).weight(600), None);
            f.put_text(&l, r.x + 50.0, r.y + (r.h - l.height) / 2.0);
            f.row_in(
                Rect::new(r.right() - 96.0, r.y + 4.0, 88.0, 44.0),
                0.0,
                |f| {
                    if f.button("canvas/drop-done", "Done", Kind::Secondary)
                        .clicked
                    {
                        s.actions.push(Action::Other("Colour drop: done".into()));
                    }
                },
            );
        });
        return;
    }
    let Some(d) = s.tooling.dropped else {
        return;
    };
    let (sx, sy) = s.view.to_screen(card.inset(12.0), d.at.0, d.at.1);
    let (w, h) = (260.0, 132.0);
    let r = Rect::new(
        (sx - w / 2.0).clamp(card.x + 8.0, card.right() - w - 8.0),
        (sy + 18.0).clamp(card.y + 8.0, card.bottom() - h - 8.0),
        w,
        h,
    );
    // (while the slider is dragged, the spread it shows; the colour fills again when it's let
    // go: a refill at 4K takes a few tenths of a second)
    let mut tol = s.tooling.drop_spread.unwrap_or(d.tol);
    let mut held = false;
    let mut act = None;
    f.overlay(|f| {
        f.block(r);
        f.put(
            Quad::rect(r.x, r.y, r.w, r.h, t.card)
                .radius(18.0)
                .border(1.0, t.line)
                .shadow(14.0),
        );
        f.column_in(r.inset(14.0), 8.0, |f| {
            let l = f.lay_out(
                &format!("Spread {}%", (tol * 100.0).round()),
                &Style::body(13.0, t.ink).weight(600),
                None,
            );
            let row = f.alloc(0.0, l.height);
            f.put_text(&l, row.x, row.y);
            held = f
                .slider("canvas/drop-spread", &mut tol, 0.0, 0.6, w - 28.0)
                .held;
            f.row(8.0, |f| {
                if f.button("canvas/drop-continue", "Continue filling", Kind::Secondary)
                    .clicked
                {
                    act = Some("Colour drop: continue");
                }
                if f.button("canvas/drop-ok", "✓", Kind::Primary).clicked {
                    act = Some("Colour drop: done");
                }
            });
        });
    });
    if held {
        s.tooling.drop_spread = Some(tol);
    } else {
        s.tooling.drop_spread = None;
        if (tol - d.tol).abs() > 1e-3 {
            let tol = (tol / 0.02).round() * 0.02;
            s.actions
                .push(Action::Other(format!("Colour drop: spread {tol}")));
        }
    }
    if let Some(a) = act {
        s.actions.push(Action::Other(a.into()));
    }
}

/// Painting on a text (or line) layer asked first: make it plain pixels? (the current app's)
fn rasterize_card(f: &mut Frame, card: Rect, s: &mut State) {
    use krayumi_ui::ui::Kind;
    let Some(id) = s.tooling.rasterize_ask else {
        return;
    };
    let lines = s
        .sheet
        .tracks
        .iter()
        .position(|t| t.layer == id)
        .and_then(|i| s.layers.get(i))
        .is_some_and(|l| l.lines);
    let t = f.theme();
    let (w, h) = (420.0, 150.0);
    let r = Rect::new(card.x + (card.w - w) / 2.0, card.y + 80.0, w, h);
    let text = if lines {
        "This is a line layer. Painting on it with this tool turns it into pixels: its lines can't be picked and changed any more."
    } else {
        "This is a text layer. Painting on it turns it into pixels: its text can't be changed any more."
    };
    let mut act = None;
    f.overlay(|f| {
        f.block(r);
        f.put(
            Quad::rect(r.x, r.y, r.w, r.h, t.card)
                .radius(18.0)
                .border(1.0, t.line)
                .shadow(14.0),
        );
        f.column_in(r.inset(16.0), 10.0, |f| {
            crate::shell::kit::text(f, text, 13.0, t.ink, 500);
            f.row(8.0, |f| {
                let yes = if lines {
                    "Convert to pixels"
                } else {
                    "Rasterize"
                };
                if f.button("canvas/rasterize-yes", yes, Kind::Primary).clicked {
                    act = Some("Rasterize: yes");
                }
                if f.button("canvas/rasterize-no", "Cancel", Kind::Secondary)
                    .clicked
                {
                    act = Some("Rasterize: no");
                }
            });
        });
    });
    if let Some(a) = act {
        s.actions.push(Action::Other(a.into()));
    }
}

/// Frames coming in: how many so far, and Stop (what came is kept).
fn import_card(f: &mut Frame, card: Rect, s: &mut State) {
    use krayumi_ui::ui::Kind;
    let Some(n) = s.frames_in else {
        return;
    };
    let t = f.theme();
    let r = Rect::new(
        card.x + (card.w - 320.0) / 2.0,
        card.bottom() - 70.0,
        320.0,
        52.0,
    );
    let mut stop = false;
    f.overlay(|f| {
        f.block(r);
        f.put(
            Quad::rect(r.x, r.y, r.w, r.h, t.card)
                .radius(26.0)
                .shadow(12.0),
        );
        let l = f.lay_out(
            &format!("Importing frame {}…", n.max(1)),
            &Style::body(13.0, t.ink).weight(600),
            None,
        );
        f.put_text(&l, r.x + 20.0, r.y + (r.h - l.height) / 2.0);
        f.row_in(
            Rect::new(r.right() - 96.0, r.y + 4.0, 88.0, 44.0),
            0.0,
            |f| {
                stop = f
                    .button("canvas/import-stop", "Stop", Kind::Secondary)
                    .clicked;
            },
        );
    });
    if stop {
        s.actions.push(Action::File(
            crate::shell::engine::files::IMPORT_STOP.into(),
        ));
    }
}
