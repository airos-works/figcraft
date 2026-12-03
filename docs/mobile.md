# Mobile view (air/OS Mobile)

When air/OS Mobile (`MobileShell`) is running, FigCraft's document window
switches to a touch layout built with Mobile Kit (version 3;
`apps/figcraft-haiku/native/mobile-kit/MobileKit.h` is a copy of air/OS's
`headers/os/MobileKit.h` for older sysroots). It follows Figma's mobile and
iPad apps (a file browser, the canvas, Layers and Design as sheets, and
prototype play), drawn in the early, skeuomorphic iPad's look: brushed-metal
bars, glossy buttons and segments, grouped tables, and the system's action
sheets and toasts. The other Crafts use the same scheme.

The session, commands, dialogs and file panels are the desktop's; only the
drawing changes. Leaving the shell puts the tab bar, toolbar, layers panel,
inspector and tool back as they were.

## Layouts

A window narrower than 18 touch targets (810 pixels at the default
font size) gets the phone layout; wider ones the tablet layout.

| | Tablet | Phone |
| --- | --- | --- |
| Top bar | **Files**, the file's name, Undo, Redo, Layers, Insert, Design, View, Play, ⋯ | **Files**, the file's name, Undo, Redo, Play, ⋯ |
| Canvas | The rest of the window | The rest of the window |
| Layers | A column on the left (Layers toggles it) | The Layers sheet |
| Tools | A column on the right with **Done** | A bottom bar of Layers, Insert, Design and View segments; each opens a bottom sheet with **Done** |

- **Layers**: the desktop's layers panel (pages, layers, assets): a tap
  selects a layer.
- **Insert**: the canvas tools as tiles: Move, Hand, Frame, Section,
  Rectangle, Ellipse, Line, Arrow, Polygon, Star, Pen, Pencil and Text (on a
  board: Marker, Highlighter, Eraser, Sticky, Shape, Connector, Text and
  Section). On a phone the sheet goes away once a tool is picked, so the
  canvas is there to draw on.
- **Design**: the desktop's inspector (Design, Prototype and Inspect tabs)
  for the selection.
- **View**: zoom out, 100% and in, Zoom to Fit, Zoom to Selection, and the
  file's pages (a tap opens one).
- **Play** presents the prototype in the window (from the current page's
  first flow); its own bar has the close button.
- **⋯**: New Design File, New Board, Open…, Save, Save As…, Place Image…,
  Export…, Export Frames to PDF…, Preferences… and Close File (red).

### File browser

**Files** shows the open files, New Design File, New Board, Open… (the file
panel) and the recent files (name and folder). With a file open its bar has
an **Editor** back button.

### Touch

- A tap is a click: it selects (a long press is a double click, which goes
  into a group or edits text).
- With Move or Hand a finger's drag pans the canvas, unless it starts on the
  selection: then it moves the selection (or, on a handle, resizes it).
- With a drawing tool (shapes, frames, pen, pencil, text, board tools) a
  finger's drag draws.
- The keyboard comes up while text is edited, once the finger has lifted.
- Status messages are the kit's toasts.

## How it works

- `resources/FigCraft.rdef` declares the support (`MOBV`).
- `native/host.cpp` and `native/mobile.h`: `BMobileKit::PrepareWindow` on
  the document window (`VC_WINDOW_MOBILE`, from `host::open_document_window`);
  `B_MOBILE_VIEW_CHANGED` lifts the window's size limits and pushes
  `FC_MOBILE_VIEW` with `TargetSize()`; `fc_host_mobile_skin` passes the
  current skin's colours; `fc_host_action_sheet` opens an `ActionSheet`
  whose answer (or -1) comes back as `FC_SHEET_ANSWER`; `fc_host_toast`.
  While mobile the view is `B_INPUT_METHOD_AWARE` only while the interface
  has a caret, which brings the shell's keyboard up and down; window moves,
  resizes, zooms and full screen wait for the desktop. FigCraft draws its
  menus in egui, so there is no native menu bar to hide.
- `src/shell.rs` turns the events into `FigApp::set_touch`,
  `touch_sheet_answer` and `touch_input` calls and shows what
  `touch_requests` asks for.
- `crates/ui-egui/src/touch/` draws the layout: `chrome.rs` is the Mobile Kit
  look in egui (the same file in each Craft), `mod.rs` FigCraft's layout.
  `app.rs` hands the top bar, the file browser and the panels to it when it
  is on. Kept apart so merges from upstream stay easy.

## Known gaps

- No pinch: the shell sends no pinch gesture, so zoom is the View sheet's.
- The Layers and Design sheets are the desktop's layers panel and inspector,
  with the desktop's control sizes.
- The shell locks a mostly sideways or mostly upright drag to that axis, so
  a nearly straight stroke comes out straight.
- Dialogs (Export, Preferences) are the desktop's, sized for a mouse.
