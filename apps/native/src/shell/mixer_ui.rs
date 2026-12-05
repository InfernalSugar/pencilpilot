//! The colour mixer pad (S14-T07; View › Colour mixer, or the Colour tab's mixer button):
//! a small canvas of its own over the canvas's corner, to mix colours as paint does.
//!
//! - **Paint** puts down blobs of the colour you're painting with; over paint already
//!   there, it mixes in as paint (`colour::pigment`: blue and yellow make green).
//! - **Blend** drags the paint along, mixing what it carries into what it passes.
//! - **Pick** (or Alt with either) takes the colour under the pen as the one you paint with.
//!
//! Clear empties it; Save mix keeps it in one of four slots (click one to bring it back).
//! With **Keep with the project** on, the pad and its slots are saved in the project
//! (`extra.mixer`); otherwise the pad lasts while the app is open.

use std::sync::Arc;

use colour::pigment;
use data_encoding::BASE64;
use krayumi_gpu::Quad;
use krayumi_ui::text::Style;
use krayumi_ui::theme::alpha;
use krayumi_ui::ui::{Frame, Kind, Rect, id};
use serde_json::{Value, json};

use crate::shell::kit;
use crate::state::State;

/// View's item (✓ while it's open).
pub const ITEM: &str = "Colour mixer";
/// The pad's pixels.
pub const PAD_W: u32 = 260;
pub const PAD_H: u32 = 150;
/// Saved mixes kept.
pub const SLOTS: usize = 4;
const CARD_W: f32 = PAD_W as f32 + 24.0;
const MODES: [&str; 3] = ["Paint", "Blend", "Pick"];

/// The pad: its paint (straight RGBA8, clear where there's none), the tool, slots.
#[derive(Debug, Clone, PartialEq)]
pub struct Mixer {
    pub open: bool,
    pub pad: Arc<Vec<u8>>,
    /// 0 paint, 1 blend, 2 pick
    pub mode: usize,
    /// the blob's radius, pad pixels
    pub size: f32,
    pub slots: Vec<Arc<Vec<u8>>>,
    /// saved with the project
    pub keep: bool,
    /// changes to the pad (its picture's stamp)
    pub stamp: u64,
    /// colours picked from the pad (practice counts them)
    pub picks: u32,
    /// the pen's last point on the pad, and the paint Blend carries
    last: Option<(f32, f32)>,
    carried: Option<[f32; 3]>,
    /// the pad was pressed last pass
    held: bool,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer {
            open: false,
            pad: Arc::new(vec![0; (PAD_W * PAD_H * 4) as usize]),
            mode: 0,
            size: 14.0,
            slots: Vec::new(),
            keep: true,
            stamp: 1,
            picks: 0,
            last: None,
            carried: None,
            held: false,
        }
    }
}

fn rgb_at(pad: &[u8], x: i32, y: i32) -> Option<[f32; 3]> {
    if x < 0 || y < 0 || x >= PAD_W as i32 || y >= PAD_H as i32 {
        return None;
    }
    let i = ((y as u32 * PAD_W + x as u32) * 4) as usize;
    (pad[i + 3] > 0).then(|| [pad[i], pad[i + 1], pad[i + 2]].map(|v| v as f32 / 255.0))
}

fn to_bytes(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

impl Mixer {
    /// The paint at a pad point (None: bare pad).
    pub fn colour_at(&self, x: f32, y: f32) -> Option<[f32; 3]> {
        rgb_at(&self.pad, x as i32, y as i32)
    }

    /// A blob of `colour` at (x, y): mixed as paint into what's there, by how close to the
    /// middle (a soft edge).
    pub fn paint(&mut self, x: f32, y: f32, colour: [f32; 3]) {
        let r = self.size;
        let pad = Arc::make_mut(&mut self.pad);
        let paint = pigment::Paint::new(colour);
        let (x0, x1) = ((x - r).floor() as i32, (x + r).ceil() as i32);
        let (y0, y1) = ((y - r).floor() as i32, (y + r).ceil() as i32);
        for py in y0.max(0)..=y1.min(PAD_H as i32 - 1) {
            for px in x0.max(0)..=x1.min(PAD_W as i32 - 1) {
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt();
                let k = (1.0 - d / r).clamp(0.0, 1.0);
                if k <= 0.0 {
                    continue;
                }
                // (a firm middle, a soft edge)
                let a = (k * 2.0).min(1.0);
                let i = ((py as u32 * PAD_W + px as u32) * 4) as usize;
                let was = pad[i + 3];
                let out = if was == 0 {
                    colour
                } else {
                    let old = [pad[i], pad[i + 1], pad[i + 2]].map(|v| v as f32 / 255.0);
                    pigment::mix(&[(pigment::Paint::new(old), 1.0 - a * 0.6), (paint, a * 0.6)])
                };
                let b = to_bytes(out);
                pad[i..i + 3].copy_from_slice(&b);
                pad[i + 3] = was.max((a * 255.0) as u8);
            }
        }
        self.stamp += 1;
    }

    /// Blend: the paint carried from the last point is mixed into the pad along to (x, y),
    /// and picks up what it passes.
    pub fn blend(&mut self, x: f32, y: f32) {
        let carried = match self.carried {
            Some(c) => c,
            None => match self.colour_at(x, y) {
                Some(c) => c,
                None => return,
            },
        };
        let r = self.size;
        let pad = Arc::make_mut(&mut self.pad);
        let cp = pigment::Paint::new(carried);
        let (x0, x1) = ((x - r).floor() as i32, (x + r).ceil() as i32);
        let (y0, y1) = ((y - r).floor() as i32, (y + r).ceil() as i32);
        for py in y0.max(0)..=y1.min(PAD_H as i32 - 1) {
            for px in x0.max(0)..=x1.min(PAD_W as i32 - 1) {
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt();
                let k = (1.0 - d / r).clamp(0.0, 1.0) * 0.5;
                if k <= 0.0 {
                    continue;
                }
                let i = ((py as u32 * PAD_W + px as u32) * 4) as usize;
                let out = if pad[i + 3] == 0 {
                    // (spread onto bare pad, thinly)
                    pad[i + 3] = (k * 255.0) as u8;
                    carried
                } else {
                    let old = [pad[i], pad[i + 1], pad[i + 2]].map(|v| v as f32 / 255.0);
                    pad[i + 3] = pad[i + 3].max((k * 255.0) as u8);
                    pigment::mix(&[(pigment::Paint::new(old), 1.0 - k), (cp, k)])
                };
                pad[i..i + 3].copy_from_slice(&to_bytes(out));
            }
        }
        // (what it carries takes on some of where it is)
        if let Some(here) = rgb_at(pad, x as i32, y as i32) {
            self.carried = Some(pigment::mix2(carried, here, 0.35));
        }
        self.stamp += 1;
    }

    /// The pen moved on the pad to (x, y) (pressed: `start` on the first point).
    pub fn stroke(&mut self, x: f32, y: f32, start: bool, colour: [f32; 3]) {
        if start {
            self.last = None;
            self.carried = None;
        }
        // (dabs a third of the size apart along the way)
        let from = self.last.unwrap_or((x, y));
        let dist = ((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt();
        // (held still: no more paint piles up)
        if !start && self.last.is_some() && dist < 0.5 {
            return;
        }
        let n = ((dist / (self.size / 3.0).max(1.0)).ceil() as usize).max(1);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (px, py) = (from.0 + (x - from.0) * t, from.1 + (y - from.1) * t);
            if self.mode == 1 {
                self.blend(px, py);
            } else {
                self.paint(px, py, colour);
            }
            if start {
                break;
            }
        }
        self.last = Some((x, y));
    }

    pub fn clear(&mut self) {
        self.pad = Arc::new(vec![0; (PAD_W * PAD_H * 4) as usize]);
        self.stamp += 1;
    }

    /// The pad kept in a slot (the oldest goes when all four are full).
    pub fn save_slot(&mut self) {
        if self.slots.len() >= SLOTS {
            self.slots.remove(0);
        }
        self.slots.push(self.pad.clone());
    }

    /// A slot's mix back on the pad.
    pub fn load_slot(&mut self, i: usize) {
        if let Some(p) = self.slots.get(i) {
            self.pad = p.clone();
            self.stamp += 1;
        }
    }

    /// Whether the pad has any paint.
    pub fn is_empty(&self) -> bool {
        self.pad.as_chunks::<4>().0.iter().all(|p| p[3] == 0)
    }
}

/// The pad's picture as it shows: the paint over the pad's paper.
fn shown(pad: &[u8], paper: [f32; 4]) -> Vec<u8> {
    let p = paper.map(|v| (v * 255.0) as u32);
    let mut out = vec![0u8; pad.len()];
    for (o, s) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pad.as_chunks::<4>().0)
    {
        let a = s[3] as u32;
        for c in 0..3 {
            o[c] = ((s[c] as u32 * a + p[c] * (255 - a)) / 255) as u8;
        }
        o[3] = 255;
    }
    out
}

/// Open or close it.
pub fn toggle(s: &mut State) {
    s.mixer.open = !s.mixer.open;
}

/// Where the card goes over the canvas card (bottom left) and its pad.
pub fn place(card: Rect) -> (Rect, Rect) {
    let h =
        12.0 + 30.0 + 8.0 + 34.0 + 8.0 + PAD_H as f32 + 8.0 + 36.0 + 8.0 + 30.0 + 4.0 + 30.0 + 12.0;
    let rect = Rect::new(card.x + 16.0, card.bottom() - h - 16.0, CARD_W, h);
    let pad = Rect::new(
        rect.x + 12.0,
        rect.y + 12.0 + 30.0 + 8.0 + 34.0 + 8.0,
        PAD_W as f32,
        PAD_H as f32,
    );
    (rect, pad)
}

pub fn build(f: &mut Frame, card: Rect, s: &mut State) {
    if !s.mixer.open || s.home.shown {
        return;
    }
    let (rect, pad) = place(card);
    if rect.y < card.y + 40.0 {
        return;
    }
    let colour = [s.colour[0], s.colour[1], s.colour[2]];
    let mut picked: Option<[f32; 3]> = None;
    let mut close = false;
    f.overlay(|f| {
        let t = f.theme();
        let m = &mut s.mixer;
        f.block(rect);
        f.put(
            Quad::rect(
                rect.x + 2.0,
                rect.y + 6.0,
                rect.w,
                rect.h,
                alpha(t.ink, 0.12),
            )
            .radius(20.0)
            .shadow(14.0),
        );
        f.put(
            Quad::rect(rect.x, rect.y, rect.w, rect.h, t.card)
                .radius(20.0)
                .border(1.0, t.line),
        );
        f.name_rect("mixer", rect);
        let head = f.lay_out(ITEM, &Style::body(14.0, t.ink).weight(700), None);
        f.put_text(
            &head,
            rect.x + 14.0,
            rect.y + 12.0 + (30.0 - head.height) / 2.0,
        );
        let xr = Rect::new(rect.right() - 12.0 - 30.0, rect.y + 12.0, 30.0, 30.0);
        if kit::pill(f, "mixer/close", xr, "✕", Kind::Ghost, true) {
            close = true;
        }
        // the tool
        let mr = Rect::new(rect.x + 12.0, rect.y + 50.0, rect.w - 24.0, 34.0);
        kit::choices(f, "mixer/mode", mr, &MODES, &mut m.mode);
        // the pad
        let res = f.interact(id("mixer/pad"), pad);
        let p = f.pointer();
        let at = (
            (p.x - pad.x) / pad.w * PAD_W as f32,
            (p.y - pad.y) / pad.h * PAD_H as f32,
        );
        let alt = f.mods().alt;
        if res.held {
            if m.mode == 2 || alt {
                if let Some(c) = m.colour_at(at.0, at.1) {
                    picked = Some(c);
                    // (a pick counted once a press)
                    if !m.held {
                        m.picks += 1;
                    }
                }
            } else {
                m.stroke(at.0, at.1, m.last.is_none(), colour);
            }
        } else {
            m.last = None;
            m.carried = None;
        }
        m.held = res.held;
        let px = shown(&m.pad, t.paper);
        f.picture(
            &format!("mixer/pad/{}", m.stamp % 2),
            PAD_W,
            PAD_H,
            &px,
            pad,
        );
        f.put(
            Quad::rect(pad.x, pad.y, pad.w, pad.h, [0.0; 4])
                .radius(10.0)
                .border(1.0, t.line),
        );
        // the blob's size under the pointer
        if res.hovered && m.mode != 2 && !alt {
            let r = m.size * pad.w / PAD_W as f32;
            f.put(
                Quad::rect(p.x - r, p.y - r, 2.0 * r, 2.0 * r, [0.0; 4])
                    .radius(r)
                    .border(1.0, alpha(t.ink, 0.5)),
            );
        }
        // Clear, Save mix, the slots
        let y = pad.bottom() + 8.0;
        let cw = kit::pill_width(f, "Clear");
        if kit::pill(
            f,
            "mixer/clear",
            Rect::new(rect.x + 12.0, y, cw, 36.0),
            "Clear",
            Kind::Ghost,
            !m.is_empty(),
        ) {
            m.clear();
        }
        let sw = kit::pill_width(f, "Save mix");
        let sx = rect.x + 12.0 + cw + 6.0;
        if kit::pill(
            f,
            "mixer/save",
            Rect::new(sx, y, sw, 36.0),
            "Save mix",
            Kind::Secondary,
            !m.is_empty(),
        ) {
            m.save_slot();
        }
        let mut x = sx + sw + 8.0;
        let mut load = None;
        for (i, slot) in m.slots.iter().enumerate() {
            let r = Rect::new(x, y + 2.0, 32.0, 32.0);
            let res = f.interact(id(&format!("mixer/slot/{i}")), r);
            let small = shown(slot, t.paper);
            f.picture(&format!("mixer/slot/{i}"), PAD_W, PAD_H, &small, r);
            f.put(
                Quad::rect(r.x, r.y, r.w, r.h, [0.0; 4])
                    .radius(8.0)
                    .border(if res.hovered { 2.0 } else { 1.0 }, alpha(t.ink, 0.3)),
            );
            if res.hovered {
                f.tooltip(id(&format!("mixer/slot/{i}")), "Bring this mix back", r);
            }
            if res.clicked {
                load = Some(i);
            }
            x += 36.0;
        }
        if let Some(i) = load {
            m.load_slot(i);
        }
        // the blob's size
        let y = y + 44.0;
        let row = Rect::new(rect.x + 12.0, y, rect.w - 24.0, 30.0);
        kit::put_line(f, "Blob size", row.x, row.y + 7.0, 12.0, t.ink, 600, None);
        let size_r = Rect::new(row.x + 90.0, row.y + 4.0, row.w - 90.0 - 44.0, 22.0);
        let sres = f.interact(id("mixer/size"), size_r);
        if sres.held {
            let u = ((p.x - size_r.x) / size_r.w).clamp(0.0, 1.0);
            m.size = 4.0 + u * 36.0;
        }
        let u = (m.size - 4.0) / 36.0;
        let cy = size_r.y + size_r.h / 2.0;
        let kx = size_r.x + u * size_r.w;
        f.put(Quad::rect(size_r.x, cy - 2.0, size_r.w, 4.0, t.line).radius(2.0));
        f.put(Quad::rect(size_r.x, cy - 2.0, kx - size_r.x, 4.0, t.coral).radius(2.0));
        f.put(Quad::rect(kx - 7.0, cy - 7.0, 14.0, 14.0, t.coral).radius(7.0));
        let v = f.lay_out(
            &format!("{} px", (m.size * 2.0).round()),
            &Style::body(12.0, kit::subtle()).weight(600),
            None,
        );
        f.put_text(&v, row.right() - v.width, row.y + (30.0 - v.height) / 2.0);
        // Keep with the project
        let row = Rect::new(rect.x + 12.0, y + 34.0, rect.w - 24.0, 30.0);
        kit::put_line(
            f,
            "Keep with the project",
            row.x,
            row.y + 7.0,
            12.0,
            t.ink,
            600,
            None,
        );
        kit::switch(
            f,
            "mixer/keep",
            Rect::new(row.right() - 48.0, row.y, 48.0, 30.0),
            &mut m.keep,
        );
    });
    if let Some(c) = picked {
        let c4 = [c[0], c[1], c[2], 1.0];
        if c4 != s.colour {
            s.colour = c4;
            s.colour_name = crate::shell::panel::hex_name(c4);
        }
    }
    if close {
        s.mixer.open = false;
    }
}

/// The pad and its slots as the project keeps them (`extra.mixer`); None when not kept or
/// empty.
pub fn to_json(m: &Mixer) -> Option<Value> {
    if !m.keep || (m.is_empty() && m.slots.is_empty()) {
        return None;
    }
    let enc = |px: &[u8]| BASE64.encode(&miniz_oxide::deflate::compress_to_vec(px, 6));
    Some(json!({
        "width": PAD_W,
        "height": PAD_H,
        "pad": enc(&m.pad),
        "slots": m.slots.iter().map(|s| enc(s)).collect::<Vec<_>>(),
    }))
}

/// The pad read back (its size must match; damaged parts are left out). Keeps whether it's
/// open.
pub fn from_json(v: Option<&Value>, open: bool) -> Mixer {
    let mut m = Mixer {
        open,
        ..Default::default()
    };
    let Some(v) = v else {
        return m;
    };
    if v.get("width").and_then(Value::as_u64) != Some(PAD_W as u64)
        || v.get("height").and_then(Value::as_u64) != Some(PAD_H as u64)
    {
        return m;
    }
    let n = (PAD_W * PAD_H * 4) as usize;
    let dec = |s: &Value| -> Option<Arc<Vec<u8>>> {
        let z = BASE64.decode(s.as_str()?.as_bytes()).ok()?;
        let px = miniz_oxide::inflate::decompress_to_vec_with_limit(&z, n).ok()?;
        (px.len() == n).then(|| Arc::new(px))
    };
    if let Some(p) = v.get("pad").and_then(dec) {
        m.pad = p;
    }
    if let Some(list) = v.get("slots").and_then(Value::as_array) {
        m.slots = list.iter().filter_map(dec).take(SLOTS).collect();
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue(c: [f32; 3]) -> f32 {
        crate::shell::tools::rgb_to_hsv([c[0], c[1], c[2], 1.0])[0]
    }

    #[test]
    fn blue_and_yellow_mixed_on_the_pad_make_green() {
        let mut m = Mixer::default();
        let (blue, yellow) = ([0.1, 0.25, 0.85], [1.0, 0.88, 0.2]);
        // yellow dabbed into blue: green
        m.stroke(60.0, 75.0, true, blue);
        m.stroke(60.0, 75.0, true, yellow);
        let mid = m.colour_at(60.0, 75.0).expect("paint");
        let h = hue(mid);
        assert!((75.0..=175.0).contains(&h), "green: {mid:?} (hue {h})");
        assert!(mid[1] > mid[0] && mid[1] > mid[2], "{mid:?}");
        // two blobs side by side, blended across where they meet: in-between greens
        m.stroke(160.0, 75.0, true, blue);
        m.stroke(200.0, 75.0, true, yellow);
        m.mode = 1;
        for pass in 0..4 {
            let (from, step) = if pass % 2 == 0 {
                (165.0, 2.5)
            } else {
                (195.0, -2.5)
            };
            m.stroke(from, 75.0, true, blue);
            for k in 1..=12 {
                m.stroke(from + k as f32 * step, 75.0, false, blue);
            }
        }
        let between = m.colour_at(180.0, 75.0).expect("paint between");
        let h = hue(between);
        assert!((60.0..=210.0).contains(&h), "{between:?} (hue {h})");
        // where it wasn't blended, the colours are as they were
        assert!(hue(m.colour_at(150.0, 75.0).unwrap()) > 215.0);
        assert!(hue(m.colour_at(212.0, 75.0).unwrap()) < 60.0);
    }

    #[test]
    fn paint_over_paint_mixes_and_bare_pad_takes_the_colour() {
        let mut m = Mixer::default();
        assert!(m.is_empty());
        m.paint(50.0, 50.0, [1.0, 0.0, 0.0]);
        let c = m.colour_at(50.0, 50.0).unwrap();
        assert!(c[0] > 0.99 && c[1] < 0.01, "{c:?}");
        m.paint(50.0, 50.0, [1.0, 1.0, 1.0]);
        let pink = m.colour_at(50.0, 50.0).unwrap();
        assert!(pink[0] > 0.9 && pink[1] > 0.2, "{pink:?}");
        assert!(m.colour_at(5.0, 5.0).is_none(), "bare pad");
    }

    #[test]
    fn slots_and_the_project_keep_the_mix() {
        let mut m = Mixer::default();
        m.paint(30.0, 30.0, [0.2, 0.5, 0.9]);
        m.save_slot();
        m.clear();
        assert!(m.is_empty());
        m.load_slot(0);
        assert!(!m.is_empty());
        for _ in 0..5 {
            m.save_slot();
        }
        assert_eq!(m.slots.len(), SLOTS);
        let back = from_json(to_json(&m).as_ref(), false);
        assert_eq!(back.pad, m.pad);
        assert_eq!(back.slots.len(), SLOTS);
        m.keep = false;
        assert!(to_json(&m).is_none(), "not kept");
        assert!(from_json(Some(&json!({"width": 1, "height": 1})), true).is_empty());
    }
}
