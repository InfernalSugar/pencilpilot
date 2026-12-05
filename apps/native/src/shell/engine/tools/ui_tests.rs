//! The tools through the whole shell: clicks, right-clicks and keys as the window gives
//! them (presses on the canvas go to the engine, the rest to the interface), and pictures
//! of it (set `PP_SAVE` to a folder to keep them).

use krayumi_gpu::{Canvas, DmabufImage, Error, Gpu, Renderer2d};
use krayumi_ui::ui::{Key, Rect, Ui};

use super::overlay::{SELECTION_MENU, SETTINGS};
use super::*;
use crate::shell::engine::{Engine, Phase, Sample};
use crate::state::{State, Tool, Workspace};

const W: f32 = 1440.0;
const H: f32 = 900.0;

struct Shell {
    r: Renderer2d,
    ui: Ui,
    s: State,
    e: Engine,
    canvas: Rect,
    /// the input's clock, ms
    ms: std::cell::Cell<u32>,
    /// the pictures drawn, kept as the window keeps them (made once; the moving pixels'
    /// once per lift)
    doc: Option<Canvas>,
    moving: Option<(Canvas, u64)>,
    gpu: Gpu,
    /// the window's size (logical px; W × H unless a test says)
    size: (f32, f32),
}

impl Shell {
    fn new(ws: Workspace) -> Option<Shell> {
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
        let e = Engine::new(s.view.doc_w, s.view.doc_h);
        let mut sh = Shell {
            r,
            ui,
            s,
            e,
            canvas: Rect::default(),
            ms: std::cell::Cell::new(0),
            doc: None,
            moving: None,
            gpu,
            size: (W, H),
        };
        sh.pass();
        sh.s.view.reset(sh.canvas);
        sh.pass();
        Some(sh)
    }

    /// A pass of the whole shell, then what it asked for, as the window does.
    fn pass(&mut self) {
        self.follow_float();
        let (s, canvas) = (&mut self.s, &mut self.canvas);
        let (w, h) = self.size;
        self.ui.pass(&mut self.r, w, h, |f| {
            *canvas = crate::shell::build(f, s, w, h).1;
        });
        for a in std::mem::take(&mut self.s.actions) {
            self.e.apply(&mut self.s, &a);
        }
        self.follow_float();
    }

    /// The pixels being moved, where the engine has them (as the window does before a pass).
    fn follow_float(&mut self) {
        self.s.moving = self.e.float.as_ref().map(|f| crate::shell::view::Moving {
            at: f.at,
            w: f.w,
            h: f.h,
            m: f.m,
            shape: f.shape,
        });
    }

    fn screen(&self, d: (f32, f32)) -> (f32, f32) {
        self.s.view.to_screen(self.canvas, d.0, d.1)
    }

    fn sample(&self, d: (f32, f32)) -> Sample {
        Sample {
            x: d.0,
            y: d.1,
            pressure: 0.5,
            tilt: (0.0, 0.0),
            ms: {
                self.ms.set(self.ms.get() + 8);
                self.ms.get()
            },
        }
    }

    /// A press and drag on the canvas (document points), as the window routes it.
    fn canvas_drag(&mut self, pts: &[(f32, f32)]) {
        let n = pts.len();
        for (i, p) in pts.iter().enumerate() {
            let phase = match i {
                0 => Phase::Down,
                _ if i == n - 1 => Phase::Up,
                _ => Phase::Move,
            };
            let smp = self.sample(*p);
            self.e.pointer(&mut self.s, phase, smp);
            self.pass();
        }
    }

    fn click(&mut self, p: (f32, f32)) {
        self.ui.pointer_moved(p.0, p.1);
        self.pass();
        self.ui.pointer_button(true);
        self.pass();
        self.ui.pointer_button(false);
        self.pass();
    }

    fn right_click(&mut self, p: (f32, f32)) {
        self.ui.pointer_moved(p.0, p.1);
        self.pass();
        self.ui.pointer_context();
        self.pass();
        self.pass();
    }

    fn key(&mut self, name: &str, text: Option<&str>, ctrl: bool, shift: bool) {
        self.ui.key(Key {
            name: name.into(),
            text: text.map(Into::into),
            ctrl,
            shift,
            alt: false,
        });
        self.pass();
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            let t = c.to_string();
            self.key(&t, Some(&t), false, false);
        }
    }

    /// The menu item `item`'s middle, in the menu open at `at` (each 32 tall after a
    /// 26 tall head, 6 in; separators 9).
    fn menu_item(at: (f32, f32), items: &[&str], item: &str) -> (f32, f32) {
        let mut y = at.1 + 6.0 + 26.0;
        for it in items {
            if *it == item {
                return (at.0 + 40.0, y + 16.0);
            }
            y += if *it == "-" { 9.0 } else { 32.0 };
        }
        panic!("no {item}");
    }

    /// The canvas's menu at `at`: a right-click opens the quick ring, its "More…" the menu
    /// (where the right-click was).
    fn canvas_menu(&mut self, at: (f32, f32)) {
        use crate::shell::ring;
        self.right_click(at);
        assert!(self.ui.overlay_open(), "the ring");
        let spots = ring::spots(&self.s);
        let c = ring::middle(Rect::new(0.0, 0.0, W, H), at, spots.len());
        let more = spots.iter().position(|x| *x == ring::Spot::More).unwrap();
        self.click(ring::spot_at(c, more, spots.len()));
        assert!(self.ui.overlay_open(), "the canvas menu");
    }

    /// Choice `k` of the submenu of `item` in the menu open at `at`: the item clicked (its
    /// choices open beside it), then the choice.
    fn sub_choice(&mut self, at: (f32, f32), items: &[&str], item: &str, k: usize) {
        self.click(Shell::menu_item(at, items, item));
        assert!(
            self.ui.overlay_open(),
            "{item}'s choices open, the menu stays"
        );
        let sr = self.ui.submenu_shown().expect("its choices shown");
        self.click((sr.x + 30.0, sr.y + 6.0 + k as f32 * 32.0 + 16.0));
    }

    /// What's on screen, with the drawing (and pixels being moved), as PNG in `PP_SAVE`.
    fn save(&mut self, name: &str) {
        let Ok(dir) = std::env::var("PP_SAVE") else {
            return;
        };
        let rgba = self.drawn();
        if std::env::var("PP_SAVE_DOC").is_ok() {
            let (dw, dh) = (self.s.view.doc_w, self.s.view.doc_h);
            let f = std::fs::File::create(format!("{dir}/{name}-doc.png")).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), dw, dh);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .unwrap()
                .write_image_data(self.e.painter.rgba())
                .unwrap();
        }
        let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
        let (w, h) = (self.size.0 as u32, self.size.1 as u32);
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    /// What's on screen, with the drawing (and pixels being moved): RGBA, W×H.
    fn drawn(&mut self) -> Vec<u8> {
        // what the last actions changed shows in the next pass, as in the window
        self.pass();
        let (dw, dh) = (self.s.view.doc_w, self.s.view.doc_h);
        if self.doc.is_none() {
            self.doc = Some(Canvas::new(&self.gpu, dw, dh).unwrap());
        }
        self.e.painter.flush();
        if let Some(c) = &mut self.doc {
            c.upload_all(self.e.painter.rgba());
        }
        match (&self.e.float, &self.moving) {
            (Some(f), Some((_, lift))) if *lift == f.lift => {}
            (Some(f), _) => {
                let mut c = Canvas::new(&self.gpu, f.w.max(1), f.h.max(1)).unwrap();
                c.upload_all(&f.rgba);
                self.moving = Some((c, f.lift));
            }
            (None, _) => self.moving = None,
        }
        let frame =
            DmabufImage::new(&self.gpu, self.size.0 as u32, self.size.1 as u32, &[]).unwrap();
        self.r
            .draw_canvases(
                &self.gpu,
                &frame,
                self.ui.theme.paper,
                self.ui.shown(),
                self.doc.as_mut(),
                self.moving.as_mut().map(|(c, _)| c),
            )
            .unwrap();
        let px = self.gpu.read_back(&frame).unwrap();
        px.chunks(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect()
    }

    /// Paints a rough figure with the brush (strokes through the engine).
    fn scribble(&mut self, cx: f32, cy: f32, r: f32) {
        let tool = self.s.tool;
        self.s.tool = Tool::Brush;
        self.s.brush_id = "aotz-040-marker".into(); // Marker
        self.s.set_brush_px(24.0);
        for k in 0..6 {
            let rr = r * (1.0 - k as f32 * 0.14);
            let pts: Vec<(f32, f32)> = (0..=120)
                .map(|i| {
                    let a = i as f32 / 120.0 * std::f32::consts::TAU;
                    (cx + rr * a.cos(), cy + rr * 0.7 * a.sin())
                })
                .collect();
            self.canvas_drag(&pts);
        }
        self.s.tool = tool;
    }
}

fn painted(e: &Engine) -> usize {
    e.painter
        .layer_rgba(e.painter.active_layer())
        .chunks(4)
        .filter(|p| p[3] > 128)
        .count()
}

#[test]
fn a_right_click_in_the_selection_opens_its_menu_and_its_items_work() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.scribble(700.0, 500.0, 220.0);
    sh.s.tool = Tool::Select;
    sh.canvas_drag(&[(440.0, 240.0), (700.0, 500.0), (960.0, 700.0)]);
    assert!(sh.e.painter.has_selection());
    sh.save("tools-selection");
    // inside: the selection's menu (near its top: the menu is tall, and opens where it
    // fits below)
    let inside = sh.screen((700.0, 250.0));
    sh.right_click(inside);
    assert!(sh.ui.overlay_open());
    sh.save("tools-selection-menu");
    let items = [
        "Cut",
        "Copy",
        "-",
        "Transform",
        "Flip horizontally",
        "Flip vertically",
        "-",
        "Invert selection",
        "Feather selection",
        "Grow selection",
        "Shrink selection",
        "Refine edge…",
        "Stroke…",
        "Select layer contents",
        "Save selection",
        "Quick mask",
        "-",
        "Fill selection",
        "Clear",
    ];
    let before = painted(&sh.e);
    sh.click(Shell::menu_item(inside, &items, "Clear"));
    assert!(!sh.ui.overlay_open());
    assert!(
        painted(&sh.e) < before,
        "Clear took the selected paint away"
    );
    // Ctrl+Z (the shell's) brings it back
    sh.e.apply(&mut sh.s, &Action::Undo);
    assert_eq!(painted(&sh.e), before);
    // outside: the canvas's menu, whose Symmetry turns it on
    // (high up: the menu is tall, and opens where it fits below)
    let outside = sh.screen((150.0, 60.0));
    sh.canvas_menu(outside);
    let canvas_items = [
        "Paste",
        "Select all",
        "Quick mask",
        "-",
        "Guides",
        "Artboards…",
        "3D model…",
        "Symmetry",
        "Snap to guides",
        "Wrap around (seamless tile)",
    ];
    // (its choices: Off, Vertical, Horizontal, Both, then Radial ×3, ×4, ×5, ×6…)
    sh.sub_choice(outside, &canvas_items, "Symmetry", 1);
    assert_eq!(sh.s.tooling.symmetry(), Sym::Vertical);
    sh.canvas_menu(outside);
    sh.sub_choice(outside, &canvas_items, "Symmetry", 7);
    assert_eq!(sh.s.tooling.symmetry(), Sym::Radial);
    assert_eq!(sh.s.tooling.guides.symmetry.n, 6.0, "radial with 6 copies");
    sh.canvas_menu(outside);
    sh.sub_choice(outside, &canvas_items, "Symmetry", 0);
    assert_eq!(sh.s.tooling.symmetry(), Sym::Off);
    // the last choice, Radial: custom count…: radial on, and the settings with its
    // Copies slider (any count 2–24)
    sh.canvas_menu(outside);
    sh.sub_choice(outside, &canvas_items, "Symmetry", 12);
    assert_eq!(sh.s.tooling.symmetry(), Sym::Radial);
    sh.pass();
    assert!(sh.ui.overlay_open(), "the guides' settings, with Copies");
    assert!(
        sh.ui.rect_of("canvas/guides/copies").is_some(),
        "the Copies slider shows"
    );
    sh.key("Escape", None, false, false);
    sh.canvas_menu(outside);
    sh.sub_choice(outside, &canvas_items, "Symmetry", 0);
    assert_eq!(sh.s.tooling.symmetry(), Sym::Off);
    sh.canvas_menu(outside);
    sh.click(Shell::menu_item(outside, &canvas_items, "Guides"));
    // (the guides' settings open: the grid switched on there)
    sh.pass();
    assert!(sh.ui.overlay_open(), "the guides' settings");
    sh.s.actions
        .push(crate::state::Action::Other("Grid".into()));
    sh.pass();
    assert!(sh.s.tooling.grid());
    sh.save("tools-grid-symmetry");
    let _ = SELECTION_MENU;
}

/// The canvas menu's Grayscale, Notan and Squint views change how the canvas shows (grey;
/// 2 tones, 3, off; blurred), not the drawing.
#[test]
fn the_canvas_menu_s_views_change_how_it_shows() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.colour = [0.9, 0.2, 0.1, 1.0];
    sh.scribble(700.0, 500.0, 220.0);
    sh.e.painter.flush();
    let doc = sh.e.painter.rgba().to_vec();
    // the most strongly coloured point of the drawing (its neighbours too), and where it
    // shows
    let dw = sh.s.view.doc_w as usize;
    let red = |x: usize, y: usize| {
        (0..9)
            .map(|k| {
                let i = ((y + k / 3 - 1) * dw + x + k % 3 - 1) * 4;
                doc[i] as i32 - doc[i + 1] as i32
            })
            .min()
            .unwrap()
    };
    let (dx, dy) = (1..sh.s.view.doc_h as usize - 1)
        .flat_map(|y| (1..dw - 1).map(move |x| (x, y)))
        .max_by_key(|&(x, y)| red(x, y))
        .unwrap();
    assert!(red(dx, dy) > 100, "painted in colour");
    let (px, py) = sh.screen((dx as f32 + 0.5, dy as f32 + 0.5));
    let at = |rgba: &[u8]| {
        let i = (py as usize * W as usize + px as usize) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    let colour = at(&sh.drawn());
    assert!(colour[0] > colour[1] + 60, "in colour: {colour:?}");
    let items = [
        "Paste",
        "Select all",
        "Quick mask",
        "-",
        "Guides",
        "Artboards…",
        "3D model…",
        "Symmetry",
        "Snap to guides",
        "Wrap around (seamless tile)",
        "-",
        "Rotate view",
        "Flip view",
        "Reset view",
        "-",
        "Grayscale view",
        "Notan view",
        "Squint view",
        "Colour-blind view",
    ];
    let menu_at = sh.screen((60.0, 60.0));
    let pick = |sh: &mut Shell, item: &str| {
        sh.canvas_menu(menu_at);
        assert!(sh.ui.overlay_open(), "the canvas menu");
        sh.click(Shell::menu_item(menu_at, &items, item));
        assert!(!sh.ui.overlay_open(), "{item} closes the menu");
    };
    // grey: equal channels where the paint is
    pick(&mut sh, "Grayscale view");
    assert!(sh.s.look.grey);
    let grey = at(&sh.drawn());
    assert!(
        grey[0].abs_diff(grey[1]) <= 1 && grey[1].abs_diff(grey[2]) <= 1,
        "grey: {grey:?}"
    );
    sh.save("tools-look-grey");
    // notan's choices: off, 2 tones, 3; its tones are only 0, 0.55 and 1
    let notan = |sh: &mut Shell, k: usize| {
        sh.canvas_menu(menu_at);
        sh.sub_choice(menu_at, &items, "Notan view", k);
        assert!(!sh.ui.overlay_open(), "a choice closes the menu");
    };
    notan(&mut sh, 1);
    assert_eq!(sh.s.look.notan, 2);
    let n2 = sh.drawn();
    assert!(
        n2.chunks(4)
            .take(W as usize * H as usize)
            .any(|p| p[..3] == [0, 0, 0]),
        "notan 2: black"
    );
    assert!(
        [[0; 3], [255; 3]].contains(&at(&n2)),
        "notan 2: {:?}",
        at(&n2)
    );
    sh.save("tools-look-notan2");
    notan(&mut sh, 2);
    assert_eq!(sh.s.look.notan, 3);
    let n3 = at(&sh.drawn());
    assert!(
        [[0; 3], [140; 3], [255; 3]].contains(&n3),
        "notan 3: {n3:?}"
    );
    notan(&mut sh, 0);
    assert_eq!(sh.s.look.notan, 0);
    assert!(sh.s.look.grey, "grey stays on under notan");
    pick(&mut sh, "Grayscale view");
    assert!(!sh.s.look.grey);
    assert_eq!(at(&sh.drawn()), colour, "back as it was");
    // squint: blurred, so the sharp edge between paint and paper softens
    pick(&mut sh, "Squint view");
    assert!(sh.s.look.squint);
    let sharp = sh.drawn();
    sh.save("tools-look-squint");
    pick(&mut sh, "Squint view");
    assert!(!sh.s.look.squint);
    let plain = sh.drawn();
    assert_ne!(sharp, plain, "squint changes what shows");
    // colour-blind views: deuteranopia shows the red as a dull yellow-brown (red and green
    // close), the same numbers as `colour::vision`; Off is as it was
    sh.canvas_menu(menu_at);
    sh.sub_choice(menu_at, &items, "Colour-blind view", 2);
    assert!(!sh.ui.overlay_open(), "a choice closes the menu");
    assert_eq!(sh.s.look.vision, ::colour::vision::Vision::Deuteranopia);
    let seen = at(&sh.drawn());
    let want = ::colour::vision::Vision::Deuteranopia
        .converter()
        .rgb8(colour);
    assert!(
        (0..3).all(|i| seen[i].abs_diff(want[i]) <= 3),
        "deuteranopia: {seen:?} vs {want:?}"
    );
    assert!(
        (seen[0] as i32 - seen[1] as i32).abs() < (colour[0] as i32 - colour[1] as i32) / 3,
        "red and green come close: {seen:?}"
    );
    sh.save("tools-look-deuteranopia");
    // over grey: still grey
    sh.key("y", Some("y"), true, false);
    assert!(sh.s.look.grey, "Ctrl+Y: grey on");
    let g = at(&sh.drawn());
    assert!(
        g[0].abs_diff(g[1]) <= 1 && g[1].abs_diff(g[2]) <= 1,
        "{g:?}"
    );
    sh.key("y", Some("y"), true, false);
    assert!(!sh.s.look.grey, "Ctrl+Y: grey off");
    sh.canvas_menu(menu_at);
    sh.sub_choice(menu_at, &items, "Colour-blind view", 0);
    assert_eq!(sh.s.look.vision, ::colour::vision::Vision::Normal);
    assert_eq!(at(&sh.drawn()), colour, "back as it was");
    // only on screen: the drawing is as it was
    assert!(
        sh.e.painter.rgba() == doc.as_slice(),
        "the drawing is untouched"
    );
}

#[test]
fn keys_select_copy_paste_clear_and_transform() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.scribble(500.0, 400.0, 150.0);
    let before = painted(&sh.e);
    sh.key("a", Some("a"), true, false);
    assert!(sh.e.painter.has_selection(), "Ctrl+A selects all");
    sh.key("c", Some("c"), true, false);
    assert!(sh.s.tooling.has_clip, "Ctrl+C copies");
    sh.key("Delete", None, false, false);
    assert_eq!(painted(&sh.e), 0, "Delete clears");
    sh.key("v", Some("v"), true, true);
    assert_eq!(painted(&sh.e), before, "Ctrl+Shift+V pastes in place");
    assert_ne!(sh.s.tool, Tool::Transform);
    sh.key("Escape", None, false, false);
    assert!(!sh.e.painter.has_selection(), "Escape deselects");
    // V picks Transform: its box around the whole layer's paint at once; a press in it lifts
    // the pixels and the drag moves them on the GPU
    sh.key("v", Some("v"), false, false);
    assert_eq!(sh.s.tool, Tool::Transform);
    assert!(sh.s.tooling.transform.is_some() && sh.e.float.is_none());
    sh.canvas_drag(&[(500.0, 400.0), (650.0, 450.0), (800.0, 500.0)]);
    assert!(sh.e.float.is_some() && sh.s.moving.is_some());
    // the box's handles are drawn, and the lifted pixels move with it
    sh.save("tools-transform-moving");
    sh.key("Return", None, false, false);
    assert!(sh.e.float.is_none() && sh.s.tooling.transform.is_none());
    assert_eq!(sh.s.tool, Tool::Transform);
    sh.save("tools-transform-kept");
    // U picks Shape (again: back to the tool before it); its kind from its settings
    sh.key("u", Some("u"), false, false);
    assert_eq!(sh.s.tool, Tool::Shape);
    sh.key("u", Some("u"), false, false);
    assert_eq!(sh.s.tool, Tool::Transform, "U again: back");
    sh.key("u", Some("u"), false, false);
    assert_eq!(sh.s.tool, Tool::Shape);
    sh.s.tooling.shape_kind = sh.s.tooling.shape_kind.next();
    assert_eq!(sh.s.tooling.shape_kind, ShapeKind::Rectangle);
    sh.canvas_drag(&[(1200.0, 200.0), (1500.0, 350.0), (1700.0, 500.0)]);
    sh.s.tooling.shape_kind = sh.s.tooling.shape_kind.next();
    sh.canvas_drag(&[(1200.0, 600.0), (1500.0, 800.0)]);
    let (a, b) = (sh.sample((1200.0, 900.0)), sh.sample((1700.0, 1000.0)));
    sh.e.pointer(&mut sh.s, Phase::Down, a);
    sh.e.pointer(&mut sh.s, Phase::Move, b);
    sh.pass();
    assert!(sh.s.tooling.shape.is_some());
    sh.save("tools-shapes");
    sh.e.pointer(&mut sh.s, Phase::Up, b);
}

#[test]
fn text_is_typed_with_the_keys_tool_letters_included() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.tool = Tool::Text;
    sh.canvas_drag(&[(300.0, 300.0), (300.0, 300.0)]);
    assert!(sh.s.tooling.text.is_some());
    // "b", "e", "i", "v"… are tools' keys: while typing they're letters
    sh.typed("Bevel, mind it");
    assert_eq!(sh.s.tooling.text.as_ref().unwrap().text, "Bevel, mind it");
    assert_eq!(sh.s.tool, Tool::Text);
    sh.key("BackSpace", None, false, false);
    sh.key("Return", None, false, true);
    sh.typed("Hi");
    assert_eq!(
        sh.s.tooling.text.as_ref().unwrap().text,
        "Bevel, mind i\nHi"
    );
    assert!(painted(&sh.e) > 1000);
    sh.save("tools-text-typing");
    sh.key("Return", None, false, false);
    assert!(sh.s.tooling.text.is_none());
    let kept = painted(&sh.e);
    assert!(kept > 1000);
    // the keys are tools' keys again
    sh.key("b", Some("b"), false, false);
    assert_eq!(sh.s.tool, Tool::Brush);
    sh.e.apply(&mut sh.s, &Action::Undo);
    assert_eq!(painted(&sh.e), 0, "the text was one undo step");
}

#[test]
fn the_pills_button_opens_the_brush_settings_and_they_change_the_brush() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    // the pill's button: 32 px, 8 in from the pill's right; find it by its tooltip area
    let r = crate::shell::layout::regions(W, H, Workspace::Draw).canvas;
    // press along the pill's row until the pop-up opens
    let mut opened = false;
    for dx in (100..420).step_by(8) {
        sh.click((r.x + 16.0 + dx as f32, r.y + 14.0 + 22.0));
        if sh.ui.overlay_open() {
            opened = true;
            break;
        }
    }
    assert!(opened, "the pill's settings button opens the pop-up");
    // and a pen's press there is the pill's, not a dot drawn under it (the window routes
    // presses inside `canvas_ui` to the interface)
    let b = (r.x + 16.0 + 100.0, r.y + 14.0 + 22.0);
    assert!(
        sh.s.canvas_ui.iter().any(|q| q.contains(b.0, b.1)),
        "the pill is kept from the tools"
    );
    sh.save("tools-brush-settings");
    // its opacity slider (the second): drag it to the left end
    let x = r.x + 16.0 + 16.0;
    let pop_y = r.y + 66.0;
    // heading, Size label+slider, Opacity label+slider (the toolkit's column, 18 apart)
    let mut found = false;
    for y in (0..240).step_by(4) {
        let p = (x + 2.0, pop_y + y as f32);
        let before = sh.s.panel.opacity;
        sh.ui.pointer_moved(p.0, p.1);
        sh.pass();
        sh.ui.pointer_button(true);
        sh.pass();
        sh.ui.pointer_button(false);
        sh.pass();
        if sh.s.panel.opacity != before {
            found = true;
            break;
        }
        if sh.s.brush_scale != 1.0 {
            // that was the size slider
            sh.s.brush_scale = 1.0;
        }
    }
    assert!(found, "a slider in the pop-up sets the opacity");
    assert!(sh.s.panel.opacity < 10.0, "{}", sh.s.panel.opacity);
    let _ = SETTINGS;
    // the brush then paints see-through
    let mut b = Engine::brush(&sh.s).unwrap();
    tune_brush(&mut b, &sh.s);
    // (the slider scales the brush's own opacity: brush::set_opacity)
    let natural = Engine::brush(&{
        let mut s = sh.s.clone();
        s.panel.opacity = 100.0;
        s
    })
    .unwrap()
    .get(hokusai::BrushSetting::Opaque)
    .base_value;
    assert!(b.get(hokusai::BrushSetting::Opaque).base_value < natural * 0.1);
}

/// A plain picture (PNG bytes), `w` × `h`, one colour.
fn png_of(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(c));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

impl Shell {
    /// Where a widget the reference's viewer drew is (its hits, in tests).
    fn ref_hit(&self, name: &str) -> Rect {
        self.s
            .panel
            .hits
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} isn't drawn"))
            .1
    }

    /// A press and drag on the screen (logical), routed as the window routes it: on the
    /// reference with "Draw on it", through the picture; else through the canvas's view.
    fn screen_drag(&mut self, pts: &[(f32, f32)]) {
        let n = pts.len();
        for (i, p) in pts.iter().enumerate() {
            let phase = match i {
                0 => Phase::Down,
                _ if i == n - 1 => Phase::Up,
                _ => Phase::Move,
            };
            if i == 0 {
                self.s.tooling.refs.pen_on =
                    crate::shell::refs::press_on(&self.s, &self.ui, p.0, p.1);
            }
            let d = crate::shell::refs::doc_point(&self.s, self.canvas, p.0, p.1);
            let smp = self.sample(d);
            self.e.pointer(&mut self.s, phase, smp);
            self.pass();
        }
    }
}

/// The reference in the panel: its buttons and tools fit the panel; "Draw on it" draws on
/// the canvas where that point of the picture lies (not where the pointer is), only on the
/// part of the picture showing (zoomed in, the buttons around stay buttons); "Show drawing"
/// lays the drawing over it, mirrored with the picture, made again only when something
/// changed, and not while playing or hidden.
#[test]
fn drawing_on_the_reference_in_the_panel() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    use crate::shell::refs;
    sh.s.tooling
        .refs
        .add("wide.png", png_of(400, 200, [255, 255, 255, 255]))
        .unwrap();
    // in the corner: the top of the side panel
    sh.s.settings.reference.place = "corner".into();
    sh.s.settings.reference.shown = true;
    sh.pass();
    sh.pass();
    let panel = crate::shell::layout::regions_with(
        W,
        H,
        sh.s.workspace,
        sh.s.settings.left_handed,
        &sh.s.settings.layout,
    )
    .panel;
    // every button inside the panel, none over another
    let names = [
        "add", "prev", "next", "flip", "grid", "pick", "remove", "squint", "draw", "show",
    ];
    let rects: Vec<Rect> = names
        .iter()
        .map(|n| sh.ref_hit(&format!("refs/panel/{n}")))
        .collect();
    for (n, r) in names.iter().zip(&rects) {
        assert!(
            r.x >= panel.x && r.right() <= panel.right() - 8.0 && r.bottom() <= panel.bottom(),
            "{n} at {r:?}, the panel {panel:?}"
        );
    }
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert!(
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y,
                "{a:?} over {b:?}"
            );
        }
    }
    // Draw on it
    let draw = sh.ref_hit("refs/panel/draw");
    sh.click((draw.x + draw.w / 2.0, draw.y + draw.h / 2.0));
    assert!(sh.s.tooling.refs.view.draw_on);
    assert!(
        sh.s.tooling.refs.view.show_drawing,
        "the drawing shows over it too"
    );
    sh.pass();
    let a = sh.s.tooling.refs.pen_area.expect("where a pen on it draws");
    let near = |p: f32, q: f32| (p - q).abs() < 0.01;
    assert!(
        near(a.hit.x, a.screen.x)
            && near(a.hit.y, a.screen.y)
            && near(a.hit.w, a.screen.w)
            && near(a.hit.h, a.screen.h),
        "fitted: all of it: {:?} {:?}",
        a.hit,
        a.screen
    );
    let mid = (a.hit.x + a.hit.w / 2.0, a.hit.y + a.hit.h / 2.0);
    assert!(refs::press_on(&sh.s, &sh.ui, mid.0, mid.1).is_some());
    let flip = sh.ref_hit("refs/panel/flip");
    assert!(refs::press_on(&sh.s, &sh.ui, flip.x + 4.0, flip.y + 4.0).is_none());
    // zoomed in: the picture runs past the viewer, over its buttons: they stay buttons
    sh.s.tooling.refs.view.zoom = 6.0;
    sh.pass();
    let z = sh.s.tooling.refs.pen_area.unwrap();
    let dc = (draw.x + draw.w / 2.0, draw.y + draw.h / 2.0);
    assert!(
        z.screen.contains(dc.0, dc.1),
        "(the picture covers Draw on it)"
    );
    assert!(
        refs::press_on(&sh.s, &sh.ui, dc.0, dc.1).is_none(),
        "not drawn on"
    );
    sh.click(dc);
    assert!(!sh.s.tooling.refs.view.draw_on, "Draw on it pressed: off");
    sh.click(dc);
    sh.s.tooling.refs.view.zoom = 1.0;
    sh.pass();
    // a stroke across the picture's left quarter, on its middle row: on the canvas, the
    // same place of the picture laid on it (fitted and centred)
    sh.s.tool = Tool::Brush;
    sh.s.brush_id = "aotz-040-marker".into();
    sh.s.set_brush_px(12.0);
    let a = sh.s.tooling.refs.pen_area.unwrap();
    let y = a.hit.y + a.hit.h / 2.0;
    let pts: Vec<(f32, f32)> = (0..=20)
        .map(|i| (a.hit.x + a.hit.w * (0.15 + 0.2 * i as f32 / 20.0), y))
        .collect();
    let before = painted(&sh.e);
    sh.screen_drag(&pts);
    assert!(sh.s.tooling.refs.pen_on.is_some());
    assert!(painted(&sh.e) > before, "it drew");
    let (dw, dh) = (sh.e.painter.width(), sh.e.painter.height());
    let on = refs::picture_on_canvas(dw as f32, dh as f32, 400.0, 200.0);
    let px = sh.e.painter.layer_rgba(sh.e.painter.active_layer());
    let alpha_at = |x: f32, y: f32| px[((y as u32 * dw + x as u32) * 4 + 3) as usize];
    let (cx, cy) = (on[0] + on[2] * 0.25, on[1] + on[3] * 0.5);
    assert!(
        alpha_at(cx, cy) > 128,
        "drawn where the picture's point lies"
    );
    assert_eq!(
        alpha_at(on[0] + on[2] * 0.75, cy),
        0,
        "not on the other side"
    );
    // drawing on the canvas itself still goes through the view
    let c = sh.screen((dw as f32 * 0.5, dh as f32 * 0.1));
    sh.screen_drag(&[c, (c.0 + 30.0, c.1), (c.0 + 60.0, c.1)]);
    assert!(sh.s.tooling.refs.pen_on.is_none());
    let px = sh.e.painter.layer_rgba(sh.e.painter.active_layer());
    let at = ((dh as f32 * 0.1) as u32 * dw + (dw as f32 * 0.5) as u32 + 2) as usize * 4 + 3;
    assert!(px[at] > 128, "the canvas drawn on at the pointer");

    // the drawing over the picture: made once the canvas's picture changed
    sh.s.tooling.refs.picture_changes += 1;
    assert!(refs::mirror_due(&sh.s, false).is_some(), "due");
    refs::mirror_tick(&mut sh.e, &mut sh.s);
    let (key, stamp, m) = sh.s.tooling.refs.mirror.clone().expect("made");
    assert!(
        refs::mirror_due(&sh.s, false).is_none(),
        "nothing new: not due"
    );
    let p = sh.s.tooling.refs.current().unwrap().clone();
    let m_at = |m: &[u8], u: f32| m[(((p.h / 2) * p.w + (u * p.w as f32) as u32) * 4) as usize];
    assert!(
        m_at(&m, 0.25) < 128,
        "the line, darker, where it lies on the picture"
    );
    assert_eq!(m_at(&m, 0.75), 255, "the picture elsewhere");
    // nothing changed: not made again
    refs::mirror_tick(&mut sh.e, &mut sh.s);
    assert_eq!(sh.s.tooling.refs.mirror.as_ref().unwrap().1, stamp);
    // flipped: the drawing too, made again (within a quarter of a second: when due)
    sh.s.tooling.refs.view.flip = true;
    let due = refs::mirror_due(&sh.s, false).expect("due");
    assert!(
        due > std::time::Instant::now(),
        "a quarter of a second after the last"
    );
    refs::mirror_tick(&mut sh.e, &mut sh.s);
    assert_eq!(sh.s.tooling.refs.mirror.as_ref().unwrap().0, key, "not yet");
    sh.s.tooling.refs.mirror_at = None;
    refs::mirror_tick(&mut sh.e, &mut sh.s);
    let (_, _, m) = sh.s.tooling.refs.mirror.clone().unwrap();
    assert!(m_at(&m, 0.75) < 128 && m_at(&m, 0.25) == 255, "mirrored");
    // a stroke undone: made again from the picture as it is
    sh.e.apply(&mut sh.s, &crate::state::Action::Undo);
    sh.e.apply(&mut sh.s, &crate::state::Action::Undo);
    sh.s.tooling.refs.picture_changes += 1;
    sh.s.tooling.refs.mirror_at = None;
    refs::mirror_tick(&mut sh.e, &mut sh.s);
    let (_, _, m) = sh.s.tooling.refs.mirror.clone().unwrap();
    assert_eq!(m_at(&m, 0.75), 255, "undone: gone from over the picture");
    // playing, or the viewer hidden: not made (nor due)
    sh.s.tooling.refs.picture_changes += 1;
    sh.s.playing = true;
    assert!(refs::mirror_due(&sh.s, false).is_none());
    sh.s.playing = false;
    assert!(
        refs::mirror_due(&sh.s, true).is_none(),
        "not while stroking"
    );
    sh.s.settings.reference.shown = false;
    sh.pass();
    assert!(!sh.s.tooling.refs.showing);
    assert!(refs::mirror_due(&sh.s, false).is_none());
    assert!(sh.s.tooling.refs.pen_area.is_none(), "nothing to draw on");
}

/// Beside the canvas: its share of the canvas's width, its divider dragged; in a window of
/// its own: over the canvas (presses there are its own), moved by its top, sized by its
/// corner, closed; Alt+R shows and hides either, the panel there or not.
#[test]
fn the_reference_beside_the_canvas_and_in_a_window() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.tooling
        .refs
        .add("tall.png", png_of(100, 300, [200, 200, 200, 255]))
        .unwrap();
    let alt_r = |sh: &mut Shell| {
        sh.ui.key(Key {
            name: "r".into(),
            text: Some("r".into()),
            ctrl: false,
            shift: false,
            alt: true,
        });
        sh.pass();
    };
    // (no panel: the hits the viewers record are the panel's, cleared as it's built)
    sh.s.settings.layout.dock = false;
    sh.pass();
    let whole = sh.canvas;
    sh.s.settings.reference.place = "side".into();
    alt_r(&mut sh);
    assert!(sh.s.settings.reference.shown, "Alt+R: shown");
    sh.pass();
    assert!(
        sh.canvas.w < whole.w * 0.7,
        "the canvas gives up part of its width"
    );
    let flip = sh.ref_hit("refs/side/flip");
    assert!(flip.x > sh.canvas.right(), "the reference beside it");
    // the divider, dragged left: the reference wider (no more than three quarters)
    let split = sh.s.settings.reference.split;
    let card_right = sh.canvas.right() + 12.0;
    let dx = card_right + 5.0;
    let dy = sh.canvas.y + sh.canvas.h / 2.0;
    sh.ui.pointer_moved(dx, dy);
    sh.pass();
    sh.ui.pointer_button(true);
    sh.pass();
    sh.ui.pointer_moved(dx - 200.0, dy);
    sh.pass();
    sh.ui.pointer_button(false);
    sh.pass();
    assert!(sh.s.settings.reference.split > split + 0.05, "wider");
    sh.ui.pointer_moved(10.0, dy);
    sh.pass();
    assert!(sh.s.settings.reference.split <= 0.75);
    // hidden again (no panel): Alt+R still works
    alt_r(&mut sh);
    assert!(
        !sh.s.settings.reference.shown,
        "Alt+R: hidden, the panel not there"
    );
    // in a window of its own
    sh.s.settings.reference.place = "float".into();
    alt_r(&mut sh);
    assert!(sh.s.settings.reference.shown);
    sh.s.settings.reference.float = crate::settings::FloatRect {
        x: whole.x + 100.0,
        y: whole.y + 100.0,
        w: 360.0,
        h: 420.0,
    };
    sh.pass();
    sh.pass();
    let fl = sh.s.settings.reference.float;
    let inside = (fl.x + fl.w / 2.0, fl.y + fl.h / 2.0);
    assert!(sh.canvas.contains(inside.0, inside.1), "(over the canvas)");
    assert!(
        sh.ui.over_overlay(inside.0, inside.1),
        "presses there are its own"
    );
    // its buttons and tools fit inside it
    for n in ["remove", "show", "draw"] {
        let r = sh.ref_hit(&format!("refs/float/{n}"));
        assert!(
            r.right() <= fl.x + fl.w && r.bottom() <= fl.y + fl.h,
            "{n} at {r:?} in {fl:?}"
        );
    }
    // "Draw on it" there: a press on its picture draws through it, over the canvas
    let draw = sh.ref_hit("refs/float/draw");
    sh.click((draw.x + draw.w / 2.0, draw.y + draw.h / 2.0));
    sh.pass();
    let a = sh.s.tooling.refs.pen_area.expect("its picture");
    assert!(a.floating);
    let mid = (a.hit.x + a.hit.w / 2.0, a.hit.y + a.hit.h / 2.0);
    assert!(sh.canvas.contains(mid.0, mid.1));
    let got = crate::shell::refs::press_on(&sh.s, &sh.ui, mid.0, mid.1).expect("on it");
    sh.s.tooling.refs.pen_on = Some(got);
    let d = crate::shell::refs::doc_point(&sh.s, sh.canvas, mid.0, mid.1);
    let (dw, dh) = (sh.e.painter.width() as f32, sh.e.painter.height() as f32);
    assert!(
        (d.0 - dw / 2.0).abs() < 2.0 && (d.1 - dh / 2.0).abs() < 2.0,
        "the picture's middle: the canvas's middle, not the point under it: {d:?}"
    );
    sh.s.tooling.refs.pen_on = None;
    // moved by its top
    let (bx, by) = (fl.x + 40.0, fl.y + 16.0);
    sh.ui.pointer_moved(bx, by);
    sh.pass();
    sh.ui.pointer_button(true);
    sh.pass();
    sh.ui.pointer_moved(bx + 50.0, by + 30.0);
    sh.pass();
    sh.ui.pointer_button(false);
    sh.pass();
    let moved = sh.s.settings.reference.float;
    assert!(
        (moved.x - (fl.x + 50.0)).abs() < 1.0 && (moved.y - (fl.y + 30.0)).abs() < 1.0,
        "{moved:?}"
    );
    // sized by its corner (no smaller than its tools need)
    let (cx, cy) = (moved.x + moved.w - 9.0, moved.y + moved.h - 9.0);
    sh.ui.pointer_moved(cx, cy);
    sh.pass();
    sh.ui.pointer_button(true);
    sh.pass();
    sh.ui.pointer_moved(cx - 400.0, cy - 400.0);
    sh.pass();
    sh.ui.pointer_button(false);
    sh.pass();
    let sized = sh.s.settings.reference.float;
    assert!(sized.w < moved.w && sized.h < moved.h, "{sized:?}");
    assert!(sized.w >= 280.0 && sized.h >= 330.0);
    // closed (its viewer's ×)
    let x = sh.ref_hit("refs/float/hide");
    sh.click((x.x + x.w / 2.0, x.y + x.h / 2.0));
    assert!(!sh.s.settings.reference.shown, "closed");
    assert!(
        !sh.ui.over_overlay(inside.0, inside.1),
        "the canvas takes presses again"
    );
}

/// The reference in each of its three places, as the current app's: at the top of the side
/// panel above its tabs (the panel's tab kept), beside the canvas, in a window; the place
/// picked in the viewer itself; one switch (View › Reference pictures, Alt+R) for all three.
#[test]
fn the_reference_shows_in_its_three_places() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let ws = sh.s.workspace.index();
    sh.s.panel_tab[ws] = 1;
    // corner: at the top of the panel, the panel's own tab under it
    sh.s.settings.reference.place = "corner".into();
    crate::shell::refs::toggle(&mut sh.s);
    sh.pass();
    sh.pass();
    assert!(sh.s.settings.layout.dock);
    let add = sh.ref_hit("refs/panel/add");
    let panel = crate::shell::layout::regions_with(
        W,
        H,
        sh.s.workspace,
        sh.s.settings.left_handed,
        &sh.s.settings.layout,
    )
    .panel;
    assert!(
        add.y < panel.y + panel.h * 0.5,
        "at the panel's top: {add:?}"
    );
    assert_eq!(sh.s.panel_tab[ws], 1, "the tab stays");
    assert!(
        crate::shell::panel::tabs_for(Workspace::Draw)
            .iter()
            .all(|t| t.0 != "Reference"),
        "no tab of its own"
    );
    // its viewer's ×: hidden
    let x = sh.ref_hit("refs/panel/hide");
    sh.click((x.x + x.w / 2.0, x.y + x.h / 2.0));
    assert!(!sh.s.settings.reference.shown);
    // beside the canvas: shown even before a picture is added
    sh.s.settings.reference.place = "side".into();
    crate::shell::refs::toggle(&mut sh.s);
    sh.pass();
    sh.pass();
    let canvas = sh.s.panel.canvas;
    let side = sh.ref_hit("refs/side/add");
    assert!(
        side.x > canvas.right(),
        "beside the canvas: {side:?}, {canvas:?}"
    );
    // in a window
    sh.s.settings.reference.place = "float".into();
    sh.pass();
    sh.pass();
    let fl = sh.ref_hit("refs/float/add");
    let f = sh.s.settings.reference.float;
    assert!(fl.x >= f.x && fl.y >= f.y, "in its window: {fl:?}, {f:?}");
    // hidden and shown again by the one switch, in whichever place
    crate::shell::refs::toggle(&mut sh.s);
    assert!(!sh.s.settings.reference.shown);
    crate::shell::refs::toggle(&mut sh.s);
    assert!(sh.s.settings.reference.shown);
    assert_eq!(sh.s.settings.reference.place, "float");
}

/// The ring's "Brush type": a pop-up of brushes beside it; one clicked is the brush.
#[test]
fn the_quick_rings_brush_type_picks_a_brush() {
    use crate::shell::ring::{self, Spot};
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.panel.picker.category = "pencils".into();
    // (a search typed in the Brushes tab isn't the pop-up's)
    sh.s.panel.picker.query = "ink".into();
    let at = sh.screen((200.0, 200.0));
    let spots = ring::spots(&sh.s);
    let n = spots.len();
    let c = ring::middle(Rect::new(0.0, 0.0, W, H), at, n);
    let i = spots.iter().position(|s| *s == Spot::BrushType).unwrap();
    sh.right_click(at);
    sh.click(ring::spot_at(c, i, n));
    sh.pass();
    assert!(sh.ui.overlay_open(), "the brushes pop-up");
    sh.save("tools-quick-ring-brushes");
    // its list: rows 32 tall under the kind's row (popup padding 14, row 32, gap)
    let ids = crate::shell::brushes_ui::in_kind(&sh.s, "pencils");
    assert!(ids.len() > 2);
    // (beside the ring on its right; the list under the kind's row: 14 in, 32, a gap)
    let px = c.0 + ring::radius(n) + ring::BUTTON / 2.0 + 12.0;
    let top = (c.1 - 280.0).max(8.0);
    let before = sh.s.brush_id.clone();
    let third = ids[2].clone();
    assert_ne!(third, before);
    // the third row's middle
    sh.click((px + 140.0, top + 14.0 + 32.0 + 8.0 + 2.0 * 60.0 + 30.0));
    let picked = sh.s.brush_id == third;
    assert!(picked, "a brush clicked is the brush");
    assert!(ids.contains(&sh.s.brush_id));
    assert!(!sh.ui.overlay_open(), "and the pop-up goes");
    assert_eq!(sh.s.panel.picker.query, "ink", "the tab's search kept");
    // the kind's name: a click lists the kinds, one clicked shows its brushes
    sh.right_click(at);
    sh.click(ring::spot_at(c, i, n));
    sh.pass();
    sh.click((px + 140.0, top + 14.0 + 16.0));
    assert!(sh.s.panel.ring_kinds_open, "the kinds listed");
    sh.save("tools-quick-ring-kinds");
    // (Favourites, Recent, My brushes, then the library's: its first, the fourth row)
    sh.click((px + 140.0, top + 14.0 + 32.0 + 8.0 + 3.0 * 32.0 + 16.0));
    assert!(!sh.s.panel.ring_kinds_open, "back to the brushes");
    assert_eq!(
        sh.s.panel.ring_kind,
        crate::shell::engine::brushes::CATEGORIES[0].0
    );
    assert!(sh.ui.overlay_open(), "the pop-up stays");
}

/// A right-click on the canvas opens the quick ring: its tools pick that tool, Undo keeps
/// it open, its colour opens the colour pop-up beside it, and a press elsewhere closes it.
#[test]
fn the_quick_ring_picks_tools_and_opens_the_colours_beside_it() {
    use crate::shell::ring::{self, Spot};
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let at = sh.screen((200.0, 200.0));
    let spots = ring::spots(&sh.s);
    let n = spots.len();
    let c = ring::middle(Rect::new(0.0, 0.0, W, H), at, n);
    let spot = |x: Spot| ring::spot_at(c, spots.iter().position(|s| *s == x).unwrap(), n);
    sh.right_click(at);
    sh.save("tools-quick-ring");
    sh.click(spot(Spot::Tool(Tool::Eraser)));
    assert_eq!(sh.s.tool, Tool::Eraser);
    assert!(!sh.ui.overlay_open(), "a tool closes the ring");
    // E pressed now goes back: the ring's tool is remembered as come to from the brush
    sh.right_click(at);
    sh.click(spot(Spot::Undo));
    assert!(sh.ui.overlay_open(), "the ring stays after Undo");
    // a press elsewhere closes it
    sh.click((W - 40.0, H / 2.0));
    sh.pass();
    assert!(!sh.ui.overlay_open(), "closed");
    // the colour: its pop-up beside the ring, and a colour picked there is the colour
    sh.right_click(at);
    sh.click(spot(Spot::Colour));
    sh.pass();
    assert!(sh.ui.overlay_open(), "the colour pop-up");
    let pop = sh.s.tools.popup_at.expect("opened from the ring");
    assert!(
        pop.0 >= c.0 + ring::radius(n),
        "beside the ring, on its right: {pop:?} {c:?}"
    );
    sh.save("tools-quick-ring-colour");
    let before = sh.s.colour;
    let l = sh.s.tools.layout.popup.clone().expect("its layout");
    assert!(
        l.rect.x >= c.0 + ring::radius(n),
        "drawn beside the ring: {:?}",
        l.rect
    );
    // (low in the saturation and value square: a dark colour)
    sh.click((l.sv.x + l.sv.w * 0.7, l.sv.bottom() - 8.0));
    assert_ne!(sh.s.colour, before, "picked there");
}

/// Everything (after Colour): the timeline below, every tool in the column, every tab in
/// the panel; its tab is in the header between Colour and Review.
#[test]
fn everything_shows_the_whole_suite() {
    let Some(mut sh) = Shell::new(Workspace::Everything) else {
        return;
    };
    sh.pass();
    let r = crate::shell::layout::regions(W, H, Workspace::Everything);
    assert_eq!(
        r.strip.h,
        crate::shell::layout::strip_height(Workspace::Animate),
        "the timeline's room"
    );
    let tools = crate::shell::tools::rail_tools(Workspace::Everything);
    for t in crate::shell::tools::rail_tools(Workspace::Draw)
        .iter()
        .chain(crate::shell::tools::rail_tools(Workspace::Animate))
        .chain(crate::shell::tools::rail_tools(Workspace::Colour))
    {
        assert!(tools.contains(t), "{t:?} in Everything's column");
    }
    let tabs: Vec<&str> = crate::shell::panel::tabs_for(Workspace::Everything)
        .iter()
        .map(|t| t.0)
        .collect();
    for w in [Workspace::Draw, Workspace::Animate, Workspace::Colour] {
        for t in crate::shell::panel::tabs_for(w) {
            assert!(tabs.contains(&t.0), "{} tab in Everything's panel", t.0);
        }
    }
    let names: Vec<&str> =
        sh.s.settings
            .workspaces
            .iter()
            .map(|w| w.name.as_str())
            .collect();
    assert_eq!(
        &names[..5],
        ["Draw", "Animate", "Colour", "Everything", "Review"],
        "its tab after Colour"
    );
    sh.save("everything");
}

/// Submenus: by the window's right edge the choices open on the menu's other side, inside
/// the window and not over the item; hovering another submenu's item switches to its
/// choices, a plain item's closes them; Escape closes the menu and its choices.
#[test]
fn submenus_stay_in_the_window_switch_on_hover_and_close_with_escape() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let items = [
        "Paste",
        "Select all",
        "Quick mask",
        "-",
        "Guides",
        "Artboards…",
        "3D model…",
        "Symmetry",
        "Snap to guides",
        "Wrap around (seamless tile)",
        "-",
        "Rotate view",
        "Flip view",
        "Reset view",
        "-",
        "Grayscale view",
        "Notan view",
        "Squint view",
        "Colour-blind view",
    ];
    let c = sh.canvas;
    for at in [
        (c.right() - 4.0, c.y + 40.0),
        (c.x + 60.0, c.y + 40.0),
        (c.right() - 4.0, c.bottom() - 4.0),
    ] {
        sh.canvas_menu(at);
        // (the menu may have moved to stay inside: find Symmetry's row by hovering down
        // its right part, where the menu is wherever it went)
        let sym = Shell::menu_item(at, &items, "Symmetry");
        let mx = (W - 40.0).min(at.0 + 40.0);
        let mut found = None;
        for dy in (-600..600).step_by(8) {
            let p = (mx, sym.1 + dy as f32);
            if p.1 < 0.0 || p.1 > H {
                continue;
            }
            sh.ui.pointer_moved(p.0, p.1);
            sh.pass();
            if let Some(sr) = sh.ui.submenu_shown()
                && sr.h > 12.0 * 32.0
            {
                found = Some((p, sr));
                break;
            }
        }
        let (p, sr) = found.expect("Symmetry's twelve choices open on hover");
        assert!(
            sr.x >= 0.0 && sr.right() <= W && sr.y >= 0.0 && sr.bottom() <= H,
            "inside the window: {sr:?} (menu at {at:?})"
        );
        assert!(
            !(sr.x <= p.0 && p.0 <= sr.right()),
            "not over the item: {sr:?}, item at {p:?}"
        );
        // down to Notan view: its three choices instead (via the plain items: none)
        let mut saw_none = false;
        let mut notan = None;
        for dy in (8..520).step_by(8) {
            let q = (p.0, p.1 + dy as f32);
            if q.1 > H {
                break;
            }
            sh.ui.pointer_moved(q.0, q.1);
            sh.pass();
            match sh.ui.submenu_shown() {
                None => saw_none = true,
                Some(r) if r.h < 4.0 * 32.0 + 12.0 => {
                    notan = Some(r);
                    break;
                }
                _ => {}
            }
        }
        assert!(saw_none, "a plain item hovered closes the choices");
        let nr = notan.expect("Notan view's choices on hover");
        assert!(nr.x >= 0.0 && nr.right() <= W && nr.bottom() <= H, "{nr:?}");
        sh.key("Escape", None, false, false);
        sh.pass();
        assert!(!sh.ui.overlay_open(), "Escape closes it");
        assert!(sh.ui.submenu_shown().is_none(), "and its choices");
    }
}

/// The guides' pop-up stays inside the window at any size (the user: "the guide is slipping
/// past the UI"): its card ends above the window's bottom and before its right edge.
#[test]
fn the_guides_pop_up_stays_inside_the_window() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    for (w, h) in [
        (1440.0, 900.0),
        (1280.0, 720.0),
        (1024.0, 640.0),
        (960.0, 560.0),
    ] {
        sh.size = (w, h);
        sh.pass();
        sh.s.view.reset(sh.canvas);
        if !sh.ui.overlay_open() {
            sh.s.actions.push(Action::Other("Guides settings".into()));
            sh.pass();
            sh.pass();
        }
        assert!(sh.ui.overlay_open(), "{w}×{h}: the guides' settings open");
        sh.save(&format!("guides-{w}x{h}"));
        // its card: where the overlay is, down a column through it
        let x = sh.canvas.x + 16.0 + 200.0;
        let ys: Vec<f32> = (0..(h as i32 + 200))
            .map(|y| y as f32)
            .filter(|&y| sh.ui.over_overlay(x, y))
            .collect();
        let (top, bottom) = (ys[0], *ys.last().unwrap());
        assert!(top >= 0.0 && bottom <= h, "{w}×{h}: from {top} to {bottom}");
        let xs: Vec<f32> = (0..(w as i32 + 200))
            .map(|x| x as f32)
            .filter(|&x| sh.ui.over_overlay(x, top + 20.0))
            .collect();
        assert!(
            *xs.last().unwrap() <= w,
            "{w}×{h}: its right {:?}",
            xs.last()
        );
    }
}

/// Texture & shape (920 × 860, the grids sharing the height): at smaller windows it stays
/// inside, with a grain and a dual brush picked (their sliders shown) too. Saved with
/// `PP_SAVE` to look at.
#[test]
fn texture_and_shape_fits_the_window() {
    use crate::shell::engine::brushes as br;
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let bid = sh.s.paint_brush().to_string();
    let tip = br::PICTURES
        .iter()
        .find(|p| p.kind == "tip")
        .map(|p| p.id.to_string());
    let grain = br::PICTURES
        .iter()
        .find(|p| p.kind == "grain")
        .map(|p| p.id.to_string());
    for (w, h) in [(1440.0, 900.0), (1280.0, 720.0), (1024.0, 640.0)] {
        for full in [false, true] {
            let mut t = br::texture(&bid);
            if full {
                t.grain = grain.clone();
                t.dual = tip.clone();
            } else {
                t.grain = None;
                t.dual = None;
            }
            br::mine::set_texture_of(&bid, Some(t));
            sh.size = (w, h);
            sh.s.panel.picker.texture.open = true;
            sh.pass();
            sh.pass();
            sh.save(&format!("texture-{w}x{h}-{full}"));
            // the dialog's card: inside the window
            let ys: Vec<f32> = (0..(h as i32 + 100))
                .map(|y| y as f32)
                .filter(|&y| sh.ui.over_overlay(w / 2.0, y))
                .collect();
            assert!(!ys.is_empty(), "{w}×{h}: open");
            assert!(
                ys[0] >= 0.0 && *ys.last().unwrap() <= h,
                "{w}×{h}: {} to {}",
                ys[0],
                ys.last().unwrap()
            );
        }
    }
    br::mine::set_texture_of(&bid, None);
    // the brush creator's own texture group (the same picker): inside too
    sh.s.panel.picker.texture.open = false;
    for (w, h) in [(1440.0, 900.0), (1024.0, 640.0)] {
        sh.size = (w, h);
        let mut c = crate::shell::creator::Creator::new(Some(&bid));
        c.group = crate::shell::creator::texture_group();
        c.tex.grain = grain.clone();
        c.tex.dual = tip.clone();
        sh.s.panel.picker.creator = Some(c);
        sh.pass();
        sh.pass();
        sh.save(&format!("creator-texture-{w}x{h}"));
    }
    sh.s.panel.picker.creator = None;
}

/// Everything's every tool at smaller windows: the column goes to two columns; each tool's
/// button inside the column, none on another (saved with `PP_SAVE` to look at).
#[test]
fn everythings_tools_fit_small_windows() {
    if std::env::var_os("PP_SAVE").is_some()
        && let Some(mut a) = Shell::new(Workspace::Animate)
    {
        a.size = (1024.0, 640.0);
        a.pass();
        a.save("animate-1024x640");
    }
    let Some(mut sh) = Shell::new(Workspace::Everything) else {
        return;
    };
    for (w, h) in [(1440.0, 900.0), (1280.0, 720.0), (1024.0, 640.0)] {
        sh.size = (w, h);
        sh.pass();
        sh.pass();
        sh.save(&format!("everything-{w}x{h}"));
        let r = crate::shell::layout::regions(w, h, Workspace::Everything);
        let tools = sh.s.tools.layout.tools.clone();
        let rt = r.tools.expect("the column");
        assert_eq!(
            tools.len(),
            crate::shell::tools::rail_tools(Workspace::Everything).len(),
            "{w}×{h}: every tool"
        );
        for (i, (t, b)) in tools.iter().enumerate() {
            assert!(
                b.x >= rt.x && b.right() <= rt.right() && b.bottom() <= rt.bottom(),
                "{w}×{h}: {t:?} at {b:?} outside {rt:?}"
            );
            for (u, c) in &tools[i + 1..] {
                let apart =
                    b.right() <= c.x || c.right() <= b.x || b.bottom() <= c.y || c.bottom() <= b.y;
                assert!(apart, "{w}×{h}: {t:?} on {u:?}");
            }
        }
    }
}

/// An eased value (the timeline's trays): at rest it asks for no passes (no power used
/// while idle); after a long idle it still slides (it jumped to its end at once, the time
/// since the last pass taken as its step), and gets there in about its time.
#[test]
fn an_eased_value_slides_after_an_idle_and_rests() {
    use std::time::{Duration, Instant};
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let ease = |sh: &mut Shell, to: f32| {
        let mut v = 0.0;
        sh.ui
            .pass(&mut sh.r, W, H, |f| v = f.eased("check/ease", to, 0.2));
        v
    };
    assert_eq!(ease(&mut sh, 0.0), 0.0);
    assert_eq!(ease(&mut sh, 0.0), 0.0);
    assert!(
        sh.ui
            .next_pass_at()
            .is_none_or(|t| t > Instant::now() + Duration::from_millis(100)),
        "at rest: no passes asked for"
    );
    std::thread::sleep(Duration::from_millis(400));
    let first = ease(&mut sh, 1.0);
    assert!(first < 0.5, "it slides after an idle: {first}");
    assert!(sh.ui.next_pass_at().is_some(), "passes while it moves");
    let start = Instant::now();
    let mut v = first;
    while v < 1.0 && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(12));
        v = ease(&mut sh, 1.0);
    }
    assert_eq!(v, 1.0);
    assert!(
        start.elapsed() < Duration::from_millis(400),
        "in about its time"
    );
    ease(&mut sh, 1.0);
    assert!(
        sh.ui
            .next_pass_at()
            .is_none_or(|t| t > Instant::now() + Duration::from_millis(100)),
        "there: no more passes"
    );
}

/// A stroke snapped to a shape: the Edit shape bar at the top of the canvas offers its other
/// forms; Square makes the snapped rectangle a square (one step).
#[test]
fn the_edit_shape_bar_makes_a_snapped_rectangle_a_square() {
    use crate::shell::engine::quickshape;
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.settings.quick_shape = true;
    // (strokes kept editable: a line layer, as the engine's own checks have it)
    sh.e.apply(&mut sh.s, &crate::state::Action::NewLayer);
    let line = sh.e.painter.active_layer();
    assert!(sh.e.painter.set_lines_silent(line, true));
    sh.pass();
    let corners = [
        (300.0, 200.0),
        (700.0, 200.0),
        (700.0, 420.0),
        (300.0, 420.0),
        (300.0, 204.0),
    ];
    let mut pts = vec![corners[0]];
    for w in corners.windows(2) {
        for k in 1..=20 {
            let t = k as f32 / 20.0;
            pts.push((
                w[0].0 + (w[1].0 - w[0].0) * t,
                w[0].1 + (w[1].1 - w[0].1) * t,
            ));
        }
    }
    // down and along, held still at the end, then lifted
    let n = pts.len();
    for (i, p) in pts.iter().enumerate() {
        let phase = if i == 0 { Phase::Down } else { Phase::Move };
        let smp = sh.sample(*p);
        sh.e.pointer(&mut sh.s, phase, smp);
    }
    sh.e.tick(
        &mut sh.s,
        std::time::Instant::now() + std::time::Duration::from_millis(700),
    );
    let smp = sh.sample(pts[n - 1]);
    sh.e.pointer(&mut sh.s, Phase::Up, smp);
    sh.pass();
    let now =
        sh.s.tooling
            .shape_now
            .clone()
            .expect("a snapped shape to edit");
    let choices = quickshape::bar_choices(&now, None);
    let names: Vec<&str> = choices.iter().map(|c| c.0).collect();
    assert_eq!(names, ["Straight", "Curved", "Rectangle", "Square"]);
    sh.save("tools-edit-shape-bar");
    // the bar is over the canvas, so a press there isn't a stroke
    let bar = *sh.s.canvas_ui.last().unwrap();
    // Square: the last pill; find it along the bar's right end
    let mut done = false;
    for dx in (8..140).step_by(6) {
        sh.click((bar.right() - dx as f32, bar.y + bar.h / 2.0));
        if let Some(q) = &sh.s.tooling.shape_now
            && quickshape::bar_choices(q, None)
                .iter()
                .any(|c| c.0 == "Square" && c.2)
        {
            done = true;
            break;
        }
    }
    assert!(done, "Square picked");
    let h = sh.s.tooling.shape_handles.clone();
    let side = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    assert!(
        (side(h[0], h[1]) - side(h[1], h[2])).abs() < 1.0,
        "a square"
    );
    sh.save("tools-edit-shape-bar-square");
}

/// The quick ring (design E): dragging round the hue halo sets the colour's hue, dragging
/// round the middle ring the brush's size, and a recent brush clicked is the brush.
#[test]
fn the_quick_rings_halo_size_ring_and_recent_brushes() {
    use crate::shell::ring;
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.colour = [0.9, 0.1, 0.1, 1.0];
    sh.s.settings.recent_brushes = vec!["deevad-liner".into(), "deevad-2b-pencil".into()];
    let at = sh.screen((300.0, 300.0));
    let n = ring::spots(&sh.s).len();
    let c = ring::middle(Rect::new(0.0, 0.0, W, H), at, n);
    sh.right_click(at);
    assert!(sh.ui.overlay_open());
    sh.save("tools-quick-ring-e");
    // the halo: from red round to green (120°)
    let drag = |sh: &mut Shell, pts: &[(f32, f32)]| {
        sh.ui.pointer_moved(pts[0].0, pts[0].1);
        sh.pass();
        sh.ui.pointer_button(true);
        sh.pass();
        for p in &pts[1..] {
            sh.ui.pointer_moved(p.0, p.1);
            sh.pass();
        }
        sh.ui.pointer_button(false);
        sh.pass();
    };
    let halo: Vec<(f32, f32)> = (0..=12)
        .map(|k| ring::halo_at(c, 10.0 * k as f32))
        .collect();
    drag(&mut sh, &halo);
    let [h, _, _] = crate::shell::tools::rgb_to_hsv(sh.s.colour);
    assert!((h - 120.0).abs() < 6.0, "green now: hue {h}");
    assert!(sh.ui.overlay_open(), "the ring stays");
    // the size ring: dragged round to near its end, the brush grows
    let before = sh.s.brush_scale;
    let size: Vec<(f32, f32)> = (0..=10)
        .map(|k| ring::size_at(c, 0.05 + 0.08 * k as f32))
        .collect();
    drag(&mut sh, &size);
    assert!(
        sh.s.brush_scale > before * 4.0,
        "{before} → {}",
        sh.s.brush_scale
    );
    // a recent brush: the liner (the second chip: the one in use is first)
    sh.click(ring::brush_at(c, 1));
    assert_eq!(sh.s.brush_id, "deevad-liner");
    assert!(!sh.ui.overlay_open(), "picked: the ring goes");
}

/// The pen's side button: held, the pen moved out to a button and the button let go
/// (the shell sets `ring_flick` there), that button is picked; let go near the middle,
/// nothing is and the ring stays.
#[test]
fn a_flick_with_the_pens_side_button_picks_from_the_quick_ring() {
    use crate::shell::ring::{self, Spot};
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    let at = sh.screen((300.0, 300.0));
    let spots = ring::spots(&sh.s);
    let n = spots.len();
    let c = ring::middle(Rect::new(0.0, 0.0, W, H), at, n);
    sh.right_click(at);
    // let go in the middle: nothing picked
    sh.s.ring_flick = Some(c);
    sh.pass();
    assert!(sh.ui.overlay_open(), "the ring stays");
    let i = spots
        .iter()
        .position(|s| *s == Spot::Tool(Tool::Eraser))
        .unwrap();
    sh.s.ring_flick = Some(ring::spot_at(c, i, n));
    sh.pass();
    sh.pass();
    assert_eq!(sh.s.tool, Tool::Eraser, "flicked to the Eraser");
    assert!(!sh.ui.overlay_open());
}

/// Every window, every tool's settings and the menus of the header and the canvas, at a
/// small and a common window size: nothing they hold is drawn outside their card (the
/// toolkit notes what is, with `spill_check`).
#[test]
fn nothing_shows_outside_its_pop_up_or_window() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.ui.tooltips = false;
    sh.ui.smooth_scroll = false;
    sh.ui.spill_check = true;
    fn fresh(sh: &mut Shell, ws: Workspace) {
        for _ in 0..3 {
            if sh.ui.overlay_open() {
                sh.key("Escape", None, false, false);
            }
        }
        let mut s = State::demo();
        s.workspace = ws;
        s.tool = crate::shell::tools::default_tool(ws);
        s.project.unsaved = true;
        sh.s = s;
        sh.pass();
        sh.s.view.reset(sh.canvas);
        sh.pass();
    }
    fn look(sh: &mut Shell, what: &str, out: &mut Vec<String>) {
        sh.pass();
        sh.pass();
        sh.ui.spills.clear();
        sh.pass();
        if let Some(x) = sh.ui.spills.first() {
            out.push(format!("{what}: {x}"));
        }
    }
    type Setup = fn(&mut State);
    let windows: Vec<(&str, Setup)> = vec![
        ("new", |s| {
            s.dialogs.new_project.show(&s.settings.clone());
            s.dialogs.new_project.custom = true;
        }),
        ("about", |s| s.dialogs.about.open = true),
        ("project", crate::shell::dialogs::open_project_settings),
        ("canvas", |s| {
            let (a, b) = (s.view.doc_w, s.view.doc_h);
            s.dialogs.canvas.show(a, b)
        }),
        ("workspaces", |s| s.dialogs.workspaces.open = true),
        ("style", |s| s.dialogs.style.show(1, "Layer 1")),
        ("cut", crate::shell::scenes_ui::open_cut_settings),
        ("composer", crate::shell::compose_ui::open),
        ("brush creator", |s| {
            s.panel.picker.creator = Some(crate::shell::creator::Creator::new(Some("deevad-liner")))
        }),
        ("texture", |s| s.panel.picker.texture.open = true),
        ("export", |s| s.export.open = true),
        ("adjust", |s| s.adjust = Some(Default::default())),
        ("frame delete", |s| s.strips.delete_ask = Some(1)),
        ("quit", |s| {
            s.project.name = "The fox and the lantern, scene 12, final".into();
            s.actions.push(Action::File("Quit".into()))
        }),
    ];
    let mut out = Vec::new();
    for (w, h) in [(1280.0, 800.0), (1440.0, 900.0)] {
        sh.size = (w, h);
        for (name, set) in &windows {
            fresh(&mut sh, Workspace::Draw);
            set(&mut sh.s);
            look(&mut sh, &format!("{w}×{h} {name}"), &mut out);
        }
        for i in 0..crate::shell::dialogs::SECTIONS.len() {
            fresh(&mut sh, Workspace::Draw);
            sh.s.dialogs.settings.open = true;
            sh.s.dialogs.settings.section = i;
            look(&mut sh, &format!("{w}×{h} settings {i}"), &mut out);
        }
        for ws in [Workspace::Draw, Workspace::Everything] {
            for t in crate::shell::tools::ALL_TOOLS {
                fresh(&mut sh, ws);
                sh.s.tool = t;
                sh.pass();
                let (_, _, button) = crate::shell::canvas::pill_of(&sh.s);
                sh.s.actions.push(Action::Other(button.into()));
                look(&mut sh, &format!("{w}×{h} {ws:?} {t:?} settings"), &mut out);
            }
        }
        // the header's menus, the quick ring and the canvas's menu
        fresh(&mut sh, Workspace::Draw);
        let lay = sh.s.header.layout;
        let mid = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        for (name, at) in [("File", lay.file), ("View", lay.view)] {
            sh.click(mid(at));
            look(&mut sh, &format!("{w}×{h} {name} menu"), &mut out);
            fresh(&mut sh, Workspace::Draw);
        }
        let c = mid(sh.canvas);
        sh.canvas_menu(c);
        look(&mut sh, &format!("{w}×{h} canvas menu"), &mut out);
    }
    assert!(out.is_empty(), "drawn outside:\n{}", out.join("\n"));
}

#[test]
fn review_comment_mode_leaves_a_note_where_you_click() {
    let Some(mut sh) = Shell::new(Workspace::Review) else {
        return;
    };
    let before = sh.s.notes.len();
    // C turns comment mode on; a click on the drawing picks the place
    sh.key("c", Some("c"), false, false);
    assert!(sh.s.panel.commenting, "comment mode on");
    let at = sh.screen((300.0, 200.0));
    sh.click(at);
    let (dx, dy) = sh.s.panel.comment_at.expect("a place picked");
    assert!(
        (dx - 300.0).abs() < 2.0 && (dy - 200.0).abs() < 2.0,
        "{dx},{dy}"
    );
    // typed and posted with Enter: a note on this frame, at that place
    sh.typed("Fix the hand");
    sh.key("Return", None, false, false);
    assert_eq!(sh.s.notes.len(), before + 1);
    let n = sh.s.notes.last().unwrap();
    assert_eq!(n.text, "Fix the hand");
    assert_eq!(n.frame, sh.s.frame);
    let (nx, ny) = n.at.expect("its place kept");
    assert!((nx - 300.0).abs() < 2.0 && (ny - 200.0).abs() < 2.0);
    assert!(sh.s.panel.comment_at.is_none(), "the card closes");
    assert!(sh.s.panel.commenting, "still commenting");
    // Escape on a new place: nothing posted; C again: off
    sh.click(sh.screen((100.0, 100.0)));
    let picked = sh.s.panel.comment_at;
    assert!(picked.is_some());
    // a click on the open card's edge (not its field or buttons) keeps the place
    let (sx, sy) = sh.screen((100.0, 100.0));
    let card_x = (sx + 14.0)
        .min(sh.canvas.right() - 300.0 - 8.0)
        .max(sh.canvas.x + 8.0);
    let card_y = (sy - 10.0)
        .min(sh.canvas.bottom() - 92.0 - 8.0)
        .max(sh.canvas.y + 8.0);
    sh.click((card_x + 4.0, card_y + 88.0));
    assert_eq!(
        sh.s.panel.comment_at, picked,
        "the card's edge isn't a new place"
    );
    sh.key("Escape", None, false, false);
    assert!(sh.s.panel.comment_at.is_none());
    assert_eq!(sh.s.notes.len(), before + 1);
    sh.key("c", Some("c"), false, false);
    assert!(!sh.s.panel.commenting);
    // the button: on, then off again (the comment area under it doesn't take its click)
    let mid = sh.canvas.x + sh.canvas.w / 2.0;
    let button = |sh: &Shell| {
        *sh.s
            .canvas_ui
            .iter()
            .find(|r| r.y < sh.canvas.y + 20.0 && r.x > mid && r.w > 60.0)
            .unwrap_or_else(|| panic!("the Comment button: {:?} {:?}", sh.canvas, sh.s.canvas_ui))
    };
    let b = button(&sh);
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert!(sh.s.panel.commenting, "the button turns it on");
    let b = button(&sh);
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert!(!sh.s.panel.commenting, "and off");
}

/// Help's Show me: the File menu opens and its Export… item is lit; the canvas menu opens
/// for Artboards…; a tool on the rail is lit in place; pressing the control puts it out.
#[test]
fn show_me_opens_the_way_and_lights_the_control() {
    use crate::shell::help::catalogue;
    use crate::shell::spotlight::{plan, start};
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    // from the Help window's button
    crate::shell::help_ui::open_here(&mut sh.s);
    sh.s.help.entry = Some("file.export".into());
    sh.pass();
    sh.pass();
    let b = sh.ui.rect_of("help/show-me").expect("Show me on the card");
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert!(!sh.s.help.open, "Help steps aside");
    for _ in 0..3 {
        sh.pass();
    }
    let item = sh
        .ui
        .rect_of("header/file/text/Export…")
        .expect("the File menu opened, Export… in it");
    assert!(sh.s.spotlight.is_some());
    sh.save("show-me-export");
    // the canvas menu, for Artboards…
    sh.s.spotlight = None;
    sh.key("Escape", None, false, false);
    let spot = plan(catalogue().get("artboards").unwrap(), &sh.s).unwrap();
    start(&mut sh.s, spot);
    for _ in 0..3 {
        sh.pass();
    }
    assert!(sh.ui.rect_of("canvas/menu/text/Artboards…").is_some());
    sh.save("show-me-artboards");
    sh.s.spotlight = None;
    sh.key("Escape", None, false, false);
    // a tool: lit where it is; pressing it puts the light out (and picks it)
    let spot = plan(catalogue().get("tool.gradient").unwrap(), &sh.s).unwrap();
    start(&mut sh.s, spot);
    sh.pass();
    sh.pass();
    let t = sh.ui.rect_of("tools/Gradient").unwrap();
    sh.save("show-me-tool");
    sh.click((t.x + t.w / 2.0, t.y + t.h / 2.0));
    assert!(sh.s.spotlight.is_none(), "used: done");
    assert_eq!(sh.s.tool, crate::state::Tool::Gradient);
    let _ = item;
}

/// The Shape tool's chip: a click changes the kind; Shape layer and a
/// polygon's sides work from their pills (the engine leaves the Shape tool's actions to it).
#[test]
fn the_shape_chip_and_its_pills_work() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.tool = crate::state::Tool::Shape;
    sh.pass();
    sh.pass();
    let c = sh.ui.rect_of("canvas/shape-kind").expect("the kind's chip");
    sh.click((c.x + 10.0, c.y + c.h / 2.0));
    assert_eq!(sh.s.tooling.shape_kind, ShapeKind::Rectangle);
    sh.click((c.x + 10.0, c.y + c.h / 2.0));
    assert_eq!(sh.s.tooling.shape_kind, ShapeKind::Ellipse);
    let p = sh.ui.rect_of("canvas/shape-layer").unwrap();
    sh.click((p.x + p.w / 2.0, p.y + p.h / 2.0));
    assert!(sh.s.tooling.shape_layer, "Shape layer: on");
    sh.pass();
    let c = sh.ui.rect_of("canvas/shape-kind").unwrap();
    sh.click((c.x + 10.0, c.y + c.h / 2.0));
    assert_eq!(sh.s.tooling.shape_kind, ShapeKind::Polygon);
    sh.pass();
    let m = sh.ui.rect_of("canvas/shape-more").unwrap();
    sh.click((m.x + m.w / 2.0, m.y + m.h / 2.0));
    assert_eq!(sh.s.tooling.shape_sides, 7);
}

/// Quick mask in the window (each pass ticking the engine): Q, a stroke, Q: the stroke is
/// the selection, the layer unpainted.
#[test]
fn quick_mask_paints_the_selection_in_the_window() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    // (a project of one's own, not the sample)
    sh.s.sheet.demo = false;
    sh.pass();
    sh.pass();
    let layer = sh.e.painter.active_layer();
    let before = sh.e.painter.layer_rgba(layer);
    let tick = |sh: &mut Shell| {
        sh.e.tick(&mut sh.s, std::time::Instant::now());
        sh.pass();
    };
    sh.key("q", Some("q"), false, false);
    tick(&mut sh);
    tick(&mut sh);
    assert_ne!(sh.e.painter.quick_mask_layer(), 0, "quick mask on");
    sh.canvas_drag(&[(300.0, 300.0), (500.0, 320.0), (700.0, 300.0)]);
    sh.pass();
    sh.key("q", Some("q"), false, false);
    sh.pass();
    assert_eq!(sh.e.painter.quick_mask_layer(), 0);
    assert!(sh.s.tooling.selection.is_some(), "the stroke selected");
    assert_eq!(
        sh.e.painter.layer_rgba(layer),
        before,
        "the layer unpainted"
    );
}

/// Every named control drawn in each workspace (a writing aid for guide mode's map).
#[test]
#[ignore = "prints the controls' names"]
fn list_named_controls() {
    krayumi_ui::ui::keep_names(true);
    let mut all = std::collections::BTreeSet::new();
    for ws in Workspace::ALL {
        let Some(mut sh) = Shell::new(ws) else {
            return;
        };
        sh.pass();
        sh.pass();
        for (n, _) in sh.ui.named_rects() {
            let n: String = n
                .chars()
                .map(|c| if c.is_ascii_digit() { '#' } else { c })
                .collect();
            all.insert(n);
        }
    }
    for n in all {
        println!("{n}");
    }
}

/// Guide mode: every control in every workspace (and the header's and canvas's menus'
/// items) has a Help card to show.
#[test]
fn every_control_has_a_card_in_guide_mode() {
    use crate::shell::guide::entry_for;
    krayumi_ui::ui::keep_names(true);
    let mut missing = std::collections::BTreeSet::new();
    let mut seen = 0;
    for ws in Workspace::ALL {
        let Some(mut sh) = Shell::new(ws) else {
            return;
        };
        let mut look = |sh: &mut Shell| {
            sh.pass();
            sh.pass();
            for (n, _) in sh.ui.named_rects() {
                // (what isn't a control of its own: scroll areas, a menu's rows by number,
                // the regions)
                if n.ends_with("/scroll")
                    || n.contains("/item/")
                    || n.ends_with("/menu")
                    || n.ends_with("/button")
                    || n.starts_with("region/")
                    || n.starts_with("guide/")
                {
                    continue;
                }
                seen += 1;
                if entry_for(&n, &sh.s).is_none() {
                    missing.insert(n);
                }
            }
        };
        look(&mut sh);
        if ws == Workspace::Draw {
            for m in ["header/file", "header/view", "header/help"] {
                let b = sh.ui.rect_of(&format!("{m}/button")).unwrap();
                sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
                look(&mut sh);
                sh.key("Escape", None, false, false);
            }
            let c = sh.canvas;
            sh.canvas_menu((c.x + c.w / 2.0, c.y + c.h / 2.0));
            look(&mut sh);
            sh.key("Escape", None, false, false);
        }
    }
    krayumi_ui::ui::keep_names(false);
    assert!(seen > 100, "controls looked at: {seen}");
    assert!(missing.is_empty(), "no card for: {missing:?}");
}

/// Guide mode in use: a tool's press opens its card (the tool isn't picked); the canvas's
/// opens the tool in use's; Escape leaves.
#[test]
fn guide_mode_shows_what_a_control_is() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    // a click as the window routes it: guide mode takes it first
    let click = |sh: &mut Shell, p: (f32, f32)| {
        sh.ui.pointer_moved(p.0, p.1);
        sh.pass();
        if crate::shell::guide::catches(&mut sh.s, &sh.ui, p.0, p.1, true) {
            crate::shell::guide::catches(&mut sh.s, &sh.ui, p.0, p.1, false);
            sh.pass();
        } else {
            sh.click(p);
        }
    };
    crate::shell::guide::toggle(&mut sh.s);
    sh.pass();
    sh.pass();
    let g = sh.ui.rect_of("tools/Gradient").unwrap();
    let before = sh.s.tool;
    click(&mut sh, (g.x + g.w / 2.0, g.y + g.h / 2.0));
    sh.pass();
    assert!(sh.s.help.open, "its card");
    assert_eq!(sh.s.help.entry.as_deref(), Some("tool.gradient"));
    assert_eq!(sh.s.tool, before, "the tool not picked");
    sh.save("guide-mode-card");
    // the canvas: the tool in use's card, nothing painted
    sh.s.help.open = false;
    sh.pass();
    let changes = sh.e.painter.history_changes();
    let c = sh.canvas;
    click(&mut sh, (c.x + c.w / 2.0, c.y + c.h / 2.0));
    sh.pass();
    assert_eq!(sh.s.help.entry.as_deref(), Some("tool.brush"));
    assert_eq!(sh.e.painter.history_changes(), changes, "nothing painted");
    sh.s.help.open = false;
    sh.pass();
    sh.save("guide-mode");
    sh.key("Escape", None, false, false);
    assert!(!sh.s.guide.on, "Escape leaves");
}

/// The First steps tour, start to end: each step lit, moving on when it's done (a tool
/// picked, a stroke, another brush and colour, the Layer tab, a new layer, an undo) or on
/// Next; ticked as done at the end.
#[test]
fn the_first_steps_tour_runs_start_to_end() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.project.unsaved = false;
    crate::shell::tour::start(&mut sh.s, "first-steps");
    for _ in 0..4 {
        sh.pass();
    }
    let at = |sh: &Shell| sh.s.tour.as_ref().map_or(usize::MAX, |r| r.at);
    let press = |sh: &mut Shell, name: &str| {
        let r = sh
            .ui
            .rect_of(name)
            .unwrap_or_else(|| panic!("{name} shows"));
        sh.click((r.x + r.w / 2.0, r.y + r.h / 2.0));
        sh.pass();
        sh.pass();
    };
    assert_eq!(at(&sh), 0);
    sh.save("tour-welcome");
    press(&mut sh, "tour/next");
    assert_eq!(at(&sh), 1, "on to the tool rail");
    sh.s.tool = Tool::Eraser;
    sh.pass();
    sh.pass();
    sh.save("tour-tool-rail");
    press(&mut sh, "tools/Brush");
    assert_eq!(at(&sh), 2, "the Brush picked");
    let c = sh.canvas;
    let (a, b) = (
        sh.s.view.to_doc(c, c.x + 200.0, c.y + 200.0),
        sh.s.view.to_doc(c, c.x + 400.0, c.y + 260.0),
    );
    sh.canvas_drag(&[a, b]);
    sh.e.tick(&mut sh.s, std::time::Instant::now());
    sh.pass();
    sh.pass();
    assert_eq!(at(&sh), 3, "drawn");
    sh.s.brush_id = "deevad-liner".into();
    sh.pass();
    sh.pass();
    assert_eq!(at(&sh), 4, "another brush");
    sh.s.colour = [0.2, 0.4, 0.9, 1.0];
    sh.pass();
    sh.pass();
    assert_eq!(at(&sh), 5, "another colour");
    sh.save("tour-layer-tab");
    let i = crate::shell::panel::tabs_for(Workspace::Draw)
        .iter()
        .position(|t| t.0 == "Layer")
        .unwrap();
    press(&mut sh, &format!("panel/tab/{i}"));
    assert_eq!(at(&sh), 6, "the Layer tab");
    press(&mut sh, "panel/new-layer");
    sh.e.tick(&mut sh.s, std::time::Instant::now());
    sh.pass();
    sh.pass();
    assert_eq!(at(&sh), 7, "a layer added");
    // (the window says whether there's anything to undo)
    sh.s.can_undo = sh.e.painter.can_undo();
    press(&mut sh, "header/undo");
    sh.e.tick(&mut sh.s, std::time::Instant::now());
    sh.pass();
    sh.pass();
    assert_eq!(at(&sh), 8, "undone");
    press(&mut sh, "tour/next");
    sh.save("tour-help");
    press(&mut sh, "tour/next");
    assert!(sh.s.tour.is_none(), "finished");
    assert!(sh.s.settings.tours_done.iter().any(|t| t == "first-steps"));
}

/// Try it from a Help card: the control lit with "Your turn"; using it says so.
#[test]
fn try_it_waits_for_the_control_to_be_used() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.help.show(Some("tool.gradient"));
    sh.pass();
    sh.pass();
    let b = sh.ui.rect_of("help/try-it").expect("Try it on the card");
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    sh.pass();
    sh.pass();
    assert!(!sh.s.help.open);
    assert!(sh.s.spotlight.as_ref().is_some_and(|s| s.try_it));
    sh.save("try-it");
    let g = sh.ui.rect_of("tools/Gradient").unwrap();
    sh.click((g.x + g.w / 2.0, g.y + g.h / 2.0));
    sh.pass();
    assert_eq!(sh.s.tool, Tool::Gradient, "it worked as usual");
    assert!(sh.s.spotlight.is_some(), "That's it! shows");
    sh.save("try-it-done");
    let d = sh.ui.rect_of("spotlight/done").unwrap();
    sh.click((d.x + d.w / 2.0, d.y + d.h / 2.0));
    sh.pass();
    assert!(sh.s.spotlight.is_none());
}

/// Help › Take a tour… lists the tours; Start begins one.
#[test]
fn the_tours_list_starts_a_tour() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.project.unsaved = false;
    sh.s.tours_ui = true;
    sh.pass();
    sh.pass();
    sh.save("tours-list");
    let b = sh.ui.rect_of("tours/start/first-steps").unwrap();
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    sh.pass();
    assert!(!sh.s.tours_ui && sh.s.tour.is_some());
}

/// Every tour from start to end: each step's control shows where it says (none lights up
/// nothing), Next where it's Next, and each wait met as the person would meet it.
#[test]
fn every_tour_runs_and_lights_real_controls() {
    use crate::shell::tour::{TOURS, Target, Wait, start};
    let mut problems = Vec::new();
    for tour in TOURS {
        let Some(mut sh) = Shell::new(Workspace::Draw) else {
            return;
        };
        sh.s.project.unsaved = false;
        start(&mut sh.s, tour.id);
        for _ in 0..4 {
            sh.pass();
        }
        let n = (tour.steps)().len();
        let mut guard = 0;
        while let Some(run) = sh.s.tour.clone() {
            guard += 1;
            if guard > 40 {
                problems.push(format!("{}: stuck at step {}", tour.id, run.at));
                break;
            }
            let st = run.steps[run.at].clone();
            sh.pass();
            sh.pass();
            // its control is on the screen
            let rect = match &st.target {
                Target::Nothing => None,
                Target::Element(e) => Some(sh.ui.rect_of(e).ok_or(e.to_string())),
                Target::PanelTab(l) => Some(
                    crate::shell::panel::tabs_for(sh.s.workspace)
                        .iter()
                        .position(|t| t.0 == *l)
                        .and_then(|i| sh.ui.rect_of(&format!("panel/tab/{i}")))
                        .ok_or(format!("panel tab {l}")),
                ),
                Target::WorkspaceTab(w) => Some(
                    sh.s.settings
                        .workspaces
                        .iter()
                        .position(|d| d.name == *w)
                        .and_then(|i| sh.ui.rect_of(&format!("header/tab/{i}")))
                        .ok_or(format!("workspace tab {w}")),
                ),
            };
            if let Some(Err(what)) = &rect {
                problems.push(format!(
                    "{} step {} ({}): {what} not shown",
                    tour.id,
                    run.at + 1,
                    st.title
                ));
            }
            meet(&mut sh, &st.wait);
            sh.pass();
            sh.pass();
            // (what a step opened goes again, as the person would close it)
            if sh.s.help.open {
                sh.s.help.open = false;
            }
            if sh.s.guide.on {
                crate::shell::guide::toggle(&mut sh.s);
            }
            sh.s.adjust = None;
            sh.s.playing = false;
            if sh.s.tour.as_ref().is_some_and(|r| r.at == run.at) && st.wait != Wait::Menu("") {
                // (not moved on: say so once)
                if guard > 2 * n {
                    problems.push(format!("{} step {}: didn't move on", tour.id, run.at + 1));
                    break;
                }
            }
        }
        if !sh.s.settings.tours_done.iter().any(|t| t == tour.id)
            && !problems.iter().any(|p| p.starts_with(tour.id))
        {
            problems.push(format!("{}: not ticked as done", tour.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A tour's or practice task's wait met, as the person would meet it.
fn meet(sh: &mut Shell, wait: &crate::shell::tour::Wait) {
    use crate::shell::tour::Wait;
    let s = &mut sh.s;
    match *wait {
        Wait::Next => {
            let b = sh.ui.rect_of("tour/next").expect("Next");
            sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
        }
        Wait::Tool(t) => {
            // (the tool's own button, as the person would)
            let (name, _, _) = crate::shell::tools::tool_info(t);
            match sh.ui.rect_of(&format!("tools/{name}")) {
                Some(b) => sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0)),
                None => sh.s.tool = t,
            }
        }
        Wait::Drew => s.tooling.history_done += 1,
        Wait::Brush => s.brush_id = format!("{}-other", s.brush_id),
        Wait::Colour => s.colour = [0.31, 0.62, 0.21, 1.0],
        Wait::PanelTab(l) => {
            let i = crate::shell::panel::tabs_for(s.workspace)
                .iter()
                .position(|t| t.0 == l)
                .unwrap();
            s.panel_tab[s.workspace.index()] = i;
        }
        Wait::MoreLayers => s.actions.push(crate::state::Action::NewLayer),
        Wait::Undo => s.tooling.history_done = 0,
        Wait::Menu(_) => {}
        Wait::Workspace(w) => {
            let id = format!("{w:?}").to_lowercase();
            crate::shell::workspaces::switch(s, &id);
        }
        Wait::MoreCels(k) => {
            for _ in 0..k {
                s.sheet.tracks[0]
                    .cels
                    .push(crate::shell::engine::frames::sheet::Cel::new(
                        9,
                        1,
                        Default::default(),
                    ));
            }
        }
        Wait::Onion => s.onion = true,
        Wait::Playing => s.playing = true,
        Wait::Blend => s.layers[0].blend = brush::Blend::Multiply,
        Wait::Clipped => s.layers[0].clip = true,
        Wait::Masked => s.layers[0].mask = true,
        Wait::Selection => s.tooling.selection = Some([0.0, 0.0, 10.0, 10.0]),
        Wait::TextLayer => s.layers[0].text = true,
        Wait::ShapeLayer => s.layers[0].shape = true,
        Wait::FillLayer => s.layers[0].fill = true,
        Wait::LineLayer => s.layers[0].lines = true,
        Wait::Artboards(k) => {
            for _ in 0..k {
                s.artboards.push(crate::shell::engine::artboards::Artboard {
                    name: "A".into(),
                    x: 0,
                    y: 0,
                    w: 10,
                    h: 10,
                });
            }
        }
        Wait::Model(with) => {
            s.paint3d.open = true;
            if with {
                let m = crate::shell::engine::paint3d::mesh::parse_obj(
                    "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n",
                )
                .unwrap();
                s.paint3d.source = Some(crate::shell::engine::paint3d::Source::of_mesh("m", &m));
            }
        }
        Wait::Symmetry => s.tooling.guides.symmetry.mode = "vertical".into(),
        Wait::Note => s.notes.push(crate::state::Note {
            author: "A".into(),
            text: "t".into(),
            frame: 0,
            colour: [0.0; 4],
            resolved: false,
            at: None,
            ..Default::default()
        }),
        Wait::Guide => crate::shell::guide::toggle(s),
        Wait::HelpOpen => s.help.open = true,
        Wait::Adjust => s.adjust = Some(Default::default()),
        Wait::TwoViews => crate::shell::views_ui::toggle(s),
        Wait::Replied => {
            let n = crate::shell::notes_ui::new_note(s, "Hi", 0, None, false);
            crate::shell::notes_ui::add(s, n);
            let i = s.notes.len() - 1;
            crate::shell::notes_ui::reply(s, i, "Hello");
        }
        Wait::Moodboard => {
            s.board.open = true;
            crate::shell::moodboard_ui::add_picture(&mut s.board, "x.png", 10, 10);
            s.board.picks += 1;
        }
        Wait::Tabs => {
            s.tabs.names = vec![Default::default(), Default::default()];
        }
        Wait::Aligned => s.aligns += 1,
        Wait::SelStroked => s.sel_strokes += 1,
        Wait::ScreenPicked => s.screen_picks += 1,
        Wait::ColourBlind => {
            let card = krayumi_ui::ui::Rect::new(0.0, 0.0, 1200.0, 800.0);
            crate::shell::canvas::view_item(s, card, "Colour-blind view › Deuteranopia (no green)");
        }
        Wait::GamutPicked => {
            crate::shell::gamut_ui::picked(s, "Triad");
            s.gamut_picks += 1;
        }
        Wait::Navigator => {
            s.settings.navigator = true;
            let card = krayumi_ui::ui::Rect::new(0.0, 0.0, 1200.0, 800.0);
            let inner = card.inset(12.0);
            s.view.set_zoom(inner, 4.0);
            let (_, pic) = crate::shell::navigator_ui::place(card, s);
            crate::shell::navigator_ui::drag_to(s, inner, pic, (pic.x + 4.0, pic.y + 4.0), true);
        }
    }
}

/// Every practice set from start to end: each task checked from the project as it's done,
/// kept as done in Settings; the card's Show me opens the task's Help card, Hint says more.
#[test]
fn every_practice_set_is_checked_task_by_task() {
    use crate::shell::tour::{SETS, practise, task_id};
    let mut problems = Vec::new();
    for set in SETS {
        let Some(mut sh) = Shell::new(Workspace::Draw) else {
            return;
        };
        sh.s.project.unsaved = false;
        practise(&mut sh.s, set.id, 0);
        for _ in 0..4 {
            sh.pass();
        }
        let tasks = (set.tasks)();
        let mut first = true;
        let mut guard = 0;
        while let Some(i) = sh.s.tour.as_ref().map(|r| r.at) {
            guard += 1;
            if guard > 3 * tasks.len() {
                problems.push(format!("{} task {}: stuck", set.id, i + 1));
                break;
            }
            let task = tasks[i].clone();
            sh.pass();
            if first {
                first = false;
                // the card: Hint, then Show me (the task's Help card)
                if let Some(h) = sh.ui.rect_of("practice/hint") {
                    sh.click((h.x + h.w / 2.0, h.y + h.h / 2.0));
                    sh.pass();
                    sh.save(&format!("practice-{}", set.id));
                }
                let b = sh.ui.rect_of("practice/show").expect("Show me on the card");
                sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
                sh.pass();
                if sh.s.help.entry.as_deref() != task.feature {
                    problems.push(format!("{}: Show me opened {:?}", set.id, sh.s.help.entry));
                }
                sh.s.help.open = false;
                sh.pass();
            }
            meet(&mut sh, &task.wait);
            sh.pass();
            sh.pass();
            sh.s.playing = false;
            sh.s.adjust = None;
        }
        for (i, t) in tasks.iter().enumerate() {
            if !sh.s.settings.practice_done.contains(&task_id(set.id, i)) {
                problems.push(format!(
                    "{} task {} ({}): not checked",
                    set.id,
                    i + 1,
                    t.title
                ));
            }
        }
        sh.pass();
        if sh.s.tour.is_some() {
            problems.push(format!("{}: didn't end", set.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Help › Practice… lists the sets with their progress; a Help card's Practice starts its
/// set at its task.
#[test]
fn practice_starts_from_its_list_and_from_a_card() {
    let Some(mut sh) = Shell::new(Workspace::Draw) else {
        return;
    };
    sh.s.project.unsaved = false;
    sh.s.settings.practice_done = vec!["layers/0".into()];
    sh.s.practice_ui = true;
    sh.pass();
    sh.pass();
    sh.save("practice-list");
    let b = sh.ui.rect_of("practice/start/layers").unwrap();
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    sh.pass();
    let r = sh.s.tour.as_ref().expect("practising");
    assert!(
        r.practice && r.id == "layers" && r.at == 1,
        "Continue: the first not done"
    );
    sh.s.tour = None;
    sh.s.help.show(Some("layers.blend"));
    sh.pass();
    sh.pass();
    let p = sh
        .ui
        .rect_of("help/practice")
        .expect("Practice on the card");
    sh.click((p.x + p.w / 2.0, p.y + p.h / 2.0));
    sh.pass();
    let r = sh.s.tour.as_ref().expect("practising");
    assert_eq!((r.id, r.at), ("layers", 1));
}

/// Review's Comment button takes a click (as C does): comment mode on, then off.
#[test]
fn the_comment_button_takes_a_click() {
    let Some(mut sh) = Shell::new(Workspace::Review) else {
        return;
    };
    let b = sh.ui.rect_of("canvas/comment").expect("the Comment button");
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert!(sh.s.panel.commenting, "a click turns comment mode on");
    let b = sh.ui.rect_of("canvas/comment").expect("the Comment button");
    sh.click((b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert!(!sh.s.panel.commenting, "and off");
}
