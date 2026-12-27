# Pinstar Library API

`pinstar-engine` reuses the native `data` types. `decode` validates without auto-layout. Pass the original saved JSON to `encode` to retain extensions. The host must validate file references and guard publication.

Host-agnostic canvas/diagram engine for Obsidian-compatible `.canvas` files,
Mermaid, DOT, and PlantUML flowcharts. Hosts own keybinds, status lines,
dialogs, and the system clipboard; pinstar owns everything canvas-related.

## Dependency

```toml
# Cargo.toml
[dependencies]
pinstar = { version = "1.1.2", features = ["images"] }
```

The `images` feature enables image-node support (`pinstar::image` module,
`ratatui-image`, `lru`). Set `default-features = false` for a lighter build
without inline images. Defaults enable `images` and `image-defaults`, retaining
the full default format set from the `image` crate.

To select codecs in an embedding application, disable Pinstar's defaults, enable
`images`, and enable formats on your own `image` dependency. Starting with 1.1.4,
`images` alone no longer forces the default codecs; enable `image-defaults` to
retain that behavior explicitly.

```toml
pinstar = { version = "1.1.4", default-features = false, features = ["images"] }
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "gif", "webp"] }
```

## Read-only Mermaid previews

Enable `mermaid-preview` to use `pinstar::preview::render_mermaid(source, columns)`.
It returns styled Ratatui `Line` rows and explicit substitution notices, or an
error. Hosts should retain fenced source with a diagnostic on errors. Pass only
the code-block literal, not its Markdown fences. The host owns source positions,
caching, theming defaults and scroll synchronization.

Parsing uses the published `merman-core-clin 0.6.1`, the
MIT/Apache-2.0 compatibility package with the upstream 0.6 parser API and a maintained YAML backend. No JavaScript
runtime or browser is required. Rust 1.90 or newer is required.
The interactive `.canvas` model, parser, serializer and editing behavior are
unchanged. Unknown or newer syntax is rejected rather than partially rendered.

Flowchart output preserves nodes, connections, edge labels and markers, nested
subgraphs and directions, titles, accessibility text, classes and basic colors /
text modifiers. Cycles and parallel edges are supported. Labels containing HTML
become safe text; Markdown formatting may remain textual. Specialized shapes use
labelled compact outlines. Curves/link lengths use orthogonal routing, animations
are static, and unsupported CSS/configuration is reported. Icons/images are text
placeholders; remote assets are never fetched. Links/tooltips are text, callbacks
never execute. This is syntax-aware terminal approximation, not browser/SVG parity.

Sequence previews support actors, participant aliases, solid/dashed message arrows,
self-messages and nested `loop`, `opt`, `alt` and `else` blocks. Numbered headers
identify lifelines; full messages wrap above their arrows. Activations, parallel
blocks, notes, participant boxes, dynamic participants and other event types
return an error rather than an incomplete preview.

ER previews use entity cards and cardinality-labelled relationships. Attributes,
types, PK/FK/UK keys, comments and disconnected entities remain visible.
State previews use state cards with every outgoing transition, start/end markers,
self-loops and attached notes. Note placement and styling use explicit terminal
equivalents. Composite states and specialized state shapes return an error.
Bare semicolons in state transition labels also return an error: Mermaid treats
their remaining text as additional states. Use a comma in the source label.

Wide flowchart ranks wrap vertically, and horizontal diagrams can use vertical
terminal layout with a notice. Group borders have space reserved inside the
available width; connections cannot overwrite group headings.

Limits: 64 KiB source, 128 nodes/entities/participants, 256 edges/events, 32 groups, 16 nesting levels, 240
columns and 512 diagram rows. Before native parsing, chart-body budgets cap raw `&` characters at 32,
opening delimiters (`[`, `(`, `{`) at 256, `subgraph` words at 32 and block-opening
keywords at 32. State source also has a conservative 16-opening-brace budget.
Labels, directive contents and comments also count: these conservative budgets
cannot be bypassed by quote-state tricks. YAML frontmatter uses a non-expanding
scanner, caps structure depth at 16, and rejects anchors/aliases before native
loading. Literal `&`/`*` in YAML strings and block scalars remain supported. These cases return diagnostics
with source fallback, not partial diagrams. Diagrams that cannot fit the supplied
width return an error instead of clipping nodes or silently losing labels. Render/cache in a
background worker for live previews; never persist decrypted note text to render.

## Architecture Overview

```
┌─────────────────────────────────────────────────────────┐
│  Host application (e.g. clin-rs)                        │
│  ┌───────────┐  ┌──────────┐  ┌──────────────────────┐  │
│  │ Keybinds  │  │ Clipboard│  │ Dialogs / Status bar │  │
│  └─────┬─────┘  └────┬─────┘  └──────────┬───────────┘  │
│        │              │                   │              │
│        ▼              ▼                   ▼              │
│  ┌─────────────────────────────────────────────────┐     │
│  │            pinstar library                      │     │
│  │  PinstarState ◄─── apply_action(PinstarAction)  │     │
│  │       │       ◄─── handle_pinstar_mouse()       │     │
│  │       ▼                                         │     │
│  │  draw_pinstar_view(frame, state, theme, area)   │     │
│  └─────────────────────────────────────────────────┘     │
└─────────────────────────────────────────────────────────┘
```

Hosts resolve their own key events to `PinstarAction` variants and feed them
through `apply_action`. Mouse events go through `handle_pinstar_mouse`. The
renderer `draw_pinstar_view` paints the canvas into any ratatui `Rect`,
reserving one bottom row for the host's footer.

## Quick Start

```rust
use pinstar::{
    PinstarState, Settings, ThemeColors,
    PinstarAction, ActionCtx, ActionOutcome,
    apply_action, draw_pinstar_view, handle_pinstar_mouse,
    execute_menu_action,
};

// 1. Load a canvas file
let mut state = PinstarState::load(Path::new("my_diagram.canvas"))?;

// 2. Configure host-specific settings
state.settings = Settings {
    enable_image_nodes: true,  // show "Add Image Node" in context menus
    image_cache_size: 64,      // LRU slots for decoded images
    rename_uses_id: false,     // false = rename title (clin), true = rename id (standalone)
    show_hints: true,          // false when the host draws its own footer
};

// 3. In your render loop
fn render(frame: &mut Frame, state: &mut PinstarState, area: Rect) {
    let theme = ThemeColors::default(); // or map from your app's theme
    let mouse_pos = state.mouse_pos;    // updated by your mouse handler
    draw_pinstar_view(frame, state, &theme, area, mouse_pos);
}

// 4. Dispatch actions from your keybind system
let outcome = apply_action(
    &mut state,
    PinstarAction::ZoomIn,
    &ActionCtx { area, count: 1 },
);

// 5. Handle host-level requests from the outcome
if let Some(host_action) = outcome.host_action {
    match host_action {
        PinstarAction::Save => { let _ = state.save(); }
        PinstarAction::Quit => { /* exit canvas view */ }
        PinstarAction::Help => { /* open your help screen */ }
        PinstarAction::AddImageNode => { /* open file picker, then: */ }
        PinstarAction::ToggleOrthogonal => { /* persist preference */ }
        _ => {}
    }
}
if let Some(notice) = outcome.notice {
    // display transient status message
}
```

## Core Types

### `PinstarState`

Central mutable state for one canvas session. Created via `PinstarState::load(path)`.

```rust
let mut state = PinstarState::load(Path::new("diagram.canvas"))?;
```

Key fields accessible to hosts:

| Field | Type | Description |
|---|---|---|
| `path` | `PathBuf` | File being edited |
| `format` | `SupportedFormat` | Detected file format |
| `data` | `CanvasData` | Live node/edge data |
| `settings` | `Settings` | Host behavior switches |
| `selection` | `Selection<String>` | Multi-select state (primary + extras) |
| `selected_edge_id` | `Option<String>` | Currently selected edge |
| `floating_editor` | `Option<TextArea>` | Inline node text editor |
| `raw_editor` | `TextArea` | Source-view text editor |
| `editor_focus` | `bool` | Whether raw editor has focus |
| `context_menu` | `Option<PinstarContextMenu>` | Active context menu |
| `mouse_pos` | `Option<(u16, u16)>` | Current mouse position (host must set) |
| `locked` | `bool` | Editing locked (auto-true for flowcharts) |
| `show_grid` | `bool` | Grid dots visible |
| `show_help` | `bool` | Help overlay active |
| `orthogonal_connections` | `bool` | Right-angle edges |
| `rename_popup` | `Option<TextArea>` | Active rename popup |
| `trigger_ext_editor` | `bool` | Flag: host should open external editor |
| `trigger_image_picker` | `bool` | Flag: host should open image file dialog |
| `footer_hint` | `String` | Context-sensitive hint text for host footer |
| `last_area` | `Rect` | Last rendered area |

Key methods:

```rust
state.save()?;                           // serialize + atomic write
let pending = state.has_unsaved_changes(); // includes unapplied raw-source edits
let error = state.take_save_error();     // display eager-save failures in the host
state.sync_to_raw_editor();              // data → raw editor text
state.sync_from_raw_editor()?;           // raw editor text → data
state.rename_node_title(new_title);      // rename selected node
state.copy_selected_nodes();             // copy selected nodes + internal edges
state.paste_nodes();                     // paste clipboard with cascading offset
state.paste_nodes_at(x, y);              // paste clipboard anchored at canvas (x, y)
state.duplicate_selected_nodes();        // duplicate selection in-place with offset
state.add_image_node_with(path, x, y);   // add image node at position
state.toggle_editor();                   // toggle raw source editor
state.finish_connection(&target_id);     // complete edge creation
state.finish_delete_connection(&target_id); // complete edge deletion
state.active_mode_message();             // status text for connection/resize modes
state.select_edge_of_selected_node(idx); // select Nth edge of current node
state.open_edge_menu_centered(area);     // open edge context menu
```

### `Settings`

```rust
pub struct Settings {
    pub enable_image_nodes: bool,  // default: false
    pub image_cache_size: usize,   // default: 32
    pub rename_uses_id: bool,      // default: false
    pub show_hints: bool,          // default: true
}
```

### `PinstarAction`

All possible canvas actions. The host maps its own keybinds onto these.

**Host-level actions** (returned via `ActionOutcome::host_action` for the host to handle):

| Variant | Host responsibility |
|---|---|
| `Quit` | Exit canvas view |
| `Save` | Call `state.save()` |
| `Help` | Open help screen |
| `AddImageNode` | Open file dialog → `state.add_image_node_with(path, x, y)` |
| `ToggleOrthogonal` | Persist the preference per vault/project |

**Stateful actions** (consumed by `apply_action`, no host handling needed):

`Undo`, `Redo`, `ZoomIn`, `ZoomOut`, `ZoomFineIn`, `ZoomFineOut`,
`MoveLeft`, `MoveRight`, `MoveUp`, `MoveDown`, `EditOrConnect`,
`OpenContextMenu`, `MenuUp`, `MenuDown`, `MenuSelect`, `MenuClose`,
`CreateConnection`, `DeleteConnection`, `RenameNode`, `ResizeMode`,
`CopyNodes`, `PasteNodes`, `DuplicateNodes`,
`SetColor`, `DeleteNode`, `DeleteAllConnections`, `AddTextNode`, `AddGroup`,
`ToggleGrid`, `ToggleEditorPane`, `CycleFocus`, `RenameConfirm`,
`RenameCancel`, `ConfirmResize`, `CancelResize`, `EditorUnfocus`,
`CloseEditor`, `CloseEditorAlt`

**Standalone-only** (used by the pinstar binary's default keymap, ignored by hosted use):

`PickShape`, `PickOrientation`, `ToggleLock`, `OpenExternalEditor`,
`OpenWholeFileEditor`, `ShowHelp`

### `ActionCtx`

```rust
pub struct ActionCtx {
    pub area: Rect,    // terminal area the canvas occupies
    pub count: usize,  // repeat count from host's prefix resolver (1-based)
}
```

### `ActionOutcome`

```rust
pub struct ActionOutcome {
    pub host_action: Option<PinstarAction>,  // host-level request
    pub notice: Option<&'static str>,        // transient status message
}
```

### `MouseOutcome`

```rust
pub struct MouseOutcome {
    pub consumed: bool,                // event was handled
    pub notice: Option<&'static str>,  // transient status message
    pub clipboard: Option<String>,     // text to write to system clipboard
}
```

## Input Handling

### Keyboard: `apply_action`

```rust
pub fn apply_action(
    state: &mut PinstarState,
    action: PinstarAction,
    ctx: &ActionCtx,
) -> ActionOutcome;
```

Host resolves key events → `PinstarAction`, calls `apply_action`. Stateful
actions are consumed. Host-level actions are echoed back via
`outcome.host_action` for the host to fulfill.

### Mouse: `handle_pinstar_mouse`

```rust
pub fn handle_pinstar_mouse(
    state: &mut PinstarState,
    mouse: crossterm::event::MouseEvent,
    area: Rect,
) -> MouseOutcome;
```

Handles click, drag, scroll, marquee selection, context menus, resize
handles, and text selection. The host must:

1. Set `state.mouse_pos` before calling
2. Handle `outcome.clipboard` (write to system clipboard)
3. Display `outcome.notice` if present
4. Check `state.trigger_image_picker` after the call

### Context Menus: `execute_menu_action`

```rust
pub fn execute_menu_action(
    state: &mut PinstarState,
    label: &str,
    menu_type: PinstarMenuType,
    menu_x: u16,
    menu_y: u16,
) -> ActionOutcome;
```

Execute a context menu item by its label string. Used when the host intercepts
menu selection through its own keybind system rather than letting the engine
handle `MenuSelect`.

### Standalone Keymap: `handle_pinstar_event`

```rust
pub fn handle_pinstar_event(
    state: &mut PinstarState,
    key: KeyEvent,
    running: &mut bool,
    area: Rect,
) -> bool;
```

Default hardcoded keymap used by the standalone `pinstar` binary. Hosts with
their own keybind system (like clin-rs) should use `apply_action` instead.

## Rendering

```rust
pub fn draw_pinstar_view(
    frame: &mut Frame,
    state: &mut PinstarState,
    theme: &ThemeColors,
    area: Rect,
    mouse_pos: Option<(u16, u16)>,
);
```

Renders the full canvas view into `area`. Reserves the bottom row for the
host's footer/statusline. Handles both canvas-format rendering (node blocks,
edges, marquee) and flowchart-format rendering (shapes, braille borders,
box-drawing orthogonal edges).

### `ThemeColors`

Map your app's theme to pinstar's theme struct:

```rust
pub struct ThemeColors {
    pub accent: Color,
    pub heading: Color,
    pub success: Color,
    pub warning: Color,
    pub destructive: Color,
    pub muted: Color,
    pub text: Color,
    pub fg: Color,
    pub bg: Color,
    pub border: Color,
    pub tag: Color,
    pub folder: Color,
    pub highlight_fg: Color,
    pub highlight_bg: Color,
}
```

All fields have sensible defaults via `ThemeColors::default()`.

## Data Model (`pinstar::data`)

Obsidian-compatible `.canvas` JSON format. All types derive `Serialize` +
`Deserialize`.

### `CanvasData`

```rust
pub struct CanvasData {
    pub nodes: Vec<CanvasNode>,
    pub edges: Vec<CanvasEdge>,
    pub orientation: DiagramOrientation,  // default: TopDown
}
```

### `CanvasNode`

```rust
pub enum CanvasNode {
    Text(TextNode),
    File(FileNode),
    Link(LinkNode),
    Group(GroupNode),
}
```

Common accessors on `CanvasNode`: `id()`, `pos()`, `size()`, `set_pos()`,
`set_size()`, `color()`, `title()`.

### Node Types

```rust
pub struct TextNode {
    pub id: String,
    pub x: f64, pub y: f64,
    pub width: f64, pub height: f64,
    pub text: String,
    pub title: Option<String>,
    pub color: Option<String>,
    pub shape: NodeShape,  // Rectangle, Diamond, Circle, Cylinder, Stadium
}

pub struct FileNode {
    pub id: String,
    pub x: f64, pub y: f64,
    pub width: f64, pub height: f64,
    pub file: String,
    pub subpath: Option<String>,
    pub title: Option<String>,
    pub color: Option<String>,
}

pub struct LinkNode {
    pub id: String,
    pub x: f64, pub y: f64,
    pub width: f64, pub height: f64,
    pub url: String,
    pub title: Option<String>,
    pub color: Option<String>,
}

pub struct GroupNode {
    pub id: String,
    pub x: f64, pub y: f64,
    pub width: f64, pub height: f64,
    pub label: Option<String>,
    pub color: Option<String>,
}
```

### `CanvasEdge`

```rust
pub struct CanvasEdge {
    pub id: String,
    pub from_node: String,
    pub from_side: Option<String>,
    pub to_node: String,
    pub to_side: Option<String>,
    pub label: Option<String>,
    pub color: Option<String>,
    pub style: EdgeStyle,  // Solid, Dashed, Dotted, Thick
}
```

### Creating Canvas Data Programmatically

```rust
use pinstar::data::*;

let data = CanvasData {
    nodes: vec![
        CanvasNode::Text(TextNode {
            id: "node1".into(),
            x: 0.0, y: 0.0,
            width: 250.0, height: 60.0,
            text: "Hello".into(),
            title: None,
            color: Some("1".into()),  // palette index or "#rrggbb"
            shape: NodeShape::default(),
        }),
    ],
    edges: vec![],
    orientation: DiagramOrientation::default(),
};

// Serialize to .canvas JSON
let json = serde_json::to_string_pretty(&data)?;
```

## Format Support (`pinstar::formats`)

```rust
pub enum SupportedFormat {
    Canvas,    // .canvas (Obsidian JSON)
    Mermaid,   // .md, .mmd, .mermaid
    Dot,       // .dot, .gv
    PlantUml,  // .puml, .plantuml, .iuml
}
```

```rust
// Auto-detect from file extension
let format = pinstar::formats::detect_format(path);

// Load any supported format into CanvasData
let data = pinstar::formats::load_from_format(path, &content, format)?;

// Save back (round-trips flowchart source, serializes canvas as JSON)
let output = pinstar::formats::save_to_format(&data, &original, format, write_layout)?;
```

Flowchart formats auto-apply hierarchical layout when no existing positions
are found. Canvas format uses force-directed layout for unpositioned nodes.

Interactive parsers reject unsupported syntax instead of loading a partial
diagram. This subset is narrower than the optional read-only Mermaid preview;
see the README compatibility notes. Canvas saves merge additional JSON fields
from the source by node/edge ID, without adding fields to the public data types.

Default saves compare the loaded source with disk immediately before writing
and reject stale state. A nonblocking file lock coordinates cooperating writers;
busy saves retain their edits for retry. This detects changes between save operations; it is not
a filesystem transaction with unrelated editors. Hosts requiring stronger
coordination can use `set_save_handler`. Host callbacks still receive every
explicit/eager save, including unchanged content. Successful default saves skip
replacement when nothing changed. Save failures retain pending source and data;
hosts must display `take_save_error()` and handle errors from `save()` and
`sync_from_raw_editor()`. Raw drafts are preserved during visual refreshes and
must be applied before an unrelated diagram save. Hosts should suppress automatic
reload while edits or an inline editor are active.

## Image Support (`pinstar::image`, feature = `"images"`)

Background image decode worker + LRU cache. Wire it up during init:

```rust
use pinstar::image::{spawn_worker, ImageCache, DecodedImage};

// Spawn the decode worker thread
let (tx, rx) = spawn_worker();
state.image_decode_tx = Some(tx);
state.image_cache = ImageCache::new(state.settings.image_cache_size);

// If using ratatui-image, provide a picker
state.image_picker = Some(ratatui_image::picker::Picker::from_query_stdio()?);

// In your event loop, poll for completed decodes
while let Ok(result) = rx.try_recv() {
    match result {
        Ok(img) => {
            if let Some(picker) = state.image_picker.as_ref() {
                state.image_cache.install_decoded(img, picker);
            }
        }
        Err(error) => {
            state.image_cache.finish_failed(&error);
            // Display the diagnostic in the host's status area.
        }
    }
}
```

The canvas renderer starts each cache draw pass automatically. Hosts that call
`ImageCache::request` directly must call `begin_frame()` once per draw pass.
Outstanding requests are capped at cache capacity. Additional visible images
use placeholders until cached images leave the view; increase cache capacity to
show more at once. Acknowledge errors with `finish_failed` to release pending
slots. Relative attachment paths resolve beside the canvas file.

## Additional Public Modules

| Module | Key exports | Purpose |
|---|---|---|
| `camera` | `zoom_step`, `pan_centered`, `clamp_world`, `nearest_in_dir` | Viewport math |
| `grid` | `CanvasGridProjection`, `draw_canvas_grid` | Adaptive dot grid |
| `selection` | `Selection<Id>` | Multi-select with primary + extras |
| `overlay` | `MarqueeState`, `draw_canvas_rect_filled`, `muted_canvas_selection_fill` | Selection visuals |
| `menu` | `PinstarContextMenu`, `PinstarMenuType`, `MenuItemSpec`, `menu_specs` | Context menu definitions |
| `help` | Help text content | Keyboard/mouse/format help tabs |
| `textsel` | `MouseTextSelection` | Mouse-driven text selection |
| `theme` | `ThemeColors`, `parse_hex_color`, `get_node_color`, `get_edge_color` | Theme + color utilities |

## Constants

```rust
// Color picker palette shared between canvas and draw views
pub const COLOR_PICKER_PALETTE: &[(&str, &str, Color)] = &[...];

// Delay before re-rendering pixel images after zoom/pan/resize
pub const TRANSFORM_SETTLE: Duration = Duration::from_millis(150);
```

## Utilities

```rust
// Atomic file write (temp + rename) to prevent corruption
pub fn atomic_write(path: &Path, content: &str) -> Result<()>;
```

## Integration Pattern (clin-rs reference)

clin-rs wraps pinstar in a `PinstarPlugin` struct that owns:
- `PinstarState` — the engine state
- Host keybinds + sequence matcher
- Image decode receiver

The integration flow:

1. **Init**: `PinstarState::load(path)` → configure `settings` → `spawn_worker()` → wire `image_decode_tx` and `image_picker`
2. **Render**: call `draw_pinstar_view` → paint host footer over the reserved bottom row
3. **Key events**: map host `CanvasAction` → `PinstarAction` via a 1:1 mapping function → `apply_action` → handle `ActionOutcome`
4. **Mouse events**: set `state.mouse_pos` → `handle_pinstar_mouse` → handle `MouseOutcome` (clipboard, notices, image picker trigger)
5. **Save**: on `ActionOutcome::host_action == Save`, call `state.save()`
6. **Host dialogs**: when `AddImageNode` returned or `trigger_image_picker` set, open file picker → `state.add_image_node_with(path, x, y)` → `state.sync_to_raw_editor()`

```rust
// Minimal host action → lib action mapping (shared subset)
fn to_lib_action(action: CanvasAction) -> PinstarAction {
    match action {
        CanvasAction::Quit       => PinstarAction::Quit,
        CanvasAction::Save       => PinstarAction::Save,
        CanvasAction::Help       => PinstarAction::Help,
        CanvasAction::Undo       => PinstarAction::Undo,
        CanvasAction::Redo       => PinstarAction::Redo,
        CanvasAction::ZoomIn     => PinstarAction::ZoomIn,
        CanvasAction::ZoomOut    => PinstarAction::ZoomOut,
        CanvasAction::MoveUp     => PinstarAction::MoveUp,
        CanvasAction::MoveDown   => PinstarAction::MoveDown,
        CanvasAction::MoveLeft   => PinstarAction::MoveLeft,
        CanvasAction::MoveRight  => PinstarAction::MoveRight,
        CanvasAction::AddTextNode => PinstarAction::AddTextNode,
        CanvasAction::DeleteNode => PinstarAction::DeleteNode,
        // ... remaining 1:1 mappings
    }
}
```

### Saved Canvas edits

`pinstar::data::CanvasData` owns the native Canvas schema. It exposes:

```rust,ignore
fn validate(&self) -> anyhow::Result<()>;
fn node(&self, id: &str) -> Option<&CanvasNode>;
fn edge(&self, id: &str) -> Option<&CanvasEdge>;
fn add_node(&mut self, node: CanvasNode) -> anyhow::Result<()>;
fn update_node(&mut self, id: &str, node: CanvasNode) -> anyhow::Result<()>;
fn delete_node(&mut self, id: &str, cascade: bool) -> anyhow::Result<()>;
fn add_edge(&mut self, edge: CanvasEdge) -> anyhow::Result<()>;
fn update_edge(&mut self, id: &str, edge: CanvasEdge) -> anyhow::Result<()>;
fn delete_edge(&mut self, id: &str) -> anyhow::Result<()>;
```

Mutations validate the resulting document before applying it. Updates keep IDs and
collection order; additions append. Deleting a connected node requires `cascade`.
Validation rejects empty or duplicate IDs within each collection, nonfinite
geometry, nonpositive dimensions, missing endpoints, and sides other than `top`,
`right`, `bottom`, or `left`. Native color strings are preserved. Validation never
initializes layout.

Deserialize saved Canvas JSON directly into `CanvasData` when original positions
must stay unchanged. Serialize through `formats::save_to_format` with the original
source to retain unmodeled root, node, and edge fields; this save path also validates
native Canvas data.

`PinstarState::edit_data` accepts an `FnOnce(&mut CanvasData) -> anyhow::Result<()>`
and returns `anyhow::Result<()>`. It applies one validated semantic edit with one
undo entry and eagerly saves through the existing save owner. Failed edits change
nothing; unchanged data creates no history or save. Publication errors propagate
while retaining the edited draft and undo entry for retry. Existing native setters
use this helper and continue reporting failures through `take_save_error()`.
