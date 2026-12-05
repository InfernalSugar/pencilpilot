//! The app's state as the interface sees it, and the actions the interface asks for.
//!
//! The shell's pieces (header, tools, panel, strips) read and change this, and push
//! [`Action`]s for what the engine must do (undo, play, a new drawing…). The interface never
//! touches the engine directly.

// (some of it is for the pieces still being built)
#![allow(dead_code)]

/// The four workspaces: tool and panel layouts over the same canvas and drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Workspace {
    Animate,
    Draw,
    Colour,
    /// the whole suite at once: the timeline, every drawing tool, the colour, the sheet
    Everything,
    Review,
}

impl Workspace {
    pub const ALL: [Workspace; 5] = [
        Workspace::Draw,
        Workspace::Animate,
        Workspace::Colour,
        Workspace::Everything,
        Workspace::Review,
    ];

    /// Whether it shows the timeline (Animate's, and Everything's).
    pub fn has_timeline(self) -> bool {
        matches!(self, Workspace::Animate | Workspace::Everything)
    }

    pub fn name(self) -> &'static str {
        match self {
            Workspace::Animate => "Animate",
            Workspace::Draw => "Draw",
            Workspace::Colour => "Colour",
            Workspace::Everything => "Everything",
            Workspace::Review => "Review",
        }
    }

    pub fn index(self) -> usize {
        Workspace::ALL.iter().position(|w| *w == self).unwrap_or(0)
    }

    /// From a name, as `--render` takes it ("animate", "Draw"…).
    pub fn parse(s: &str) -> Option<Workspace> {
        Workspace::ALL
            .into_iter()
            .find(|w| w.name().eq_ignore_ascii_case(s))
    }
}

/// A tool in the tool column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Brush,
    Eraser,
    Fill,
    Lasso,
    Select,
    /// the magic wand (W): a click selects the area of a similar colour
    Wand,
    Transform,
    /// liquify (K): drags push the pixels around
    Liquify,
    /// smudge (S): the brush pushes the paint on the layer instead of laying colour
    Smudge,
    /// clone / heal (J): the brush copies the picture from a source (Alt+click sets it)
    Clone,
    /// gradient (Shift+G): a drag lays a linear or radial gradient
    Gradient,
    /// pen path (P): corners and smooth handles, then stroked with the brush or filled
    Pen,
    /// measure: a drag shows its length and angle
    Measure,
    /// select line (Shift+V): a line layer's strokes picked, moved, scaled, turned
    Lines,
    Eyedropper,
    Text,
    Shape,
    Hand,
}

/// A layer as the panels and the timeline show it. The interface may change the name,
/// eye, lock, blend mode, clipping and alpha lock (they go to the painter, one undo step
/// each); the rest only says what the layer is.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    /// 'C': a drawing per exposure (cels); 'S': one drawing all cut long (static)
    pub kind: char,
    pub blend: brush::Blend,
    /// clipped to the layer below
    pub clip: bool,
    /// paint only where the layer has paint
    pub alpha_lock: bool,
    /// it has a mask, and the brush paints on it now
    pub mask: bool,
    pub editing_mask: bool,
    /// its group (0: none; see [`State::groups`])
    pub group: u32,
    /// an adjustment layer (no drawings: it changes what's below it)
    pub adjust: bool,
    /// a layer style is on (stroke, shadow or glow)
    pub styled: bool,
    /// a text layer, a line layer (kept editable in the current app)
    pub text: bool,
    pub lines: bool,
    /// a fill layer (a colour, gradient or pattern, kept editable)
    pub fill: bool,
    /// a smart layer (keeps the pixels it was made from: transforms don't blur it)
    pub smart: bool,
    /// a live copy of another layer
    pub live_copy: bool,
    /// a picture linked to its file (read again when the file changes)
    pub linked: bool,
    /// a shape layer (a rectangle, ellipse or line kept editable)
    pub shape: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            name: String::new(),
            visible: true,
            locked: false,
            kind: 'C',
            blend: brush::Blend::Normal,
            clip: false,
            alpha_lock: false,
            mask: false,
            editing_mask: false,
            group: 0,
            adjust: false,
            styled: false,
            text: false,
            lines: false,
            fill: false,
            smart: false,
            live_copy: false,
            linked: false,
            shape: false,
        }
    }
}

/// A colorize mask (Krita's): flats for a line layer from rough colour hints painted on
/// a layer of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorizeMask {
    /// the line layer (painter id)
    pub lines: u32,
    /// the layer the flat colours go on (painter id)
    pub flats: u32,
    /// line gaps up to this wide (px) hold the colour back
    pub gap: f32,
}

/// A group of layers as the panel shows it (the painter's).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    /// 0–1
    pub opacity: f32,
}

/// A note pinned to a frame (or the whole project), with its replies (`notes_ui`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Note {
    pub author: String,
    pub text: String,
    pub frame: u32,
    /// the author's colour (straight RGBA)
    pub colour: [f32; 4],
    /// dealt with (it stays, greyed)
    pub resolved: bool,
    /// where on the drawing it was left (document pixels; None: just the frame)
    pub at: Option<(f32, f32)>,
    /// for the whole project: it shows on every frame
    pub whole: bool,
    /// the same note in every app drawing together (made when it's left)
    pub id: u64,
    /// when it was left and last changed (ms since 1970; 0: not known)
    pub time: u64,
    pub edited: u64,
    pub replies: Vec<Reply>,
}

/// A reply to a note.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    pub author: String,
    pub text: String,
    /// ms since 1970
    pub time: u64,
}

/// A drawing's state in the Colour workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourStatus {
    ToDo,
    Flatted,
    Done,
}

/// What the interface asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Undo,
    Redo,
    /// a File menu item, by its text ("New…", "Open…", "Save"…)
    File(String),
    NewDrawing,
    Play,
    Stop,
    PreviousFrame,
    NextFrame,
    GoToFrame(u32),
    PreviousDrawing,
    NextDrawing,
    NewLayer,
    /// anything else, by name (for menu items not wired yet)
    Other(String),
}

/// Everything the shell shows and changes.
#[derive(Debug, Clone)]
pub struct State {
    pub workspace: Workspace,
    /// what the interface shows over the drawing this pass (the pill, …): a press there is
    /// the interface's, not the tool's
    pub canvas_ui: Vec<krayumi_ui::ui::Rect>,
    /// the pen's side button let go over the quick ring (where): it picks what's there
    pub ring_flick: Option<(f32, f32)>,
    pub tool: Tool,
    /// the current colour (straight RGBA) and its name
    pub colour: [f32; 4],
    pub colour_name: String,
    /// the palette: its name, and each colour's name and colour
    pub palette_name: String,
    pub palette: Vec<(String, [f32; 4])>,
    /// every palette of the project (the one shown is `palette_at`'s, mirrored above)
    pub palettes: Vec<crate::shell::palettes::NamedPalette>,
    pub palette_at: usize,
    /// the cut being worked on
    pub cut_name: String,
    /// the Brush's brush and the Eraser's (ids in the brush library: `shell/engine/brushes`)
    pub brush_id: String,
    pub eraser_id: String,
    /// the size, as a multiple of the brush's own (the current app's size: 1 = as the brush
    /// is made, ¼ to 64)
    pub brush_scale: f32,

    /// the side panel's tab, per workspace
    pub panel_tab: [usize; Workspace::ALL.len()],
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    /// the layers' groups (a layer names its own): changes go to the painter
    pub groups: Vec<Group>,
    /// the masks' small pictures, by the painter's layer id (the engine makes them)
    pub mask_thumbs: std::collections::BTreeMap<u32, crate::shell::engine::frames::Thumb>,
    /// the current frame (0-based), the cut's length, its frame rate
    pub frame: u32,
    pub frames: u32,
    pub fps: u32,
    pub playing: bool,
    pub onion: bool,
    /// shift & trace: the onion skin's drawings moved to line them up (only how they show)
    pub shift: crate::shell::engine::frames::onion::Shift,
    /// frames pinned to the light table, and the scene and cut they're in (a view's, as the
    /// current app keeps them: another cut lets them go)
    pub pins: Vec<u32>,
    pub pins_in: (usize, usize),
    /// each layer's production stage (the painter's layer id → one of
    /// `ppstudio::STAGES`); a layer with none belongs to every stage
    pub stages: std::collections::BTreeMap<u32, String>,
    /// colorize masks: the hints layer (painter id) → the mask (see
    /// `engine::colorize`)
    pub colorize: std::collections::BTreeMap<u32, ColorizeMask>,
    /// keyframed properties: layer (painter id) → its keys, by frame (`engine::motion`)
    pub motion: std::collections::BTreeMap<u32, Vec<ppstudio::MotionKey>>,
    /// actions: the steps being recorded (None: not recording), and the card open
    pub actions_rec: Option<Vec<crate::shell::engine::actions::Step>>,
    pub actions_ui: bool,
    /// the motion keys card, open on this layer (painter id)
    pub motion_ui: Option<u32>,
    /// layer comps (`engine::comps`), the one last shown or kept, and their card open
    pub comps: Vec<crate::shell::engine::comps::Comp>,
    pub comp_on: Option<usize>,
    pub comps_ui: bool,
    /// the Help window (`shell::help_ui`)
    pub help: crate::shell::help_ui::HelpUi,
    /// a tour under way, and the tours' list open (`shell::tour`)
    pub tour: Option<crate::shell::tour::Run>,
    pub tours_ui: bool,
    pub tours_was: bool,
    /// the practice sets' list open
    pub practice_ui: bool,
    pub practice_was: bool,
    /// guide mode, "What's this?" (`shell::guide`)
    pub guide: crate::shell::guide::GuideUi,
    /// Help's Show me under way (`shell::spotlight`)
    pub spotlight: Option<crate::shell::spotlight::Spot>,
    /// the 3D view: its model, how it's seen, the view drawn (`engine::paint3d`)
    pub paint3d: crate::shell::engine::paint3d::Paint3d,
    /// artboards (`engine::artboards`), and their card open
    pub artboards: Vec<crate::shell::engine::artboards::Artboard>,
    pub artboards_ui: bool,
    /// the navigator's picture held: the grab's offset from the view's centre (document
    /// pixels; zero when it was pressed outside the view's box: the view jumps there)
    pub nav_grab: Option<(f32, f32)>,
    /// how many times the navigator moved the view (practice checks it)
    pub nav_moves: u32,
    /// how many times layers were aligned or spread out, a selection stroked, a colour
    /// picked from the screen (practice checks them)
    pub aligns: u32,
    pub sel_strokes: u32,
    pub screen_picks: u32,
    /// a colour being picked from the screen (the Colour tab's Pick from screen)
    pub screen_pick: Option<crate::screen_pick::Picking>,
    /// View › New view: the canvas split in two, the other side's view (`views_ui`)
    pub split: Option<crate::shell::views_ui::Split>,
    /// the projects open in tabs (`tabs_ui`; the window's loop keeps the others)
    pub tabs: crate::shell::tabs_ui::TabsUi,
    /// the moodboard (`moodboard_ui`; kept in the project)
    pub board: crate::shell::moodboard_ui::Board,
    /// the Notes window, a reply being written, deleted notes' ids (`notes_ui`)
    pub notes_ui: crate::shell::notes_ui::NotesUi,
    /// the colour mixer pad (`shell::mixer_ui`)
    pub mixer: crate::shell::mixer_ui::Mixer,
    /// guide sets kept with the project (`engine::guide_sets`)
    pub guide_sets: Vec<crate::shell::engine::guide_sets::GuideSet>,
    /// selections kept with the project (`engine::saved_sel`)
    pub selections: Vec<crate::shell::engine::saved_sel::SavedSel>,
    /// the ease new keys get
    pub motion_ease: String,
    /// what the canvas shows by stage (a view, never the document): "all", one of
    /// `frames::VIEW_PRESETS`' ids, or "custom" (`view_custom`'s stages)
    pub stage_view: String,
    pub view_custom: Vec<String>,
    /// the stage light table: a stage's drawings faintly under the view (None: off), at
    /// this opacity (0.05–1), in non-photo blue (a view: never exported)
    pub table_stage: Option<String>,
    pub table_opacity: f32,
    /// the colour the light table's lines show in (0xRRGGBB; None: their own colours)
    pub table_tint: Option<u32>,
    /// each layer's mouth chart (by the painter's layer id): shape → drawing
    pub mouths: std::collections::BTreeMap<u32, crate::shell::engine::lipsync::Chart>,
    /// frames coming in (an image sequence, a video's): how many so far
    pub frames_in: Option<usize>,
    /// the Film dialog, while it's open
    pub film: Option<crate::shell::engine::film::FilmUi>,
    /// the Lip-sync dialog, while it's open
    pub lipsync: Option<crate::shell::engine::lipsync::LipSyncUi>,
    /// Adjust the layer (Ctrl+U): the panel's settings while it's open
    pub adjust: Option<crate::shell::engine::adjust::AdjustUi>,
    /// the update offered, its download (the corner card)
    pub update: crate::shell::update_ui::UpdateUi,
    /// Report a bug: its window (the bug button in the top-right corner)
    pub bug: crate::shell::bug_ui::BugUi,
    /// the timeline's frame width (its zoom), logical pixels
    pub frame_width: f32,
    /// drawings in this cut on the active layer (for the Draw workspace's strip)
    pub drawings: u32,
    pub drawing: u32,
    /// the Colour workspace's drawings and their state
    pub to_colour: Vec<ColourStatus>,
    pub notes: Vec<Note>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// what the interface asked for this pass, for the app to carry out
    pub actions: Vec<Action>,
    /// how the document sits in the canvas card
    pub view: crate::shell::view::View,
    /// how the canvas looks for checking light and dark (only on screen)
    pub look: crate::shell::view::Look,
    /// text for the clipboard (the app puts it there after the pass)
    pub copy_text: Option<String>,
    /// the timelapse player, while it's up
    pub player: Option<crate::shell::player_ui::PlayerUi>,
    /// the Pen test, while it's up
    pub pen_test: Option<crate::shell::pentest_ui::PenTest>,
    /// the composition creator (while it's up), its file dialogs
    pub composer: crate::shell::compose_ui::Composer,
    /// the Film dialog's length, asked for by the timelapse player (its speed)
    pub film_seconds: Option<f32>,
    /// pixels being moved, shown over the document (from the engine)
    pub moving: Option<crate::shell::view::Moving>,
    /// the canvas tools' state the interface shows (`shell/engine/tools.rs`)
    pub tooling: crate::shell::engine::tools::ToolsUi,
    /// the open project on disk (`shell/engine/files.rs`)
    pub project: crate::shell::engine::files::ProjectUi,
    /// the export dialog and progress (`shell/engine/export.rs`)
    pub export: crate::shell::engine::export::ExportUi,
    /// time to close the app (a Quit asked and answered: set by the files part, or at once
    /// when nothing handles Quit)
    pub quit_now: bool,
    /// which document is open: goes up each time one replaces another (a project opened, a
    /// new one; set by the files part)
    pub doc_id: u32,
    /// an export running: frames done and how many in all (set by the export, for the
    /// window's `--stats` too)
    pub export_progress: Option<(u32, u32)>,
    /// the cut's exposure sheet (`shell/engine/frames.rs`)
    pub sheet: crate::shell::engine::frames::Sheet,
    /// every scene and cut; the open one's tracks are the sheet's
    /// (`shell/engine/frames/cuts.rs`)
    pub cuts: crate::shell::engine::frames::cuts::Cuts,
    /// the scene's sound: its clips on the timeline (`shell/engine/sound`)
    pub sound: crate::shell::engine::sound::SoundUi,
    /// drawing together: the session, its members, chat (`shell/engine/together`)
    pub together: crate::shell::engine::together::TogetherUi,
    /// the settings (`crate::settings`): the shell keeps them when they change
    pub settings: crate::settings::Settings,
    /// the start page (`shell/home.rs`): showing, its lists
    pub home: crate::shell::home::HomeUi,
    /// the app's own windows over the shell: New project, Settings, About, Project
    /// settings… (`shell/dialogs.rs`)
    pub dialogs: crate::shell::dialogs::DialogsUi,
    /// each shell piece's own state (each defined in its piece's file)
    pub header: crate::shell::header::HeaderState,
    pub tools: crate::shell::tools::ToolsState,
    pub panel: crate::shell::panel::PanelState,
    pub strips: crate::shell::strips::StripsState,
}

impl State {
    /// The brush the current tool paints with (the Eraser's own; the Brush's otherwise).
    pub fn paint_brush(&self) -> &str {
        if self.tool == Tool::Eraser {
            &self.eraser_id
        } else {
            &self.brush_id
        }
    }

    /// How wide the current brush paints at its size (document pixels).
    pub fn brush_px(&self) -> f32 {
        crate::shell::engine::brushes::diameter(self.paint_brush(), self.brush_scale)
    }

    /// Sets the size so the current brush paints `px` across (checks and tests).
    pub fn set_brush_px(&mut self, px: f32) {
        let natural = crate::shell::engine::brushes::parsed(self.paint_brush())
            .map_or(0.0, |b| b.get(hokusai::BrushSetting::Radius).base_value);
        self.brush_scale = 2f32.powf((px.max(0.5) / 2.0).ln() - natural);
    }

    /// What the app starts on: the start page, over an empty project (one layer, one empty
    /// drawing; Settings' new-project size), with `settings` applied.
    pub fn start(settings: crate::settings::Settings) -> State {
        let mut s = State::blank(settings);
        s.home.show();
        s
    }

    /// An empty project ("Untitled": one layer, one empty drawing, the default palette,
    /// Settings' frame rate), as File › New makes it.
    pub fn blank(settings: crate::settings::Settings) -> State {
        use crate::shell::engine::frames::{Cel, Mark, Sheet, Track};
        let mut s = State::demo();
        s.layers = vec![Layer {
            name: "Layer 1".into(),
            ..Default::default()
        }];
        let mut t = Track::new(0, 'C');
        t.cels.push(Cel::new(0, 1, Mark::None));
        s.sheet = Sheet {
            tracks: vec![t],
            ..Default::default()
        };
        s.sound = Default::default();
        s.frames = 1;
        s.frame = 0;
        s.fps = settings.new_fps;
        s.active_layer = 0;
        s.cut_name = "Cut 1".into();
        s.cuts = Default::default();
        (s.palette_name, s.palette) = crate::shell::engine::files::default_palette();
        s.notes.clear();
        s.to_colour.clear();
        (s.drawings, s.drawing) = (1, 0);
        s.project.name = "Untitled".into();
        s.view.doc_w = settings.new_width;
        s.view.doc_h = settings.new_height;
        s.together.name = settings.share_name.clone();
        s.onion = settings.onion.on;
        // a new project's brush: Settings' (one that's there)
        let b = settings.default_brush.trim();
        if !b.is_empty() && crate::shell::engine::brushes::parsed(b).is_some() {
            s.brush_id = b.to_string();
        }
        // a new canvas's grid: Settings' size (0: an eighth of the canvas)
        s.tooling.guides = crate::shell::engine::tools::guides::default_guides(
            s.view.doc_w as f32,
            s.view.doc_h as f32,
        );
        if settings.grid_size > 0 {
            s.tooling.guides.grid.size = settings.grid_size as f32;
        }
        s.settings = settings;
        s
    }

    /// The design's example project (the artboards' content), for the shell before a real
    /// project is open and for screenshots.
    pub fn demo() -> State {
        use krayumi_ui::theme::hex;
        State {
            workspace: Workspace::Animate,
            canvas_ui: Vec::new(),
            ring_flick: None,
            tool: Tool::Brush,
            colour: hex(0x16161A),
            colour_name: "Ink".into(),
            palettes: Vec::new(),
            palette_at: 0,
            palette_name: "Mina’s palette".into(),
            cut_name: "Cut 2".into(),
            palette: vec![
                ("Ink".into(), hex(0x16161A)),
                ("Coral".into(), hex(0xE8492F)),
                ("Sun".into(), hex(0xFFD84D)),
                ("Leaf".into(), hex(0x5FD08A)),
                ("Sky".into(), hex(0x3D6BFF)),
                ("Plum".into(), hex(0x7C6CF0)),
                ("Skin".into(), hex(0xF2C3A0)),
                ("Shadow".into(), hex(0x8C7B9E)),
                ("Paper".into(), hex(0xF6F4EF)),
                ("Grey".into(), hex(0xA9A8AE)),
                ("Brick".into(), hex(0xA8432C)),
                ("Night".into(), hex(0x2A2F4A)),
            ],
            brush_id: crate::shell::engine::brushes::DEFAULT_BRUSH.into(),
            eraser_id: crate::shell::engine::brushes::DEFAULT_ERASER.into(),
            brush_scale: 1.0,

            panel_tab: [0; Workspace::ALL.len()],
            layers: vec![
                Layer {
                    name: "Clean".into(),
                    visible: true,
                    locked: false,
                    kind: 'C',
                    ..Default::default()
                },
                Layer {
                    name: "Tie-down".into(),
                    visible: true,
                    locked: false,
                    kind: 'C',
                    ..Default::default()
                },
                Layer {
                    name: "Rough".into(),
                    visible: true,
                    locked: false,
                    kind: 'C',
                    ..Default::default()
                },
                Layer {
                    name: "Background".into(),
                    visible: true,
                    locked: true,
                    kind: 'S',
                    ..Default::default()
                },
            ],
            active_layer: 0,
            groups: Vec::new(),
            mask_thumbs: Default::default(),
            frame: 14,
            frames: 48,
            fps: 24,
            playing: false,
            onion: true,
            shift: Default::default(),
            pins: Vec::new(),
            pins_in: (0, 0),
            stages: Default::default(),
            colorize: Default::default(),
            motion: Default::default(),
            motion_ui: None,
            comps: Vec::new(),
            comp_on: None,
            comps_ui: false,
            selections: Vec::new(),
            mixer: Default::default(),
            guide_sets: Vec::new(),
            artboards: Vec::new(),
            paint3d: Default::default(),
            help: Default::default(),
            spotlight: None,
            guide: Default::default(),
            tour: None,
            tours_ui: false,
            tours_was: false,
            practice_ui: false,
            practice_was: false,
            artboards_ui: false,
            nav_grab: None,
            nav_moves: 0,
            aligns: 0,
            sel_strokes: 0,
            screen_picks: 0,
            screen_pick: None,
            split: None,
            tabs: Default::default(),
            board: Default::default(),
            notes_ui: Default::default(),
            actions_rec: None,
            actions_ui: false,
            motion_ease: "inout".into(),
            stage_view: "all".into(),
            view_custom: Vec::new(),
            table_stage: None,
            table_opacity: 0.5,
            table_tint: Some(crate::shell::engine::frames::NON_PHOTO_BLUE),
            update: Default::default(),
            bug: Default::default(),
            adjust: None,
            mouths: Default::default(),
            lipsync: None,
            frames_in: None,
            film: None,
            frame_width: 22.0,
            // (as the sheet has them: Clean's six drawings, frame 15 on drawing 3)
            drawings: 6,
            drawing: 2,
            to_colour: vec![
                ColourStatus::Done,
                ColourStatus::Done,
                ColourStatus::Done,
                ColourStatus::Flatted,
                ColourStatus::Flatted,
                ColourStatus::ToDo,
            ],
            notes: vec![
                Note {
                    author: "Sam".into(),
                    text: "Hold the anticipation two frames longer".into(),
                    frame: 14,
                    colour: hex(0xE8492F),
                    resolved: false,
                    at: None,
                    ..Default::default()
                },
                Note {
                    author: "Rin".into(),
                    text: "Arc on the hand: a touch higher".into(),
                    frame: 22,
                    colour: hex(0x7C6CF0),
                    resolved: false,
                    at: None,
                    ..Default::default()
                },
            ],
            can_undo: false,
            can_redo: false,
            actions: Vec::new(),
            view: Default::default(),
            look: Default::default(),
            copy_text: None,
            player: None,
            pen_test: None,
            composer: Default::default(),
            film_seconds: None,
            moving: None,
            tooling: Default::default(),
            project: Default::default(),
            export: Default::default(),
            export_progress: None,
            doc_id: 0,
            quit_now: false,
            sheet: crate::shell::engine::frames::Sheet::demo(),
            cuts: crate::shell::engine::frames::cuts::Cuts::demo(),
            sound: crate::shell::engine::sound::SoundUi::demo(),
            together: Default::default(),
            settings: Default::default(),
            home: Default::default(),
            dialogs: Default::default(),
            header: Default::default(),
            tools: Default::default(),
            panel: Default::default(),
            strips: Default::default(),
        }
    }
}
