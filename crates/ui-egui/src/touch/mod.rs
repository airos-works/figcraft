//! FigCraft's touch layout for air/OS Mobile (the Mobile Kit's phone and tablet presentations),
//! after Figma's mobile and iPad apps: a file browser to start from; a metal bar with Files, the
//! file's name, Undo, Redo, Play and ⋯ (a native action sheet with the File menu's commands);
//! the canvas, which a finger pans (a tap selects; a drag that starts on the selection moves it;
//! with a drawing tool chosen, a drag draws); and the Layers, Insert, Design and View sheets,
//! which rise from the bottom on a phone and stand in columns beside the canvas on a tablet
//! (Layers on the left). Play presents the prototype in the window.
//!
//! The host turns it on and off ([`FigApp::set_touch`]), hands over the kit's touch target size
//! and skin, and shows the native sheets and toasts this layout asks for
//! ([`FigApp::touch_requests`], [`FigApp::touch_sheet_answer`]). The desktop layout's panels are
//! left as they were: the touch layout draws its own and puts the tool back when it ends.
//!
//! Kept apart from the desktop interface so merges from upstream stay easy.

pub mod chrome;

use egui::{Align2, Rect, Sense, Stroke, Ui, vec2};
use figcraft_engine::ToolId;
use serde_json::json;

use crate::clock::ToastClock;
use crate::panels::{layers, right};
use crate::theme::Tokens;
use crate::{FigApp, RightTab};
use chrome::{Accessory, BarItem, Button, Edge, Glyph, Metrics, Row, Segment, Skin};

/// What the host knows of the touch layout: the kit's touch target in points, and its skin.
#[derive(Clone, Debug)]
pub struct TouchEnv {
    pub target: f32,
    pub skin: Skin,
}

/// A native action sheet the layout wants shown: its id (the answer names it), title and items
/// (label, destructive).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetRequest {
    pub id: u32,
    pub title: String,
    pub items: Vec<(String, bool)>,
}

/// The tool sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Layers,
    Insert,
    Design,
    View,
}

const PHONE_TOOLS: [Tool; 4] = [Tool::Layers, Tool::Insert, Tool::Design, Tool::View];
const TABLET_TOOLS: [Tool; 3] = [Tool::Insert, Tool::Design, Tool::View];

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Tool::Layers => "Layers",
            Tool::Insert => "Insert",
            Tool::Design => "Design",
            Tool::View => "View",
        }
    }
    fn glyph(self) -> Glyph {
        match self {
            Tool::Layers => Glyph::Layers,
            Tool::Insert => Glyph::Add,
            Tool::Design => Glyph::Brush,
            Tool::View => Glyph::ZoomIn,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Tool::Layers => "tool-layers",
            Tool::Insert => "tool-insert",
            Tool::Design => "tool-design",
            Tool::View => "tool-view",
        }
    }
}

/// The Insert sheet's tools, for a design file and for a board.
const DESIGN_TOOLS: [(ToolId, &str); 13] = [
    (ToolId::Move, "Move"),
    (ToolId::Hand, "Hand"),
    (ToolId::Frame, "Frame"),
    (ToolId::Section, "Section"),
    (ToolId::Rectangle, "Rectangle"),
    (ToolId::Ellipse, "Ellipse"),
    (ToolId::Line, "Line"),
    (ToolId::Arrow, "Arrow"),
    (ToolId::Polygon, "Polygon"),
    (ToolId::Star, "Star"),
    (ToolId::Pen, "Pen"),
    (ToolId::Pencil, "Pencil"),
    (ToolId::Text, "Text"),
];
const BOARD_TOOLS: [(ToolId, &str); 10] = [
    (ToolId::Move, "Move"),
    (ToolId::Hand, "Hand"),
    (ToolId::Marker, "Marker"),
    (ToolId::Highlighter, "Highlighter"),
    (ToolId::Eraser, "Eraser"),
    (ToolId::Sticky, "Sticky"),
    (ToolId::BoardShape, "Shape"),
    (ToolId::Connector, "Connector"),
    (ToolId::Text, "Text"),
    (ToolId::Section, "Section"),
];

/// Tools whose drag does something on the canvas; with the others (Move, Hand) a finger's drag
/// pans, unless it starts on the selection.
fn drags(tool: ToolId) -> bool {
    !matches!(tool, ToolId::Move | ToolId::Scale | ToolId::Hand | ToolId::Comment | ToolId::Annotation | ToolId::Eyedropper)
}

/// What a native sheet's item does.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Invoke(&'static str),
    Close,
}

/// A finger dragging on the canvas as a pointer: where it went down and how far it has moved.
#[derive(Clone, Copy, Debug)]
struct Drag {
    origin: egui::Pos2,
    moved: egui::Vec2,
}

pub struct Touch {
    m: Metrics,
    skin: Skin,
    tool: Option<Tool>,
    /// Tablet: the layers column shows.
    layers: bool,
    sheets: Vec<SheetRequest>,
    toasts: Vec<String>,
    /// The sheet waiting for its answer, and what its items do.
    asked: Option<(u32, Vec<Act>)>,
    next_sheet: u32,
    /// The canvas tool when the touch layout started, given back when it ends.
    desktop_tool: ToolId,
    drag: Option<Drag>,
}

impl FigApp {
    /// Turns the touch layout on (air/OS Mobile; the kit's target size and skin) or off (`None`,
    /// the desktop layout as it was). Calling it again while on updates the target and skin.
    pub fn set_touch(&mut self, env: Option<TouchEnv>) {
        match (env, self.touch.as_mut()) {
            (Some(env), Some(t)) => {
                t.m = Metrics::new(env.target, egui::FontFamily::Name("semibold".into()));
                t.skin = env.skin;
            }
            (Some(env), None) => {
                self.touch = Some(Touch {
                    m: Metrics::new(env.target, egui::FontFamily::Name("semibold".into())),
                    skin: env.skin,
                    tool: None,
                    layers: false,
                    sheets: Vec::new(),
                    toasts: Vec::new(),
                    asked: None,
                    next_sheet: 1,
                    desktop_tool: self.session.tool.tool,
                    drag: None,
                });
            }
            (None, Some(_)) => {
                if let Some(t) = self.touch.take()
                    && self.session.tool.tool != t.desktop_tool
                {
                    self.run("tool.set", json!({"tool": t.desktop_tool.id()}));
                }
            }
            (None, None) => {}
        }
    }

    /// The touch layout is on.
    pub fn is_touch(&self) -> bool {
        self.touch.is_some()
    }

    /// A finger's drag on the canvas: the shell sends a finger's movement as a touchpad's scroll
    /// gesture, which pans the canvas. With a drawing tool chosen, or when the drag starts on the
    /// selection, it becomes a press, moves and a release here instead, so it draws or moves what
    /// is selected. Call this with each frame's input before the frame.
    pub fn touch_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.touch.is_some() {
            // The shell's finger scroll comes as wheel lines of about 100 pixels, which the host
            // turns into points at egui's 40 a line: put the finger's own distance back, so the
            // canvas, the sheets and a dragged selection follow it.
            let finger = 100.0 / ctx.options(|o| o.input_options.line_scroll_speed).max(1.0);
            for e in &mut raw.events {
                if let egui::Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, delta, .. } = e {
                    *delta *= finger;
                }
            }
        }
        if self.touch.is_none() || self.ui.present.is_some() || self.ui.home || !self.has_files() {
            if let Some(t) = self.touch.as_mut() {
                t.drag = None;
            }
            return;
        }
        let canvas = self.canvas.rect;
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let tool = self.session.tool.tool;
        // The selection's outline on the screen, a little larger (its handles).
        let selected = self.session.doc().ok().and_then(|doc| figcraft_engine::tools::selection_box(doc, &self.session.selection())).map(|q| {
            let pts: Vec<egui::Pos2> = q.iter().map(|p| self.to_screen(p.x, p.y)).collect();
            Rect::from_points(&pts)
        });
        let Some(t) = self.touch.as_mut() else { return };
        let grab = t.m.text;
        let mut out = Vec::with_capacity(raw.events.len());
        for e in std::mem::take(&mut raw.events) {
            let egui::Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, phase, delta, modifiers, .. } = e else {
                out.push(e);
                continue;
            };
            match phase {
                egui::TouchPhase::Start => {
                    let on_canvas = pointer.filter(|p| canvas.contains(*p));
                    let holds = |p: egui::Pos2| drags(tool) || selected.is_some_and(|r| r.expand(grab).contains(p));
                    let Some(at) = on_canvas.filter(|p| holds(*p)) else {
                        out.push(e);
                        continue;
                    };
                    t.drag = Some(Drag { origin: at, moved: egui::Vec2::ZERO });
                    out.push(egui::Event::PointerMoved(at));
                    out.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers });
                }
                egui::TouchPhase::Move => match t.drag.as_mut() {
                    Some(d) => {
                        d.moved += delta;
                        out.push(egui::Event::PointerMoved(d.origin + d.moved));
                    }
                    None => out.push(e),
                },
                egui::TouchPhase::End | egui::TouchPhase::Cancel => match t.drag.take() {
                    Some(d) => {
                        let at = d.origin + d.moved;
                        out.push(egui::Event::PointerMoved(at));
                        out.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers });
                    }
                    None => out.push(e),
                },
            }
        }
        raw.events = out;
    }

    /// The native sheets and toasts the touch layout asked for since the last call.
    pub fn touch_requests(&mut self) -> (Vec<SheetRequest>, Vec<String>) {
        match self.touch.as_mut() {
            Some(t) => (std::mem::take(&mut t.sheets), std::mem::take(&mut t.toasts)),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// A native sheet's answer: the item chosen, or `None` when it was dismissed.
    pub fn touch_sheet_answer(&mut self, id: u32, index: Option<usize>) {
        let Some(t) = self.touch.as_mut() else { return };
        let Some((asked, acts)) = t.asked.take() else { return };
        if asked != id {
            t.asked = Some((asked, acts));
            return;
        }
        let Some(act) = index.and_then(|i| acts.get(i).cloned()) else { return };
        match act {
            Act::Invoke(cmd) => {
                crate::menus::invoke(self, cmd);
                if matches!(cmd, "file.new" | "file.newBoard" | "file.open") {
                    self.ui.home = false;
                }
            }
            Act::Close => crate::menus::invoke(self, "file.close"),
        }
    }
}

impl Touch {
    fn ask(&mut self, title: &str, items: Vec<(&str, bool, Act)>) {
        let id = self.next_sheet;
        self.next_sheet = self.next_sheet.wrapping_add(1).max(1);
        self.sheets.push(SheetRequest { id, title: title.to_owned(), items: items.iter().map(|(l, d, _)| ((*l).to_owned(), *d)).collect() });
        self.asked = Some((id, items.into_iter().map(|(_, _, a)| a).collect()));
    }
}

fn child(ui: &mut Ui, rect: Rect, salt: &str) -> Ui {
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(salt).layout(egui::Layout::top_down(egui::Align::Min)));
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    c
}

fn env(app: &FigApp) -> Option<(Metrics, Skin)> {
    app.touch.as_ref().map(|t| (t.m.clone(), t.skin))
}

fn phone(app: &FigApp, ctx: &egui::Context) -> bool {
    app.touch.as_ref().is_some_and(|t| t.m.is_phone(ctx.content_rect().width()))
}

// ---------------------------------------------------------------- the top bar

/// The bar at the top, in place of the tab bar: Files (or Editor), the file's name, Undo, Redo,
/// Play and ⋯; on a tablet the sheets' buttons too.
pub(crate) fn top_bar(app: &mut FigApp, ui: &mut Ui) {
    let Some((m, skin)) = env(app) else { return };
    // Notices have no toast area of their own here: the kit's toast shows them.
    if let Some((msg, ToastClock::Raised)) = app.ui.toast.clone()
        && let Some(t) = app.touch.as_mut()
    {
        t.toasts.push(msg);
        app.ui.toast = None;
    }
    if app.ui.present.is_some() {
        return;
    }
    let phone = phone(app, ui.ctx());
    let home = !app.has_files() || app.ui.home;
    let tool = app.touch.as_ref().and_then(|t| t.tool);
    let layers_on = app.touch.as_ref().is_some_and(|t| t.layers);
    let title = if home { "Files".to_owned() } else { app.session.docs.get(app.session.active).map(|d| d.doc.name.clone()).unwrap_or_default() };
    let mut tapped = None;
    egui::Panel::top("touch_top").exact_size(m.bar()).resizable(false).frame(egui::Frame::NONE).show(ui, |ui| {
        let bar = ui.max_rect();
        let mut left = Vec::new();
        let mut right = Vec::new();
        if home {
            if app.has_files() {
                left.push(BarItem::new("editor", Button::Back("Editor")));
            }
            right.push(BarItem::new("open", Button::Plain(Glyph::Folder, false)));
            right.push(BarItem::new("new", Button::Plain(Glyph::Add, false)));
        } else {
            left.push(BarItem::new("files", Button::Back("Files")));
            right.push(BarItem::new("more", Button::Plain(Glyph::More, false)));
            right.push(BarItem::new("play", Button::Plain(Glyph::Play, false)));
            if !phone {
                for t in TABLET_TOOLS.iter().rev() {
                    right.push(BarItem::new(t.id(), Button::Plain(t.glyph(), tool == Some(*t))));
                }
                right.push(BarItem::new("layers", Button::Plain(Glyph::Layers, layers_on)));
            }
            right.push(BarItem::new("redo", Button::Plain(Glyph::Redo, false)));
            right.push(BarItem::new("undo", Button::Plain(Glyph::Undo, false)));
        }
        tapped = chrome::title_bar(ui, bar, Edge::Top, &m, &skin, &title, &left, &right);
    });
    match tapped {
        Some("editor") => app.ui.home = false,
        Some("files") => {
            app.ui.home = true;
            if let Some(t) = app.touch.as_mut() {
                t.tool = None;
            }
        }
        Some("open") => app.open_dialog(),
        Some("new") => new_file(app, "file.new"),
        Some("more") => more_sheet(app),
        Some("play") => {
            app.run("proto.present", json!({}));
        }
        Some("undo") => crate::menus::invoke(app, "edit.undo"),
        Some("redo") => crate::menus::invoke(app, "edit.redo"),
        Some("layers") => {
            if let Some(t) = app.touch.as_mut() {
                t.layers = !t.layers;
            }
        }
        Some(id) => {
            if let Some(t) = TABLET_TOOLS.iter().find(|t| t.id() == id) {
                toggle_tool(app, *t);
            }
        }
        None => {}
    }
}

fn new_file(app: &mut FigApp, cmd: &str) {
    app.run(cmd, json!({}));
    app.ui.home = false;
}

fn toggle_tool(app: &mut FigApp, tool: Tool) {
    if let Some(t) = app.touch.as_mut() {
        t.tool = if t.tool == Some(tool) { None } else { Some(tool) };
    }
    if tool == Tool::Design {
        app.ui.right_tab = RightTab::Design;
    }
}

/// ⋯: the File menu's commands in a native sheet.
fn more_sheet(app: &mut FigApp) {
    let Some(t) = app.touch.as_mut() else { return };
    t.ask(
        "File",
        vec![
            ("New Design File", false, Act::Invoke("file.new")),
            ("New Board", false, Act::Invoke("file.newBoard")),
            ("Open…", false, Act::Invoke("file.open")),
            ("Save", false, Act::Invoke("file.save")),
            ("Save As…", false, Act::Invoke("file.saveAs")),
            ("Place Image…", false, Act::Invoke("file.placeImage")),
            ("Export…", false, Act::Invoke("file.export")),
            ("Export Frames to PDF…", false, Act::Invoke("file.exportFramesPdf")),
            ("Preferences…", false, Act::Invoke("app.preferences")),
            ("Close File", true, Act::Close),
        ],
    );
}

// ---------------------------------------------------------------- the file browser

/// The file browser, in place of the home screen: the open files, New and Open, and the recent
/// files.
pub(crate) fn start_screen(app: &mut FigApp, ui: &mut Ui) {
    let Some((m, _)) = env(app) else { return };
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
        let body = ui.max_rect();
        chrome::table_background(ui.painter(), body, ui.visuals().dark_mode);
        let mut c = child(ui, body, "touch-start");
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut c, |ui| {
            let w = ui.available_width();
            let col = (m.target * 14.0).min(w - m.text * 2.0);
            let side = ((w - col) / 2.0).max(m.text);
            ui.add_space(m.text);
            centred(ui, side, |ui| {
                ui.set_max_width(col);
                let docs: Vec<(String, String)> = app
                    .session
                    .docs
                    .iter()
                    .map(|d| {
                        let where_ = d.path.clone().unwrap_or_else(|| "Not saved".into());
                        (d.doc.name.clone(), if d.is_dirty() { format!("Edited · {where_}") } else { where_ })
                    })
                    .collect();
                if !docs.is_empty() {
                    chrome::table_header(ui, &m, "Open");
                    let rows: Vec<Row<'_>> = docs.iter().map(|(t, d)| Row::new(t).detail(d).glyph(Glyph::Layers)).collect();
                    if let Some(i) = chrome::table_group(ui, ui.scope_id().with("open-docs"), &m, &rows) {
                        if i != app.session.active {
                            app.run("doc.switch", json!({"index": i}));
                        }
                        app.ui.home = false;
                    }
                    ui.add_space(m.text);
                }
                chrome::table_header(ui, &m, "Create");
                let rows =
                    [Row::new("New Design File").glyph(Glyph::Add), Row::new("New Board").glyph(Glyph::Grid), Row::new("Open…").glyph(Glyph::Folder)];
                match chrome::table_group(ui, ui.scope_id().with("create"), &m, &rows) {
                    Some(0) => new_file(app, "file.new"),
                    Some(1) => new_file(app, "file.newBoard"),
                    Some(2) => app.open_dialog(),
                    _ => {}
                }
                let recent: Vec<(String, String, String)> = crate::home::home_recents::listed(&app.session.prefs.recent_files)
                    .take(12)
                    .map(|p| {
                        let path = std::path::Path::new(p);
                        let name = path.file_stem().map_or_else(|| p.clone(), |n| n.to_string_lossy().into_owned());
                        let dir = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
                        (name, dir, p.clone())
                    })
                    .collect();
                if !recent.is_empty() {
                    ui.add_space(m.text);
                    chrome::table_header(ui, &m, "Recent");
                    let rows: Vec<Row<'_>> = recent.iter().map(|(n, d, _)| Row::new(n).detail(d)).collect();
                    if let Some(i) = chrome::table_group(ui, ui.scope_id().with("recent"), &m, &rows)
                        && let Some((_, _, path)) = recent.get(i)
                        && app.run_user("file.open", json!({"path": path})).is_some()
                    {
                        app.ui.home = false;
                    }
                }
                ui.add_space(m.target);
            });
        });
    });
}

// ---------------------------------------------------------------- the editor's panels

/// The editor's bars and sheets around the canvas (before the canvas's central panel): the
/// phone's tool bar and its sheet at the bottom; the tablet's layers column on the left and the
/// tool column on the right.
pub(crate) fn panels(app: &mut FigApp, ui: &mut Ui) {
    let Some((m, skin)) = env(app) else { return };
    let ctx = ui.ctx().clone();
    let phone = phone(app, &ctx);
    let full = ctx.content_rect();
    let tool = app.touch.as_ref().and_then(|t| t.tool);
    let t = Tokens::get(&ctx);
    if phone {
        let mut picked = None;
        egui::Panel::bottom("touch_tools").exact_size(m.bar()).resizable(false).frame(egui::Frame::NONE).show(ui, |ui| {
            let bar = ui.max_rect();
            chrome::bar(ui.painter(), bar, Edge::Bottom, &skin);
            let segs: Vec<Segment<'_>> = PHONE_TOOLS.iter().map(|t| Segment::glyph(t.label(), t.glyph())).collect();
            let sel = tool.and_then(|t| PHONE_TOOLS.iter().position(|x| *x == t));
            picked = chrome::segmented(ui, ui.scope_id().with("tools"), bar.shrink2(vec2(m.text * 0.6, 0.0)), &m, &skin, &segs, sel);
        });
        if let Some(i) = picked {
            toggle_tool(app, PHONE_TOOLS[i]);
        }
        if let Some(tool) = app.touch.as_ref().and_then(|t| t.tool) {
            let h = ((full.height() - m.bar() * 2.0) * 0.55).round();
            egui::Panel::bottom("touch_sheet").exact_size(h).resizable(false).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| {
                let rect = ui.max_rect();
                tool_sheet(app, ui, rect, &m, &skin, tool, true);
            });
        }
    } else {
        if app.touch.as_ref().is_some_and(|t| t.layers) {
            let w = (full.width() * 0.24).clamp(m.target * 5.5, m.target * 7.5).round();
            egui::Panel::left("touch_layers").exact_size(w).resizable(false).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().vline(rect.max.x - 0.5, rect.y_range(), Stroke::new(1.0, t.border));
                let mut c = child(ui, rect, "touch-layers");
                layers::left_panel(app, &mut c);
            });
        }
        if let Some(tool) = tool {
            let w = (full.width() * 0.3).clamp(m.target * 6.5, m.target * 8.5).round();
            egui::Panel::right("touch_column").exact_size(w).resizable(false).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| {
                let rect = ui.max_rect();
                tool_sheet(app, ui, rect, &m, &skin, tool, false);
            });
        }
    }
}

fn tool_sheet(app: &mut FigApp, ui: &mut Ui, rect: Rect, m: &Metrics, skin: &Skin, tool: Tool, phone: bool) {
    let (body, done) = chrome::sheet(ui, rect, phone, m, skin, tool.label());
    if done {
        if let Some(t) = app.touch.as_mut() {
            t.tool = None;
        }
        return;
    }
    let mut c = child(ui, body, "touch-sheet");
    match tool {
        // The desktop's own panels, as they lay themselves out.
        Tool::Layers => layers::left_panel(app, &mut c),
        Tool::Design => right::right_panel(app, &mut c),
        Tool::Insert => {
            chrome::touch_spacing(&mut c, m);
            insert_sheet(app, &mut c, m, skin);
        }
        Tool::View => {
            chrome::touch_spacing(&mut c, m);
            view_sheet(app, &mut c, m, skin);
        }
    }
}

/// Insert: the canvas tools as tiles (a tap picks one for the next drag or tap on the canvas).
fn insert_sheet(app: &mut FigApp, ui: &mut Ui, m: &Metrics, skin: &Skin) {
    let board = app.session.doc().is_ok_and(figcraft_engine::board::is_board);
    let tools: &[(ToolId, &str)] = if board { &BOARD_TOOLS } else { &DESIGN_TOOLS };
    let current = app.session.tool.tool;
    let pad = (m.text * 0.8).round();
    let w = ui.available_width();
    let cols = ((w - pad) / (m.target * 2.0)).floor().clamp(3.0, 6.0) as usize;
    let tile_w = ((w - pad) / cols as f32 - pad).floor();
    let tile_h = (m.target * 1.1).round();
    let rows = tools.len().div_ceil(cols);
    let mut pick = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let (all, _) = ui.allocate_exact_size(vec2(w, rows as f32 * (tile_h + pad) + pad), Sense::hover());
        for (i, (tool, label)) in tools.iter().enumerate() {
            let r = Rect::from_min_size(
                all.min + vec2(pad + (i % cols) as f32 * (tile_w + pad), pad + (i / cols) as f32 * (tile_h + pad)),
                vec2(tile_w, tile_h),
            );
            let resp = ui.interact(r, ui.scope_id().with(("tool", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current == *tool, *label));
            let on = current == *tool;
            let (top, bottom, ink) = if on {
                (skin.selected_top, skin.selected_bottom, skin.selected_text)
            } else if resp.is_pointer_button_down_on() {
                (skin.pressed_top, skin.pressed_bottom, skin.control_text)
            } else {
                (skin.control_top, skin.control_bottom, skin.control_text)
            };
            let p = ui.painter();
            chrome::gradient(p, r, 8.0, top, bottom);
            p.rect_stroke(r, 8.0, Stroke::new(1.0, skin.control_border), egui::StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, *label, m.bold_font(0.85), ink);
            if resp.clicked() {
                pick = Some(*tool);
            }
        }
        ui.add_space(pad);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(pad);
            let how = if drags(current) {
                "Drag on the canvas to draw. Move puts the finger back to panning."
            } else {
                "A finger pans the canvas; tap to select, then drag the selection to move it."
            };
            ui.label(egui::RichText::new(how).font(m.font(0.85)).weak());
        });
    });
    if let Some(tool) = pick {
        app.run("tool.set", json!({"tool": tool.id()}));
        // On a phone the sheet goes away so the canvas is there to draw on.
        if phone(app, ui.ctx())
            && let Some(t) = app.touch.as_mut()
        {
            t.tool = None;
        }
    }
}

/// View: the zoom, and the pages of the file.
fn view_sheet(app: &mut FigApp, ui: &mut Ui, m: &Metrics, skin: &Skin) {
    let pad = m.text * 0.8;
    let w = ui.available_width();
    let row = Rect::from_min_size(ui.cursor().min + vec2(pad, pad * 0.6), vec2(w - pad * 2.0, m.control.max(m.target * 0.8)));
    ui.allocate_rect(Rect::from_min_size(ui.cursor().min, vec2(w, row.height() + pad * 1.2)), Sense::hover());
    let zoom = app.session.ds().map(|d| d.view.zoom).unwrap_or(1.0);
    let pct = format!("{:.0}%", zoom * 100.0);
    let segs = [Segment::glyph("Out", Glyph::ZoomOut), Segment::text(&pct), Segment::glyph("In", Glyph::ZoomIn)];
    match chrome::segmented(ui, ui.scope_id().with("zoom"), row, m, skin, &segs, None) {
        Some(0) => {
            app.run("view.zoomOut", json!({}));
        }
        Some(1) => {
            app.run("view.zoom100", json!({}));
        }
        Some(2) => {
            app.run("view.zoomIn", json!({}));
        }
        _ => {}
    }
    // Each page's index in the file's list (dividers are listed there but aren't pages to open).
    let page_ids: Vec<usize> =
        app.session.doc().map(|doc| doc.pages.iter().enumerate().filter(|(_, p)| !doc.is_divider(**p)).map(|(i, _)| i).collect()).unwrap_or_default();
    let pages: Vec<(String, bool)> = app
        .session
        .doc()
        .map(|doc| {
            let current = app.session.ds().ok().map(|d| d.page);
            doc.pages
                .iter()
                .filter(|p| !doc.is_divider(**p))
                .map(|p| (doc.node(*p).map(|n| n.name.clone()).unwrap_or_default(), Some(*p) == current))
                .collect()
        })
        .unwrap_or_default();
    let dark = ui.visuals().dark_mode;
    chrome::table_background(ui.painter(), Rect::from_min_max(ui.cursor().min, ui.max_rect().max), dark);
    let mut go = None;
    let mut fit = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric((m.text * 0.8) as i8, (m.text * 0.5) as i8)).show(ui, |ui| {
            chrome::table_header(ui, m, "Zoom");
            let rows = [Row::new("Zoom to Fit").accessory(Accessory::None), Row::new("Zoom to Selection").accessory(Accessory::None)];
            fit = chrome::table_group(ui, ui.scope_id().with("fit"), m, &rows);
            if !pages.is_empty() {
                ui.add_space(m.text);
                chrome::table_header(ui, m, "Pages");
                let rows: Vec<Row<'_>> =
                    pages.iter().map(|(n, on)| Row::new(n).accessory(if *on { Accessory::Check } else { Accessory::None })).collect();
                go = chrome::table_group(ui, ui.scope_id().with("pages"), m, &rows);
            }
        });
    });
    match fit {
        Some(0) => {
            app.run("view.zoomFit", json!({}));
        }
        Some(1) => {
            app.run("view.zoomSelection", json!({}));
        }
        _ => {}
    }
    if let Some(id) = go.and_then(|i| page_ids.get(i).copied()) {
        app.run("page.select", json!({"index": id}));
    }
}

/// Lays `add` out `side` points in from the left (a margin wider than `egui::Margin`'s 127).
fn centred<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.add_space(side);
        ui.vertical(add).inner
    })
    .inner
}
