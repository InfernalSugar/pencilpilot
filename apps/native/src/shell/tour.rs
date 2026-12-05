//! Tours (Help › Take a tour…) and practice (Help › Practice…), on one engine: steps
//! through the real interface, each lighting up a control (or the canvas, or a panel tab)
//! with a note and waiting for it to be done: a tool picked, something drawn, a tab opened,
//! a layer added, a blend mode set, frames drawn, onion skin on… or just Next.
//!
//! A tour dims everything but the control, with Back, Next and Skip tour. Practice gives
//! hands-on tasks instead, checked from the project, on a small card in a corner that leaves
//! the canvas free: Show me opens the task's Help card (its live preview), Hint says more,
//! Skip and Stop. Both start on a new project (the usual "Save first?" asked), so nothing of
//! yours changes; what you make stays open when they end.
//!
//! First steps is offered once, the first time the app opens. The tours done and the
//! practice tasks done are kept in Settings (`tours_done`, `practice_done`).

use krayumi_ui::ui::{Frame, Kind, Rect};

use crate::state::{Action, State, Tool, Workspace};

/// What a step waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wait {
    /// Next pressed
    Next,
    Tool(Tool),
    /// a stroke (any step of history) made
    Drew,
    /// another brush picked
    Brush,
    /// another colour
    Colour,
    /// the panel's tab with this label opened
    PanelTab(&'static str),
    /// a layer added
    MoreLayers,
    /// a step undone
    Undo,
    /// a menu (by name) open
    Menu(&'static str),
    Workspace(Workspace),
    /// this many more drawings (cels) on the timeline
    MoreCels(usize),
    Onion,
    Playing,
    /// a layer with a blend mode other than Normal
    Blend,
    Clipped,
    Masked,
    Selection,
    TextLayer,
    ShapeLayer,
    FillLayer,
    LineLayer,
    /// at least this many artboards
    Artboards(usize),
    /// the 3D view open (a model in it: `true`)
    Model(bool),
    Symmetry,
    /// a review note left
    Note,
    Guide,
    HelpOpen,
    /// the Adjust panel open
    Adjust,
    /// the navigator open and the view moved with it
    Navigator,
    /// the canvas split in two (View › New view)
    TwoViews,
    /// two or more projects open in tabs
    Tabs,
    /// a moodboard with a picture and a colour picked from it
    Moodboard,
    /// a note with a reply
    Replied,
    /// layers lined up or spread out (Align and distribute)
    Aligned,
    /// the selection stroked
    SelStroked,
    /// a colour picked from the screen
    ScreenPicked,
    /// a colour picked from the mixer pad
    Mixed,
    /// the canvas shown through a colour-blindness preview
    ColourBlind,
}

/// What a step lights up.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Nothing,
    /// a control by its name
    Element(&'static str),
    /// the panel's tab with this label (in the workspace in use)
    PanelTab(&'static str),
    /// the workspace tab with this name
    WorkspaceTab(&'static str),
}

/// A step: what it lights, its title and note, what it waits for, the workspace it needs,
/// a hint, and the Help entry it's about.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub target: Target,
    pub title: &'static str,
    pub note: &'static str,
    pub wait: Wait,
    pub workspace: Option<Workspace>,
    pub hint: Option<&'static str>,
    pub feature: Option<&'static str>,
}

const fn step(target: Target, title: &'static str, note: &'static str, wait: Wait) -> Step {
    Step {
        target,
        title,
        note,
        wait,
        workspace: None,
        hint: None,
        feature: None,
    }
}

impl Step {
    fn in_ws(mut self, w: Workspace) -> Step {
        self.workspace = Some(w);
        self
    }
    fn about(mut self, feature: &'static str) -> Step {
        self.feature = Some(feature);
        self
    }
    fn hint(mut self, h: &'static str) -> Step {
        self.hint = Some(h);
        self
    }
}

/// A tour: its id, title, one line, its steps.
pub struct Tour {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub steps: fn() -> Vec<Step>,
}

/// The tours, in the list's order.
pub const TOURS: &[Tour] = &[
    Tour {
        id: "first-steps",
        title: "First steps",
        about: "The basics in about three minutes: tools, brushes, colour, layers, undo, saving.",
        steps: first_steps,
    },
    Tour {
        id: "drawing",
        title: "Drawing",
        about: "Brushes and their size, the eraser, filling, selecting, moving what's selected, symmetry.",
        steps: drawing,
    },
    Tour {
        id: "colour",
        title: "Colour",
        about: "Palettes, blend modes, adjusting a layer's colours, colorizing line art, checking values.",
        steps: colour,
    },
    Tour {
        id: "animation",
        title: "Animation",
        about: "The timeline, keyframes, onion skin, playing, the exposure sheet and motion keys.",
        steps: animation,
    },
    Tour {
        id: "scenes",
        title: "Scenes & camera",
        about: "Scenes and cuts, each cut's camera and transition.",
        steps: scenes,
    },
    Tour {
        id: "review",
        title: "Review & Draw together",
        about: "Leaving notes on frames, and drawing with others live.",
        steps: review,
    },
    Tour {
        id: "paint3d",
        title: "3D painting",
        about: "Opening a model and painting its texture through the 3D view.",
        steps: paint3d,
    },
    Tour {
        id: "shapes-text",
        title: "Shapes, text & artboards",
        about: "Editable shapes and text, and several pictures in one project.",
        steps: shapes_text,
    },
    Tour {
        id: "whats-new",
        title: "What's new",
        about: "The latest additions: Help with live previews, guide mode, tours, practice, 3D painting, artboards.",
        steps: whats_new,
    },
];

fn first_steps() -> Vec<Step> {
    use Target::*;
    let mut v = vec![
        step(
            Nothing,
            "Welcome to Krayumi",
            "This tour shows you around in about three minutes, on a new project of its own. Do each step as it asks; Next moves on when there's nothing to do.",
            Wait::Next,
        ),
        step(
            Element("tools/Brush"),
            "The tool rail",
            "Your tools are down this side. Pick the Brush (or press B).",
            Wait::Tool(Tool::Brush),
        ),
        step(
            Element("region/canvas"),
            "The canvas",
            "Draw something here: a line, a squiggle, anything.",
            Wait::Drew,
        ),
        step(
            PanelTab("Brushes"),
            "Brushes",
            "Open the Brushes tab and pick another brush, then try it on the canvas.",
            Wait::Brush,
        ),
        step(
            Element("tools/swatch"),
            "Colour",
            "Pick another colour here (or in the Colour tab).",
            Wait::Colour,
        ),
        step(
            PanelTab("Layer"),
            "Layers",
            "Open the Layer tab: your drawing is on a layer.",
            Wait::PanelTab("Layer"),
        ),
        step(
            Element("panel/new-layer"),
            "A new layer",
            "Add a layer: paint on it without touching the one under it.",
            Wait::MoreLayers,
        ),
        step(
            Element("header/undo"),
            "Undo",
            "Made a mistake? Undo takes back the last step (Ctrl+Z). Try it.",
            Wait::Undo,
        ),
        step(
            Element("header/file/button"),
            "Saving",
            "The File menu saves your work (Ctrl+S), opens projects and exports pictures and films.",
            Wait::Next,
        ),
        step(
            Element("header/help/button"),
            "Help is here",
            "Help (F1) explains every feature with a live preview; Guide mode (Shift+F1) tells you what anything is. That's the tour: enjoy drawing!",
            Wait::Next,
        ),
    ];
    // (the tour's in the Draw workspace)
    v[0].workspace = Some(Workspace::Draw);
    v
}

fn drawing() -> Vec<Step> {
    use Target::*;
    vec![
        step(
            PanelTab("Brushes"),
            "Brushes",
            "Hundreds of brushes, in packs. Pick one you like.",
            Wait::Brush,
        )
        .in_ws(Workspace::Draw)
        .about("tool.brush"),
        step(
            Element("region/canvas"),
            "Size as you go",
            "Press ] and [ to make the brush bigger and smaller, then draw a line.",
            Wait::Drew,
        )
        .about("brush.size"),
        step(
            Element("tools/Eraser"),
            "The Eraser",
            "Pick the Eraser (E) and rub part of your line away.",
            Wait::Tool(Tool::Eraser),
        )
        .about("tool.eraser"),
        step(
            Element("tools/Fill"),
            "Fill",
            "Draw a closed shape, then pick Fill (G) and click inside it.",
            Wait::Tool(Tool::Fill),
        )
        .about("tool.fill"),
        step(
            Element("tools/Select"),
            "Select",
            "Pick Select (M) and drag a box round part of your drawing.",
            Wait::Selection,
        )
        .about("tool.select"),
        step(
            Element("tools/Transform"),
            "Move it",
            "Transform (V) moves, scales and turns what's selected. Enter keeps it.",
            Wait::Tool(Tool::Transform),
        )
        .about("tool.transform"),
        step(
            Element("region/canvas"),
            "Symmetry",
            "Right-click the canvas, pick More › Symmetry › Vertical, and draw: it's mirrored.",
            Wait::Symmetry,
        )
        .about("guides.symmetry"),
        step(
            Nothing,
            "More to draw with",
            "Smudge, Clone, Gradient, the Pen path, Liquify, Guides and reference pictures are all in Help (F1). Enjoy!",
            Wait::Next,
        ),
    ]
}

fn colour() -> Vec<Step> {
    use Target::*;
    vec![
        step(PanelTab("Colour"), "The Colour tab", "The colour field, your palette and its colours. Open it.", Wait::PanelTab("Colour"))
            .in_ws(Workspace::Draw)
            .about("colour.palettes"),
        step(Element("panel/palette-name"), "Palettes", "The palette's name opens its menu: add colours, make a palette from a picture, or add a pack's.", Wait::Next)
            .about("colour.palettes"),
        step(PanelTab("Layer"), "Blend modes", "Draw on two layers, then right-click the top one › Blend mode… › Multiply.", Wait::Blend)
            .about("layers.blend"),
        step(Element("region/canvas"), "Adjust", "Press Ctrl+U: turn the hue, brightness, curves, or a filter, watching the canvas.", Wait::Adjust)
            .about("colour.adjustments"),
        step(Element("tools/Fill"), "Colorize", "With line art, the Fill's settings have Colorize mask: scribble hints and the areas fill themselves.", Wait::Next)
            .about("colour.colorize"),
        step(Element("region/canvas"), "Check your values", "Right-click the canvas › More › Grayscale view shows the light and dark; Squint and Notan too.", Wait::Next)
            .about("colour.views"),
    ]
}

fn animation() -> Vec<Step> {
    use Target::*;
    vec![
        step(
            Element("region/strip"),
            "The timeline",
            "In Animate, the timeline runs along the bottom: layers down, frames across.",
            Wait::Next,
        )
        .in_ws(Workspace::Animate)
        .about("anim.timeline"),
        step(
            Element("region/canvas"),
            "A first drawing",
            "Draw a ball near the top.",
            Wait::Drew,
        )
        .about("anim.keys"),
        step(
            Element("region/strip"),
            "The next frame",
            "Press F7 for a blank keyframe, and draw the ball a little lower. Make two.",
            Wait::MoreCels(2),
        )
        .about("anim.keys")
        .hint("F7 makes the next frame an empty drawing; F6 copies this one to change."),
        step(
            Element("strips/onion"),
            "Onion skin",
            "Press O (or this button): the frames before and after show faintly.",
            Wait::Onion,
        )
        .about("anim.onion"),
        step(
            Element("strips/play"),
            "Play it",
            "Press Shift+Space (or Play).",
            Wait::Playing,
        )
        .about("anim.play"),
        step(
            PanelTab("Sheet"),
            "The exposure sheet",
            "The Sheet tab times drawings frame by frame, as studios do.",
            Wait::Next,
        )
        .about("anim.sheet"),
        step(
            PanelTab("Layer"),
            "Motion keys",
            "Right-click a layer › Motion keys… to move a whole layer between keys, eased.",
            Wait::Next,
        )
        .about("anim.motion"),
    ]
}

fn scenes() -> Vec<Step> {
    use Target::*;
    vec![
        step(
            Element("strips/tray/Scene"),
            "Scenes",
            "A film is scenes; each scene is cuts. The Scene tray lists them.",
            Wait::Next,
        )
        .in_ws(Workspace::Animate)
        .about("scenes.cuts"),
        step(
            Element("strips/tray/Cut"),
            "Cuts",
            "Right-click a cut › Cut settings… for its name, length, transition and camera.",
            Wait::Next,
        )
        .about("scenes.cuts"),
        step(
            Element("strips/camera"),
            "The camera",
            "Each cut's camera frames part of the canvas; safe areas show what TVs cut off.",
            Wait::Next,
        )
        .about("scenes.cuts"),
    ]
}

fn review() -> Vec<Step> {
    use Target::*;
    vec![
        step(
            WorkspaceTab("Review"),
            "Review",
            "The Review workspace is for feedback. Open it.",
            Wait::Workspace(Workspace::Review),
        )
        .about("review.workspace"),
        step(
            Element("canvas/comment"),
            "A note",
            "Press Comment (C), click on the drawing and write a note.",
            Wait::Note,
        )
        .about("review.workspace"),
        step(
            Element("header/together"),
            "Draw together",
            "Start a session and share its code: others draw with you, live.",
            Wait::Next,
        )
        .about("together"),
    ]
}

fn paint3d() -> Vec<Step> {
    use Target::*;
    vec![
        step(Element("region/canvas"), "The 3D view", "Right-click the canvas › More › 3D model… opens the 3D view.", Wait::Model(false))
            .in_ws(Workspace::Draw)
            .about("paint3d"),
        step(Element("paint3d/open"), "A model", "Open a model (OBJ, glTF, GLB or USDZ): its texture is this canvas.", Wait::Model(true))
            .about("paint3d"),
        step(Element("region/canvas"), "Paint on it", "Paint on the model in the 3D view: the canvas changes where the model shows it. Drag off the model to turn it.", Wait::Drew)
            .about("paint3d"),
    ]
}

fn shapes_text() -> Vec<Step> {
    use Target::*;
    vec![
        step(Element("tools/Shape"), "Shapes", "Pick Shape (U).", Wait::Tool(Tool::Shape))
            .in_ws(Workspace::Everything)
            .about("tool.shape"),
        step(Element("canvas/shape-layer"), "Keep it editable", "Turn Shape layer on, and drag out a shape: it stays editable on a layer of its own.", Wait::ShapeLayer)
            .about("tool.shape"),
        step(Element("tools/Text"), "Text", "Pick Text (T), click on the canvas and type. Enter keeps it.", Wait::TextLayer)
            .about("tool.text"),
        step(Element("region/canvas"), "Artboards", "Right-click the canvas › More › Artboards… › New artboard: several pictures in one project.", Wait::Artboards(1))
            .about("artboards"),
    ]
}

fn whats_new() -> Vec<Step> {
    use Target::*;
    vec![
        step(Element("header/help/button"), "Help, with live previews", "Help (F1) explains every feature: where it is, how to use it, and a preview playing it.", Wait::HelpOpen)
            .in_ws(Workspace::Draw)
            .about("start.help"),
        step(Element("header/help/button"), "Guide mode", "Shift+F1 (or ?): click any control to see what it is. Try it, then Escape.", Wait::Guide)
            .about("start.guide"),
        step(Element("header/help/button"), "Tours and practice", "Help › Take a tour… walks you through areas of the app; Help › Practice… gives hands-on tasks.", Wait::Next)
            .about("start.tours"),
        step(Element("region/canvas"), "3D painting and artboards", "The canvas menu (right-click › More) has 3D model… and Artboards….", Wait::Next)
            .about("paint3d"),
    ]
}

// ---- practice ----

/// A practice set: its id, title, and tasks (steps that check the project).
pub struct Set {
    pub id: &'static str,
    pub title: &'static str,
    pub tasks: fn() -> Vec<Step>,
}

/// The practice sets, in the list's order.
pub const SETS: &[Set] = &[
    Set {
        id: "drawing",
        title: "Drawing basics",
        tasks: practice_drawing,
    },
    Set {
        id: "layers",
        title: "Layers",
        tasks: practice_layers,
    },
    Set {
        id: "selections",
        title: "Selections",
        tasks: practice_selections,
    },
    Set {
        id: "bounce",
        title: "Animate a bounce",
        tasks: practice_bounce,
    },
    Set {
        id: "shapes-text",
        title: "Shapes and text",
        tasks: practice_shapes,
    },
    Set {
        id: "symmetry",
        title: "Symmetry and guides",
        tasks: practice_symmetry,
    },
    Set {
        id: "colour",
        title: "Colour",
        tasks: practice_colour,
    },
    Set {
        id: "review",
        title: "Review notes",
        tasks: practice_review,
    },
    Set {
        id: "artboards-3d",
        title: "Artboards and 3D",
        tasks: practice_boards,
    },
    Set {
        id: "getting-around",
        title: "Getting around",
        tasks: practice_around,
    },
];

fn task(
    title: &'static str,
    note: &'static str,
    wait: Wait,
    feature: &'static str,
    hint: &'static str,
) -> Step {
    step(Target::Nothing, title, note, wait)
        .about(feature)
        .hint(hint)
}

fn practice_drawing() -> Vec<Step> {
    vec![
        task(
            "A line",
            "Pick the Brush and draw a wavy line.",
            Wait::Drew,
            "tool.brush",
            "The Brush is the first tool on the rail (B).",
        )
        .in_ws(Workspace::Draw),
        task(
            "Rub it out",
            "Pick the Eraser and rub part of it away.",
            Wait::Tool(Tool::Eraser),
            "tool.eraser",
            "The Eraser is just under the Brush (E).",
        ),
        task(
            "Fill a shape",
            "Draw a closed shape and fill it with the Fill.",
            Wait::Tool(Tool::Fill),
            "tool.fill",
            "Pick Fill (G), then click inside your shape.",
        ),
        task(
            "A new colour",
            "Pick another colour and draw with it.",
            Wait::Colour,
            "colour.palettes",
            "Click the colour circle at the bottom of the tool rail, or a colour in the Colour tab.",
        ),
    ]
}

fn practice_layers() -> Vec<Step> {
    vec![
        task(
            "A new layer",
            "Add a layer and paint on it.",
            Wait::MoreLayers,
            "layers.basics",
            "Layer tab › New layer.",
        )
        .in_ws(Workspace::Draw),
        task(
            "Multiply",
            "Set the top layer's blend mode to Multiply.",
            Wait::Blend,
            "layers.blend",
            "Right-click the layer › Blend mode… › Multiply.",
        ),
        task(
            "Clip it",
            "Clip a layer to the one below and paint over its edge.",
            Wait::Clipped,
            "layers.clip",
            "Right-click the layer › Clip to below.",
        ),
        task(
            "Line them up",
            "Paint on three layers, Ctrl+click all three, then Align › Gaps across.",
            Wait::Aligned,
            "layers.align",
            "Ctrl+click layers in the Layer tab; the Align button is in the bar under the list.",
        ),
        task(
            "A mask",
            "Add a mask to a layer and hide part of it with black.",
            Wait::Masked,
            "layers.masks",
            "The mask button under the Layer tab's list.",
        ),
    ]
}

fn practice_selections() -> Vec<Step> {
    vec![
        task(
            "Select",
            "Select part of your drawing with Select (M).",
            Wait::Selection,
            "tool.select",
            "Drag a box with the Select tool.",
        )
        .in_ws(Workspace::Draw),
        task(
            "Move it",
            "Move what's selected with Transform (V), then press Enter.",
            Wait::Tool(Tool::Transform),
            "tool.transform",
            "Transform is the four-arrow tool on the rail.",
        ),
        task(
            "The wand",
            "Select an area of one colour with the Magic wand (W).",
            Wait::Tool(Tool::Wand),
            "tool.wand",
            "Click inside a filled area with the wand.",
        ),
        task(
            "Outline it",
            "Select a shape and give it a 6 px outside outline with Stroke….",
            Wait::SelStroked,
            "sel.stroke",
            "Right-click inside the selection › Stroke…, then Done.",
        ),
    ]
}

fn practice_bounce() -> Vec<Step> {
    vec![
        task(
            "The top",
            "Draw a ball near the top of the canvas.",
            Wait::Drew,
            "anim.keys",
            "Any brush will do.",
        )
        .in_ws(Workspace::Animate),
        task(
            "Falling",
            "Press F7 and draw the ball lower; do it twice, the last one squashed on the ground.",
            Wait::MoreCels(2),
            "anim.keys",
            "F7 makes a blank keyframe on the next frame.",
        ),
        task(
            "Onion skin",
            "Turn onion skin on (O) to see the frames around this one.",
            Wait::Onion,
            "anim.onion",
            "Press O, or the onion button on the timeline.",
        ),
        task(
            "Play it",
            "Play your bounce (Shift+Space).",
            Wait::Playing,
            "anim.play",
            "The Play button is in the timeline's bar.",
        ),
    ]
}

fn practice_shapes() -> Vec<Step> {
    vec![
        task(
            "A shape layer",
            "Draw a rectangle as a shape layer.",
            Wait::ShapeLayer,
            "tool.shape",
            "Shape tool (U), turn Shape layer on, drag.",
        )
        .in_ws(Workspace::Draw),
        task(
            "A word",
            "Write a word with the Text tool.",
            Wait::TextLayer,
            "tool.text",
            "Text tool (T), click, type, Enter.",
        ),
        task(
            "A fill layer",
            "Add a fill layer behind your drawing.",
            Wait::FillLayer,
            "layers.fill",
            "Right-click a layer › New fill layer….",
        ),
    ]
}

fn practice_symmetry() -> Vec<Step> {
    vec![
        task(
            "Mirror",
            "Turn on vertical symmetry and draw half a face.",
            Wait::Symmetry,
            "guides.symmetry",
            "Right-click the canvas › More › Symmetry › Vertical.",
        )
        .in_ws(Workspace::Draw),
        task(
            "Draw with it",
            "Draw with symmetry on: it's mirrored as you go.",
            Wait::Drew,
            "guides.symmetry",
            "Paint anywhere on the canvas.",
        ),
    ]
}

fn practice_colour() -> Vec<Step> {
    vec![
        task(
            "Your colour",
            "Pick a colour you like and paint with it.",
            Wait::Colour,
            "colour.palettes",
            "The colour circle at the foot of the tool rail opens the colour picker.",
        )
        .in_ws(Workspace::Draw),
        task(
            "A gradient",
            "Lay a gradient with the Gradient tool.",
            Wait::Tool(Tool::Gradient),
            "tool.gradient",
            "Shift+G picks it; drag across the canvas.",
        ),
        task(
            "From anywhere",
            "Pick a colour from another window on your screen (Shift+I) and paint with it.",
            Wait::ScreenPicked,
            "colour.pick-screen",
            "The eyedropper button beside the hex code in the Colour tab does it too.",
        ),
        task(
            "For every eye",
            "Paint a red shape on a green one, then look at them in Colour-blind view › Deuteranopia.",
            Wait::ColourBlind,
            "colour.colour-blind",
            "Right-click the canvas › More › Colour-blind view. Pick Off afterwards.",
        ),
        task(
            "Mix it",
            "Open the colour mixer, mix a blue and a yellow into a green, and pick it.",
            Wait::Mixed,
            "colour.mixer",
            "The palette button beside the hex code opens the mixer; Pick (or Alt) takes a colour.",
        ),
        task(
            "Adjust",
            "Open Adjust (Ctrl+U) and turn the hue of your layer.",
            Wait::Adjust,
            "colour.adjustments",
            "Ctrl+U opens it beside the canvas; Apply keeps the change.",
        ),
        task(
            "A colour behind",
            "Add a fill layer as a background colour.",
            Wait::FillLayer,
            "layers.fill",
            "Right-click a layer › New fill layer….",
        ),
    ]
}

fn practice_review() -> Vec<Step> {
    vec![
        task(
            "Review",
            "Switch to the Review workspace.",
            Wait::Workspace(Workspace::Review),
            "review.workspace",
            "Its tab is at the top, beside Everything.",
        ),
        task(
            "A note",
            "Leave a note on the drawing.",
            Wait::Note,
            "review.workspace",
            "Press Comment (C), click where it goes, write it and post it.",
        ),
        task(
            "A reply",
            "Reply to a note: in any workspace, View › Notes… lists them all.",
            Wait::Replied,
            "review.pins",
            "View › Notes…, Reply under the note, write it and Post.",
        ),
    ]
}

fn practice_boards() -> Vec<Step> {
    vec![
        task(
            "Two artboards",
            "Make two artboards: a character's front and side, say.",
            Wait::Artboards(2),
            "artboards",
            "Right-click the canvas › More › Artboards… › New artboard, twice.",
        )
        .in_ws(Workspace::Draw),
        task(
            "A model",
            "Open a 3D model in the 3D view.",
            Wait::Model(true),
            "paint3d",
            "Right-click the canvas › More › 3D model… › Open a model….",
        ),
    ]
}

fn practice_around() -> Vec<Step> {
    vec![
        task(
            "The navigator",
            "Open the Navigator and move the view by dragging its box (zoom in first).",
            Wait::Navigator,
            "view.navigator",
            "View › Navigator. Zoom in with +, then drag the orange box in the card.",
        )
        .in_ws(Workspace::Draw),
        task(
            "Two views",
            "Split the canvas into two views, and zoom in on one of them.",
            Wait::TwoViews,
            "view.two-views",
            "View › New view. Point at a side and press + to zoom just that one.",
        )
        .in_ws(Workspace::Draw),
        task(
            "A second project",
            "Open a second project in a new tab, then go back to the first.",
            Wait::Tabs,
            "view.tabs",
            "Press Ctrl+T, start a new project, then Ctrl+Tab (or click its tab over the canvas).",
        ),
        task(
            "A moodboard",
            "Put a picture on the moodboard and pick a colour from it.",
            Wait::Moodboard,
            "view.moodboard",
            "View › Moodboard. Drop a picture on it (or Add pictures…), press Pick colours, click the picture.",
        ),
    ]
}

/// The tasks' ids as Settings keeps them done.
pub fn task_id(set: &str, i: usize) -> String {
    format!("{set}/{i}")
}

/// The practice set covering Help entry `feature`, and the task's place in it.
pub fn practice_for(feature: &str) -> Option<(&'static str, usize)> {
    SETS.iter().find_map(|set| {
        (set.tasks)()
            .iter()
            .position(|t| t.feature == Some(feature))
            .map(|i| (set.id, i))
    })
}

/// What the run compares a step against: how things were as it started.
#[derive(Debug, Clone, PartialEq)]
struct Snap {
    tool: Tool,
    drawn: usize,
    brush: String,
    colour: [u32; 4],
    tab: usize,
    layers: usize,
    cels: usize,
    notes: usize,
    nav: u32,
    aligns: u32,
    sel_strokes: u32,
    screen_picks: u32,
    mixer_picks: u32,
}

fn cels(s: &State) -> usize {
    s.sheet.tracks.iter().map(|t| t.cels.len()).sum()
}

impl Snap {
    fn of(s: &State) -> Snap {
        Snap {
            tool: s.tool,
            drawn: s.tooling.history_done,
            brush: s.brush_id.clone(),
            colour: s.colour.map(f32::to_bits),
            tab: s.panel_tab[s.workspace.index()],
            layers: s.layers.len(),
            cels: cels(s),
            notes: s.notes.len(),
            nav: s.nav_moves,
            aligns: s.aligns,
            sel_strokes: s.sel_strokes,
            screen_picks: s.screen_picks,
            mixer_picks: s.mixer.picks,
        }
    }
}

/// A tour or practice set under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: &'static str,
    pub steps: Vec<Step>,
    pub at: usize,
    snap: Option<Snap>,
    /// the step's control pressed since it started
    touched: bool,
    /// practice (a set): the corner card, tasks checked from the project
    pub practice: bool,
    /// the hint shown
    hint: bool,
    /// a task just done: said for a moment
    nice: Option<std::time::Instant>,
}

/// Starts tour `id` (on a new project, the usual "Save first?" asked).
pub fn start(s: &mut State, id: &str) {
    let Some(t) = TOURS.iter().find(|t| t.id == id) else {
        return;
    };
    begin(s, t.id, (t.steps)(), false, 0);
}

/// Starts practice set `id` at task `at` (on a new project).
pub fn practise(s: &mut State, id: &str, at: usize) {
    let Some(set) = SETS.iter().find(|t| t.id == id) else {
        return;
    };
    begin(s, set.id, (set.tasks)(), true, at);
}

fn begin(s: &mut State, id: &'static str, steps: Vec<Step>, practice: bool, at: usize) {
    s.help.open = false;
    s.tours_ui = false;
    s.practice_ui = false;
    s.spotlight = None;
    s.actions
        .push(Action::File(crate::shell::engine::files::NEW.into()));
    s.tour = Some(Run {
        id,
        at: at.min(steps.len().saturating_sub(1)),
        steps,
        snap: None,
        touched: false,
        practice,
        hint: false,
        nice: None,
    });
}

/// Whether step `st` is done (against `was`, how things were as it started; `clicked`: its
/// control pressed since).
fn done(st: &Step, was: &Snap, s: &State, f: &Frame, clicked: bool) -> bool {
    let any = |p: fn(&crate::state::Layer) -> bool| s.layers.iter().any(p);
    match &st.wait {
        Wait::Next => false,
        // (picked now: changed to it, or pressed while it already was)
        Wait::Tool(t) => s.tool == *t && (was.tool != *t || clicked),
        Wait::Drew => s.tooling.history_done > was.drawn,
        Wait::Brush => s.brush_id != was.brush,
        Wait::Colour => s.colour.map(f32::to_bits) != was.colour,
        Wait::PanelTab(l) => crate::shell::panel::tabs_for(s.workspace)
            .get(s.panel_tab[s.workspace.index()])
            .is_some_and(|t| t.0 == *l),
        Wait::MoreLayers => s.layers.len() > was.layers,
        Wait::Undo => s.tooling.history_done < was.drawn,
        Wait::Menu(m) => f.is_open(m),
        Wait::Workspace(w) => s.workspace == *w,
        Wait::MoreCels(n) => cels(s) >= was.cels + n,
        Wait::Onion => s.onion,
        Wait::Playing => s.playing,
        Wait::Blend => any(|l| l.blend != brush::Blend::Normal),
        Wait::Clipped => any(|l| l.clip),
        Wait::Masked => any(|l| l.mask),
        Wait::Selection => s.tooling.selection.is_some(),
        Wait::TextLayer => any(|l| l.text),
        Wait::ShapeLayer => any(|l| l.shape),
        Wait::FillLayer => any(|l| l.fill),
        Wait::LineLayer => any(|l| l.lines),
        Wait::Artboards(n) => s.artboards.len() >= *n,
        Wait::Model(with) => s.paint3d.open && (!with || s.paint3d.source.is_some()),
        Wait::Symmetry => s.tooling.symmetry() != crate::shell::engine::tools::Sym::Off,
        Wait::Note => s.notes.len() > was.notes,
        Wait::Guide => s.guide.on,
        Wait::HelpOpen => s.help.open,
        Wait::Adjust => s.adjust.is_some(),
        Wait::Navigator => s.settings.navigator && s.nav_moves != was.nav,
        Wait::TwoViews => s.split.is_some(),
        Wait::Tabs => s.tabs.names.len() >= 2,
        Wait::Replied => s.notes.iter().any(|n| !n.replies.is_empty()),
        Wait::Moodboard => s.board.items.iter().any(|i| i.kind == "picture") && s.board.picks > 0,
        Wait::Aligned => s.aligns > was.aligns,
        Wait::SelStroked => s.sel_strokes > was.sel_strokes,
        Wait::ScreenPicked => s.screen_picks > was.screen_picks,
        Wait::Mixed => s.mixer.picks > was.mixer_picks,
        Wait::ColourBlind => s.look.vision != colour::vision::Vision::Normal,
    }
}

/// The step's control, where it is.
fn target_rect(f: &Frame, st: &Step, s: &State) -> Option<Rect> {
    match &st.target {
        Target::Nothing => None,
        Target::Element(e) => f.rect_of(e),
        Target::PanelTab(l) => crate::shell::panel::tabs_for(s.workspace)
            .iter()
            .position(|t| t.0 == *l)
            .and_then(|i| f.rect_of(&format!("panel/tab/{i}"))),
        Target::WorkspaceTab(n) => s
            .settings
            .workspaces
            .iter()
            .take(crate::settings::MAX_WORKSPACES)
            .position(|w| w.name == *n)
            .and_then(|i| f.rect_of(&format!("header/tab/{i}"))),
    }
}

/// Each pass, after everything: the first-time offer, the step shown, moving on when it's
/// done.
pub fn build(f: &mut Frame, win: Rect, s: &mut State) {
    // the first time the app opens: the tour offered once (never in tests)
    if !cfg!(test) && !s.settings.tour_offered && s.tour.is_none() {
        offer(f, win, s);
        return;
    }
    let Some(mut run) = s.tour.take() else {
        return;
    };
    // (the new project, asked for, comes first: wait while "Save first?" is up)
    if s.project.asking.is_some() || s.home.shown {
        s.tour = Some(run);
        return;
    }
    let Some(st) = run.steps.get(run.at).cloned() else {
        finish(s, &run);
        return;
    };
    if let Some(w) = st.workspace
        && run.snap.is_none()
        && s.workspace != w
    {
        let id = format!("{w:?}").to_lowercase();
        crate::shell::workspaces::switch(s, &id);
    }
    let snap = run.snap.get_or_insert_with(|| Snap::of(s));
    // (an undo is against the most the history held during the step: what came just before
    // it may still have been arriving as it started)
    if st.wait == Wait::Undo {
        snap.drawn = snap.drawn.max(s.tooling.history_done);
    }
    let was = snap.clone();
    let p = f.pointer();
    if p.pressed && target_rect(f, &st, s).is_some_and(|r| r.contains(p.x, p.y)) {
        run.touched = true;
    }
    if st.wait != Wait::Next && done(&st, &was, s, f, run.touched) {
        if run.practice {
            let k = task_id(run.id, run.at);
            if !s.settings.practice_done.contains(&k) {
                s.settings.practice_done.push(k);
            }
            run.nice = Some(std::time::Instant::now());
        }
        next(&mut run);
        s.tour = Some(run);
        f.again_at(std::time::Instant::now());
        return;
    }
    let pressed = if run.practice {
        practice_card(f, win, s, &run, &st)
    } else {
        tour_card(f, win, s, &run, &st)
    };
    match pressed {
        Some("tour/next") | Some("practice/skip") => next(&mut run),
        Some("tour/back") => {
            run.at -= 1;
            run.snap = None;
            run.touched = false;
        }
        Some("tour/skip") | Some("practice/stop") => {
            s.project.note = if run.practice {
                "Practice stopped: Help › Practice… carries on where you were.".into()
            } else {
                "Tour skipped: Help › Take a tour… starts it again.".into()
            };
            return;
        }
        Some("practice/hint") => run.hint = true,
        Some("practice/show") => {
            if let Some(feat) = st.feature {
                s.help.show(Some(feat));
            }
        }
        _ => {}
    }
    if run.at >= run.steps.len() {
        finish(s, &run);
        return;
    }
    f.again_at(std::time::Instant::now() + std::time::Duration::from_millis(120));
    s.tour = Some(run);
}

fn next(run: &mut Run) {
    run.at += 1;
    run.snap = None;
    run.touched = false;
    run.hint = false;
}

/// A tour's step: everything dimmed but its control, the note beside it.
fn tour_card(f: &mut Frame, win: Rect, s: &State, run: &Run, st: &Step) -> Option<&'static str> {
    let target = target_rect(f, st, s);
    let n = run.steps.len();
    let last = run.at + 1 == n;
    let next = if last { "Finish" } else { "Next" };
    let mut buttons: Vec<(&'static str, &str, Kind)> = Vec::new();
    if st.wait == Wait::Next {
        buttons.push(("tour/next", next, Kind::Primary));
    }
    if run.at > 0 {
        buttons.push(("tour/back", "Back", Kind::Secondary));
    }
    if !last {
        buttons.push(("tour/skip", "Skip tour", Kind::Ghost));
    }
    let count = format!("{} of {n}", run.at + 1);
    let beside = matches!(st.target, Target::Element(e) if e.starts_with("tools/"))
        .then(|| target.map(|r| r.right() + 6.0))
        .flatten();
    // (a panel tab's panel is what you use next: the card stays off it)
    let clear: Vec<Rect> = match st.target {
        Target::PanelTab(_) => f.rect_of("region/panel").into_iter().collect(),
        _ => Vec::new(),
    };
    crate::shell::spotlight::light_clear(
        f,
        win,
        target,
        beside,
        &clear,
        st.title,
        st.note,
        Some(&count),
        &buttons,
    )
    .map(|i| buttons[i].0)
}

/// A practice task: a card in the bottom-left corner (nothing dimmed: the canvas is
/// yours), its control ringed, Show me, Hint, Skip and Stop.
fn practice_card(
    f: &mut Frame,
    win: Rect,
    s: &State,
    run: &Run,
    st: &Step,
) -> Option<&'static str> {
    use krayumi_gpu::Quad;
    use krayumi_ui::text::Style;
    use krayumi_ui::theme::alpha;
    let set = SETS
        .iter()
        .find(|x| x.id == run.id)
        .map_or("Practice", |x| x.title);
    let nice = run
        .nice
        .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1400));
    let mut pressed = None;
    let target = target_rect(f, st, s);
    f.overlay(|f| {
        let t = f.theme();
        if let Some(r) = target {
            let r = r.inset(-5.0);
            f.put(
                Quad::rect(r.x, r.y, r.w, r.h, [0.0; 4])
                    .radius(12.0)
                    .border(3.0, t.coral),
            );
        }
        let w = 380.0f32.min(win.w - 32.0);
        let mut note = st.note.to_string();
        if run.hint
            && let Some(h) = st.hint
        {
            note = format!("{note}\n\nHint: {h}");
        }
        let body = f.lay_out(&note, &Style::body(14.0, t.ink), Some(w - 32.0));
        let h = 16.0 + 20.0 + 8.0 + 24.0 + 6.0 + body.height + 12.0 + 40.0 + 16.0;
        let card = Rect::new(win.x + 100.0, win.bottom() - h - 96.0, w, h);
        f.block(card);
        f.put(
            Quad::rect(
                card.x + 2.0,
                card.y + 6.0,
                card.w,
                card.h,
                alpha(t.ink, 0.18),
            )
            .radius(18.0)
            .shadow(14.0),
        );
        f.put(
            Quad::rect(card.x, card.y, card.w, card.h, t.card)
                .radius(18.0)
                .border(2.0, t.coral),
        );
        let head = format!(
            "{}Practice · {set} · {} of {}",
            if nice { "✓ Nice!  " } else { "" },
            run.at + 1,
            run.steps.len()
        );
        let hl = f.lay_out(
            &head,
            &Style::body(
                12.0,
                if nice {
                    t.coral
                } else {
                    crate::shell::kit::subtle()
                },
            )
            .weight(700),
            None,
        );
        f.put_text(&hl, card.x + 16.0, card.y + 16.0);
        let tl = f.lay_out(st.title, &Style::display(17.0, t.ink).weight(800), None);
        f.put_text(&tl, card.x + 16.0, card.y + 16.0 + 20.0 + 8.0);
        f.put_text(
            &body,
            card.x + 16.0,
            card.y + 16.0 + 20.0 + 8.0 + 24.0 + 6.0,
        );
        let mut x = card.right() - 16.0;
        let mut buttons: Vec<(&'static str, &str, Kind)> = vec![
            ("practice/stop", "Stop", Kind::Ghost),
            ("practice/skip", "Skip", Kind::Ghost),
        ];
        if st.hint.is_some() && !run.hint {
            buttons.push(("practice/hint", "Hint", Kind::Secondary));
        }
        if st.feature.is_some() {
            buttons.push(("practice/show", "Show me", Kind::Primary));
        }
        // (right to left: Show me, Hint, Skip, Stop read left to right)
        buttons.reverse();
        for (name, label, kind) in buttons.iter().rev() {
            let bw = crate::shell::kit::pill_width(f, label);
            x -= bw;
            if crate::shell::kit::pill(
                f,
                name,
                Rect::new(x, card.bottom() - 56.0, bw, 40.0),
                label,
                *kind,
                true,
            ) {
                pressed = Some(*name);
            }
            x -= 8.0;
        }
    });
    pressed
}

/// The tour (or set) done: ticked in Settings.
fn finish(s: &mut State, run: &Run) {
    if run.practice {
        s.project.note = "Practice set done: Help › Practice… has the others.".into();
        return;
    }
    if !s.settings.tours_done.iter().any(|t| t == run.id) {
        s.settings.tours_done.push(run.id.to_string());
    }
    s.project.note = "Tour done. Help › Take a tour… has the others.".into();
}

/// The first-time offer: a card in the middle.
fn offer(f: &mut Frame, win: Rect, s: &mut State) {
    let pressed = crate::shell::spotlight::light(
        f,
        win,
        None,
        None,
        "New to Krayumi?",
        "A three-minute tour shows you the basics: tools, brushes, colour, layers, undo and saving.",
        None,
        &[
            ("tour/offer-yes", "Take the tour", Kind::Primary),
            ("tour/offer-no", "Not now", Kind::Ghost),
        ],
    );
    match pressed {
        Some(0) => {
            s.settings.tour_offered = true;
            start(s, "first-steps");
        }
        Some(_) => {
            s.settings.tour_offered = true;
            s.project.note = "Help › Take a tour… whenever you like.".into();
        }
        None => {}
    }
}

/// The tours' list (Help › Take a tour…): each with its line, ticked when done, Start.
pub fn list(f: &mut Frame, win: Rect, s: &mut State) {
    if !s.tours_ui {
        return;
    }
    let mut open = s.tours_ui;
    let mut was = s.tours_was;
    let size = (520.0, 160.0 + TOURS.len() as f32 * 76.0);
    let inner = crate::shell::kit::modal_content(win, size);
    let done = s.settings.tours_done.clone();
    let mut go: Option<&str> = None;
    crate::shell::kit::modal(
        f,
        "dialog/tours",
        &mut open,
        &mut was,
        win,
        size,
        "Tours",
        |f| {
            let t = f.theme();
            let _ = f.alloc(0.0, inner.h);
            let mut y = inner.y;
            for tour in TOURS {
                let tick = if done.iter().any(|d| d == tour.id) {
                    "✓ "
                } else {
                    ""
                };
                let l = f.lay_out(
                    &format!("{tick}{}", tour.title),
                    &krayumi_ui::text::Style::body(16.0, t.ink).weight(700),
                    None,
                );
                f.put_text(&l, inner.x, y + 4.0);
                let a = f.lay_out(
                    tour.about,
                    &krayumi_ui::text::Style::body(13.0, crate::shell::kit::subtle()),
                    Some(inner.w - 120.0),
                );
                f.put_text(&a, inner.x, y + 8.0 + l.height);
                let bw = crate::shell::kit::pill_width(f, "Start");
                if crate::shell::kit::pill(
                    f,
                    &format!("tours/start/{}", tour.id),
                    Rect::new(inner.right() - bw, y + 6.0, bw, 40.0),
                    "Start",
                    Kind::Primary,
                    true,
                ) {
                    go = Some(tour.id);
                }
                y += 76.0;
            }
        },
    );
    s.tours_ui = open;
    s.tours_was = was;
    if let Some(id) = go {
        f.close();
        s.tours_was = false;
        start(s, id);
    }
}

/// The practice sets' list (Help › Practice…): each with its progress, Start or Continue.
pub fn practice_list(f: &mut Frame, win: Rect, s: &mut State) {
    if !s.practice_ui {
        return;
    }
    let mut open = s.practice_ui;
    let mut was = s.practice_was;
    let size = (520.0, 150.0 + SETS.len() as f32 * 64.0);
    let inner = crate::shell::kit::modal_content(win, size);
    let done = s.settings.practice_done.clone();
    let mut go: Option<(&str, usize)> = None;
    crate::shell::kit::modal(
        f,
        "dialog/practice",
        &mut open,
        &mut was,
        win,
        size,
        "Practice",
        |f| {
            let t = f.theme();
            let _ = f.alloc(0.0, inner.h);
            let mut y = inner.y;
            for set in SETS {
                let n = (set.tasks)().len();
                let first_left = (0..n).find(|i| !done.contains(&task_id(set.id, *i)));
                let did = (0..n)
                    .filter(|i| done.contains(&task_id(set.id, *i)))
                    .count();
                let tick = if did == n { "✓ " } else { "" };
                let l = f.lay_out(
                    &format!("{tick}{}", set.title),
                    &krayumi_ui::text::Style::body(16.0, t.ink).weight(700),
                    None,
                );
                f.put_text(&l, inner.x, y + 4.0);
                let a = f.lay_out(
                    &format!("{did} of {n} done"),
                    &krayumi_ui::text::Style::body(13.0, crate::shell::kit::subtle()),
                    None,
                );
                f.put_text(&a, inner.x, y + 8.0 + l.height);
                let label = match (did, first_left) {
                    (0, _) => "Start",
                    (_, Some(_)) => "Continue",
                    _ => "Again",
                };
                let bw = crate::shell::kit::pill_width(f, label);
                if crate::shell::kit::pill(
                    f,
                    &format!("practice/start/{}", set.id),
                    Rect::new(inner.right() - bw, y + 6.0, bw, 40.0),
                    label,
                    Kind::Primary,
                    true,
                ) {
                    go = Some((set.id, first_left.unwrap_or(0)));
                }
                y += 64.0;
            }
        },
    );
    s.practice_ui = open;
    s.practice_was = was;
    if let Some((id, at)) = go {
        f.close();
        s.practice_was = false;
        practise(s, id, at);
    }
}
