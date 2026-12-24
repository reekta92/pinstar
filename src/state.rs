use crate::camera;
use crate::data::CanvasData;
use crate::formats::{self, SupportedFormat};
use crate::menu::{PinstarContextMenu, PinstarMenuType, menu_specs};
use crate::overlay::MarqueeState;
use crate::selection::Selection;
use crate::textsel::MouseTextSelection;

use anyhow::Result;
use ratatui_textarea::{TextArea, WrapMode};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinstarHelpTab {
    Keyboard,
    Mouse,
    Menus,
    Formats,
}

impl PinstarHelpTab {
    pub const ALL: [PinstarHelpTab; 4] = [
        PinstarHelpTab::Keyboard,
        PinstarHelpTab::Mouse,
        PinstarHelpTab::Menus,
        PinstarHelpTab::Formats,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PinstarHelpTab::Keyboard => "Keyboard",
            PinstarHelpTab::Mouse => "Mouse",
            PinstarHelpTab::Menus => "Menus",
            PinstarHelpTab::Formats => "Formats",
        }
    }

    pub fn next(self) -> Self {
        match self {
            PinstarHelpTab::Keyboard => PinstarHelpTab::Mouse,
            PinstarHelpTab::Mouse => PinstarHelpTab::Menus,
            PinstarHelpTab::Menus => PinstarHelpTab::Formats,
            PinstarHelpTab::Formats => PinstarHelpTab::Keyboard,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            PinstarHelpTab::Keyboard => PinstarHelpTab::Formats,
            PinstarHelpTab::Mouse => PinstarHelpTab::Keyboard,
            PinstarHelpTab::Menus => PinstarHelpTab::Mouse,
            PinstarHelpTab::Formats => PinstarHelpTab::Menus,
        }
    }
}

#[derive(Clone)]
pub struct PinstarSnapshot {
    pub data: CanvasData,
    pub has_layout_override: bool,
}

/// Copied canvas nodes and internal edges stored for paste operations.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CanvasClipboard {
    pub nodes: Vec<crate::data::CanvasNode>,
    pub edges: Vec<crate::data::CanvasEdge>,
    pub primary_id: Option<String>,
    pub paste_count: usize,
}

const DUPLICATE_OFFSET_X: f64 = 40.0;
const DUPLICATE_OFFSET_Y: f64 = 40.0;

fn unique_node_id(used: &mut std::collections::HashSet<String>, is_group: bool) -> String {
    let prefix = if is_group { "group_" } else { "node_" };
    loop {
        let id = format!(
            "{prefix}{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        );
        if used.insert(id.clone()) {
            return id;
        }
    }
}

fn unique_edge_id(used: &mut std::collections::HashSet<String>) -> String {
    loop {
        let id = format!("edge_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
        if used.insert(id.clone()) {
            return id;
        }
    }
}

/// Which flavor of rename the popup performs: clin renames the node title,
/// the standalone bin renames the node id (rewiring edges).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameMode {
    Title,
    Id,
}

type SaveHandler = Box<dyn Fn(&Path, &str, &str) -> Result<()> + Send + Sync>;

pub struct PinstarState {
    source: String,
    saved_data: CanvasData,
    saved_layout_override: bool,
    pending_source: Option<String>,
    raw_editor_source: Vec<String>,
    undo_sources: Vec<String>,
    redo_sources: Vec<String>,
    save_handler: Option<SaveHandler>,
    save_error: Option<String>,
    save_failed: bool,
    floating_editor_undo_recorded: bool,
    pub path: PathBuf,
    pub format: SupportedFormat,
    pub data: CanvasData,
    pub settings: crate::Settings,
    pub viewport_x: f64,
    pub viewport_y: f64,
    pub zoom: f64,
    pub selection: Selection<String>,
    pub selected_edge_id: Option<String>,
    pub floating_editor: Option<TextArea<'static>>,
    pub raw_editor: TextArea<'static>,
    pub editor_focus: bool,
    pub mouse_pos: Option<(u16, u16)>,
    pub last_mouse_pos: Option<(u16, u16)>,
    pub last_click: Option<(u16, u16, std::time::Instant)>,
    pub context_menu: Option<PinstarContextMenu>,
    pub context_menu_pos: (f64, f64),
    pub connection_source_id: Option<String>,
    pub resizing_node_id: Option<String>,
    pub is_dragging_resize_handle: bool,
    pub deleting_connection_source_id: Option<String>,
    pub trigger_ext_editor: bool,
    pub trigger_whole_file_editor: bool,
    pub trigger_image_picker: bool,
    pub show_editor_pane: bool,
    pub drag_start_pos: Option<(f64, f64)>,
    pub rename_popup: Option<TextArea<'static>>,
    pub ext_editor_enabled: bool,
    pub last_mouse_canvas_pos: Option<(f64, f64)>,
    pub drag_captured_nodes: std::collections::HashSet<String>,
    pub drag_group_children: std::collections::HashSet<String>,
    pub show_grid: bool,
    pub mouse_selecting: bool,
    pub mouse_dragged: bool,
    pub locked: bool,
    pub last_modified: std::time::SystemTime,
    pub orthogonal_connections: bool,
    pub show_help: bool,
    pub help_tab: PinstarHelpTab,
    pub help_scroll: u16,
    pub select_rect_start: Option<(f64, f64)>,
    pub select_rect_end: Option<(f64, f64)>,
    pub has_layout_override: bool,
    pub undo_stack: Vec<PinstarSnapshot>,
    pub redo_stack: Vec<PinstarSnapshot>,
    pub clipboard: Option<CanvasClipboard>,
    // clin-side interaction state
    pub(crate) mouse_selection: MouseTextSelection,
    pub(crate) text_selection_target: Option<PinstarTextField>,
    pub(crate) floating_editor_rect: Option<ratatui::layout::Rect>,
    pub rename_popup_rect: Option<ratatui::layout::Rect>,
    pub edge_overlay_rect: Option<ratatui::layout::Rect>,
    pub help_requested: bool,
    pub footer_hint: String,
    pub last_area: ratatui::layout::Rect,
    pub is_panning: bool,
    pub marquee: MarqueeState,
    pub right_down_screen: Option<(u16, u16)>,
    pub last_zoom_at: Option<std::time::Instant>,
    pub has_dragged: bool,
    #[cfg(feature = "images")]
    pub image_cache: crate::image::ImageCache,
    #[cfg(feature = "images")]
    pub image_picker: Option<ratatui_image::picker::Picker>,
    #[cfg(feature = "images")]
    pub image_decode_tx: Option<std::sync::mpsc::Sender<crate::image::ImageJob>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinstarTextField {
    Raw,
    Floating,
}

impl PinstarState {
    pub fn load(path: &Path) -> Result<Self> {
        let format = formats::detect_format(path);
        let content = std::fs::read_to_string(path)?;
        let data = formats::load_from_format(path, &content, format)?;
        let mut raw_editor = TextArea::from(content.lines().map(String::from).collect::<Vec<_>>());
        raw_editor.set_cursor_line_style(ratatui::style::Style::default());
        raw_editor.set_wrap_mode(WrapMode::WordOrGlyph);

        let locked = format != SupportedFormat::Canvas;
        let last_modified = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .unwrap_or_else(|_| std::time::SystemTime::now());

        let has_layout_override = content.contains("pinstar_layout:");

        Ok(Self {
            source: content.clone(),
            saved_data: data.clone(),
            saved_layout_override: has_layout_override,
            pending_source: None,
            raw_editor_source: raw_editor.lines().to_vec(),
            undo_sources: Vec::new(),
            redo_sources: Vec::new(),
            save_handler: None,
            save_error: None,
            save_failed: false,
            floating_editor_undo_recorded: false,
            path: path.to_path_buf(),
            format,
            data,
            settings: crate::Settings::default(),
            locked,
            last_modified,
            viewport_x: 0.0,
            viewport_y: 0.0,
            zoom: 0.1,
            selection: Selection::new(),
            selected_edge_id: None,
            floating_editor: None,
            raw_editor,
            editor_focus: false,
            mouse_pos: None,
            last_mouse_pos: None,
            last_click: None,
            context_menu: None,
            context_menu_pos: (0.0, 0.0),
            connection_source_id: None,
            resizing_node_id: None,
            is_dragging_resize_handle: false,
            deleting_connection_source_id: None,
            trigger_ext_editor: false,
            trigger_whole_file_editor: false,
            trigger_image_picker: false,
            show_editor_pane: false,
            drag_start_pos: None,
            rename_popup: None,
            ext_editor_enabled: false,
            last_mouse_canvas_pos: None,
            drag_captured_nodes: std::collections::HashSet::new(),
            drag_group_children: std::collections::HashSet::new(),
            show_grid: true,
            mouse_selecting: false,
            mouse_dragged: false,
            orthogonal_connections: false,
            show_help: false,
            help_tab: PinstarHelpTab::Keyboard,
            help_scroll: 0,
            select_rect_start: None,
            select_rect_end: None,
            has_layout_override,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            clipboard: None,
            mouse_selection: MouseTextSelection::default(),
            text_selection_target: None,
            floating_editor_rect: None,
            rename_popup_rect: None,
            edge_overlay_rect: None,
            help_requested: false,
            footer_hint: String::new(),
            last_area: ratatui::layout::Rect::default(),
            is_panning: false,
            marquee: MarqueeState::new(3),
            right_down_screen: None,
            last_zoom_at: None,
            has_dragged: false,
            #[cfg(feature = "images")]
            image_cache: crate::image::ImageCache::new(32),
            #[cfg(feature = "images")]
            image_picker: None,
            #[cfg(feature = "images")]
            image_decode_tx: None,
        })
    }

    /// Let a host validate the loaded source and persist every eager save.
    pub fn set_save_handler(
        &mut self,
        handler: impl Fn(&Path, &str, &str) -> Result<()> + Send + Sync + 'static,
    ) {
        self.save_handler = Some(Box::new(handler));
    }

    pub fn save(&mut self) -> Result<()> {
        let result = self.save_inner();
        self.save_failed = result.is_err();
        self.save_error = result.as_ref().err().map(|error| format!("{error:#}"));
        result
    }

    /// Apply one semantic edit and eagerly save it. Invalid edits change nothing;
    /// publication failures retain the edited draft and its single undo entry.
    pub fn edit_data(&mut self, edit: impl FnOnce(&mut CanvasData) -> Result<()>) -> Result<()> {
        let result = (|| {
            self.ensure_raw_applied()?;
            let mut next = self.data.clone();
            edit(&mut next)?;
            next.validate()?;
            if next == self.data {
                return Ok(());
            }
            self.record_undo_state();
            self.data = next;
            self.prune_selection_after_restore();
            self.save()
        })();
        if let Err(error) = &result {
            self.save_error = Some(format!("{error:#}"));
        }
        result
    }

    pub fn take_save_error(&mut self) -> Option<String> {
        self.save_error.take()
    }

    pub fn last_save_failed(&self) -> bool {
        self.save_failed
    }

    /// Includes source edits that have not yet been applied to the diagram.
    pub fn has_unsaved_changes(&self) -> bool {
        self.data != self.saved_data
            || self.has_layout_override != self.saved_layout_override
            || self.pending_source.is_some()
            || self.raw_editor.lines() != self.raw_editor_source.as_slice()
    }

    fn save_inner(&mut self) -> Result<()> {
        self.ensure_raw_applied()?;
        if self.format == SupportedFormat::Canvas {
            self.data.validate()?;
        }
        let content = if self.data == self.saved_data
            && self.has_layout_override == self.saved_layout_override
            && self.pending_source.is_none()
        {
            self.source.clone()
        } else {
            formats::save_to_format(
                &self.data,
                self.pending_source.as_deref().unwrap_or(&self.source),
                self.format,
                self.has_layout_override,
            )?
        };
        if let Some(handler) = &self.save_handler {
            handler(&self.path, &self.source, &content)?;
        } else {
            use std::io::Read;
            // Cooperating writers must not interleave source validation and replacement.
            let mut lock = std::fs::File::open(&self.path)?;
            lock.try_lock()?;
            // Windows requires reading through the handle that owns the exclusive lock.
            let mut current_source = String::new();
            lock.read_to_string(&mut current_source)?;
            anyhow::ensure!(
                current_source == self.source,
                "File changed externally; reload before saving (pending edits retained)"
            );
            if content != self.source {
                crate::atomic_write(&self.path, &content)?;
            }
        }
        self.source = content.clone();
        self.saved_data = self.data.clone();
        self.saved_layout_override = self.has_layout_override;
        self.pending_source = None;

        self.set_raw_editor_content(&content);

        if let Ok(metadata) = std::fs::metadata(&self.path)
            && let Ok(modified) = metadata.modified()
        {
            self.last_modified = modified;
        }
        Ok(())
    }

    /// Returns the header-bar status message for the active transient mode
    /// (connection / delete-connection / resize), or None when idle.
    pub fn active_mode_message(&self) -> Option<&'static str> {
        if self.connection_source_id.is_some() {
            Some("CONNECTION MODE: Select target node with mouse or Enter")
        } else if self.deleting_connection_source_id.is_some() {
            Some("DELETE CONNECTION MODE: Select target node to remove link")
        } else if self.resizing_node_id.is_some() {
            Some("RESIZE MODE: Drag mouse to resize, Right-click to confirm")
        } else {
            None
        }
    }

    pub fn record_undo_state(&mut self) {
        let snapshot = PinstarSnapshot {
            data: self.data.clone(),
            has_layout_override: self.has_layout_override,
        };
        self.undo_sources
            .resize_with(self.undo_stack.len(), || self.source.clone());
        self.undo_sources
            .push(self.pending_source.as_ref().unwrap_or(&self.source).clone());
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
            self.undo_sources.remove(0);
        }
        self.redo_stack.clear();
        self.redo_sources.clear();
    }

    fn prune_selection_after_restore(&mut self) {
        if let Some(sel_id) = self.selection.primary.clone()
            && !self.data.nodes.iter().any(|n| n.id() == sel_id)
        {
            self.selection.primary = None;
        }
        self.selection
            .extra
            .retain(|id| self.data.nodes.iter().any(|n| n.id() == id));
        self.drag_captured_nodes.clear();
        if let Some(sel_id) = &self.selected_edge_id
            && !self.data.edges.iter().any(|e| &e.id == sel_id)
        {
            self.selected_edge_id = None;
        }
    }

    pub fn undo(&mut self) -> Result<()> {
        self.ensure_raw_applied()?;
        self.undo_sources
            .resize_with(self.undo_stack.len(), || self.source.clone());
        if let Some(snapshot) = self.undo_stack.pop() {
            let current = PinstarSnapshot {
                data: self.data.clone(),
                has_layout_override: self.has_layout_override,
            };
            self.redo_sources
                .resize_with(self.redo_stack.len(), || self.source.clone());
            self.redo_sources
                .push(self.pending_source.as_ref().unwrap_or(&self.source).clone());
            self.redo_stack.push(current);
            self.pending_source = Some(
                self.undo_sources
                    .pop()
                    .unwrap_or_else(|| self.source.clone()),
            );

            self.data = snapshot.data;
            self.has_layout_override = snapshot.has_layout_override;
            self.prune_selection_after_restore();

            self.save()?;
        }
        Ok(())
    }

    pub fn redo(&mut self) -> Result<()> {
        self.ensure_raw_applied()?;
        self.redo_sources
            .resize_with(self.redo_stack.len(), || self.source.clone());
        if let Some(snapshot) = self.redo_stack.pop() {
            let current = PinstarSnapshot {
                data: self.data.clone(),
                has_layout_override: self.has_layout_override,
            };
            self.undo_sources
                .resize_with(self.undo_stack.len(), || self.source.clone());
            self.undo_sources
                .push(self.pending_source.as_ref().unwrap_or(&self.source).clone());
            self.undo_stack.push(current);
            self.pending_source = Some(
                self.redo_sources
                    .pop()
                    .unwrap_or_else(|| self.source.clone()),
            );

            self.data = snapshot.data;
            self.has_layout_override = snapshot.has_layout_override;
            self.prune_selection_after_restore();

            self.save()?;
        }
        Ok(())
    }

    pub fn reload(&mut self) -> Result<()> {
        let content = std::fs::read_to_string(&self.path)?;
        let data = formats::load_from_format(&self.path, &content, self.format)?;
        self.source = content.clone();
        self.saved_data = data.clone();
        self.saved_layout_override = content.contains("pinstar_layout:");
        self.pending_source = None;
        self.data = data;
        self.save_failed = false;
        self.save_error = None;
        self.has_layout_override = content.contains("pinstar_layout:");
        self.set_raw_editor_content(&content);

        self.prune_selection_after_restore();

        if let Ok(metadata) = std::fs::metadata(&self.path)
            && let Ok(modified) = metadata.modified()
        {
            self.last_modified = modified;
        }
        Ok(())
    }

    // ── selection ──────────────────────────────────────────────────────────

    pub fn all_selected_node_ids(&self) -> std::collections::HashSet<String> {
        self.selection.all()
    }

    pub fn select_nodes_in_rect(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let (min_x, max_x) = if x1 < x2 { (x1, x2) } else { (x2, x1) };
        let (min_y, max_y) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
        let ids: std::collections::HashSet<String> = self
            .data
            .nodes
            .iter()
            .filter(|node| {
                let (nx, ny) = node.pos();
                let (nw, nh) = node.size();
                match node {
                    crate::data::CanvasNode::Group(_) => {
                        let title_height = (2.0 / self.zoom).min(nh);
                        nx + nw > min_x && nx < max_x && ny + title_height > min_y && ny < max_y
                    }
                    _ => nx + nw > min_x && nx < max_x && ny + nh > min_y && ny < max_y,
                }
            })
            .map(|n| n.id().to_string())
            .collect();

        if !ids.is_empty() {
            let primary = ids.iter().next().cloned();
            self.selection.replace_set(ids, primary);
            return;
        }

        self.selection.clear();

        if self.format == SupportedFormat::Canvas || self.format == SupportedFormat::Mermaid {
            self.selected_edge_id = None;
            return;
        }

        // No nodes inside the box: fall back to selecting intersecting
        // connections (flowchart formats).
        let line_intersects_rect = |sx: f64,
                                    sy: f64,
                                    ex: f64,
                                    ey: f64,
                                    min_x: f64,
                                    min_y: f64,
                                    max_x: f64,
                                    max_y: f64|
         -> bool {
            let inside = |x: f64, y: f64| x >= min_x && x <= max_x && y >= min_y && y <= max_y;
            if inside(sx, sy) || inside(ex, ey) {
                return true;
            }
            let intersect =
                |x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, x4: f64, y4: f64| -> bool {
                    let denom = (y4 - y3) * (x2 - x1) - (x4 - x3) * (y2 - y1);
                    if denom.abs() < 0.0001 {
                        return false;
                    }
                    let ua = ((x4 - x3) * (y1 - y3) - (y4 - y3) * (x1 - x3)) / denom;
                    let ub = ((x2 - x1) * (y1 - y3) - (y2 - y1) * (x1 - x3)) / denom;
                    (0.0..=1.0).contains(&ua) && (0.0..=1.0).contains(&ub)
                };
            intersect(sx, sy, ex, ey, min_x, min_y, max_x, min_y)
                || intersect(sx, sy, ex, ey, min_x, max_y, max_x, max_y)
                || intersect(sx, sy, ex, ey, min_x, min_y, min_x, max_y)
                || intersect(sx, sy, ex, ey, max_x, min_y, max_x, max_y)
        };

        let mut found_edge = None;
        for edge in &self.data.edges {
            if let Some(segments) = self.get_edge_segments(edge) {
                let intersects = segments.iter().any(|&(sx, sy, ex, ey)| {
                    line_intersects_rect(sx, sy, ex, ey, min_x, min_y, max_x, max_y)
                });
                if intersects {
                    found_edge = Some(edge.id.clone());
                    break;
                }
            }
        }
        self.selected_edge_id = found_edge;
    }

    pub fn delete_selected_node(&mut self) {
        let ids = self.selection.all();
        let _ = self.edit_data(|data| {
            for id in &ids {
                if data.node(id).is_some() {
                    data.delete_node(id, true)?;
                }
            }
            Ok(())
        });
    }

    // ── edges ──────────────────────────────────────────────────────────────

    pub fn get_edge_segments(
        &self,
        edge: &crate::data::CanvasEdge,
    ) -> Option<Vec<(f64, f64, f64, f64)>> {
        let from_node = self.data.nodes.iter().find(|n| n.id() == edge.from_node)?;
        let to_node = self.data.nodes.iter().find(|n| n.id() == edge.to_node)?;

        let (fx, fy) = from_node.pos();
        let (fw, fh) = from_node.size();
        let (tx, ty) = to_node.pos();
        let (tw, th) = to_node.size();

        let scx = fx + fw / 2.0;
        let scy = fy + fh / 2.0;
        let tcx = tx + tw / 2.0;
        let tcy = ty + th / 2.0;

        let dx = tcx - scx;
        let dy = tcy - scy;
        let is_horiz = dx.abs() > dy.abs();

        let (ax, ay) = if is_horiz {
            if dx > 0.0 { (fx + fw, scy) } else { (fx, scy) }
        } else if dy > 0.0 {
            (scx, fy + fh)
        } else {
            (scx, fy)
        };

        let (bx, by) = if is_horiz {
            if dx > 0.0 { (tx, tcy) } else { (tx + tw, tcy) }
        } else if dy > 0.0 {
            (tcx, ty)
        } else {
            (tcx, ty + th)
        };

        let use_orthogonal = if self.format == SupportedFormat::Canvas {
            self.orthogonal_connections
        } else {
            true
        };

        let segments = if use_orthogonal {
            if is_horiz {
                let mid_x = (ax + bx) / 2.0;
                vec![
                    (ax, ay, mid_x, ay),
                    (mid_x, ay, mid_x, by),
                    (mid_x, by, bx, by),
                ]
            } else {
                let mid_y = (ay + by) / 2.0;
                vec![
                    (ax, ay, ax, mid_y),
                    (ax, mid_y, bx, mid_y),
                    (bx, mid_y, bx, by),
                ]
            }
        } else {
            vec![(ax, ay, bx, by)]
        };

        Some(segments)
    }

    pub fn select_edge_at(&mut self, cx: f64, cy: f64) -> Option<String> {
        let tolerance = 5.0 / self.zoom;
        let mut best: Option<(String, f64)> = None;
        for edge in &self.data.edges {
            let Some(seg) = self.get_edge_segments(edge) else {
                continue;
            };
            for &(sx, sy, ex, ey) in &seg {
                let dx = ex - sx;
                let dy = ey - sy;
                let len_sq = dx * dx + dy * dy;
                if len_sq == 0.0 {
                    let dist = ((cx - sx).powi(2) + (cy - sy).powi(2)).sqrt();
                    if dist < tolerance {
                        match &best {
                            Some((_, bd)) if dist >= *bd => {}
                            _ => best = Some((edge.id.clone(), dist)),
                        }
                    }
                    continue;
                }
                let t = ((cx - sx) * dx + (cy - sy) * dy) / len_sq;
                let t_clamped = t.clamp(0.0, 1.0);
                let px = sx + t_clamped * dx;
                let py = sy + t_clamped * dy;
                let dist = ((cx - px).powi(2) + (cy - py).powi(2)).sqrt();
                if dist < tolerance {
                    match &best {
                        Some((_, bd)) if dist >= *bd => {}
                        _ => best = Some((edge.id.clone(), dist)),
                    }
                }
            }
        }
        if let Some((id, _)) = best {
            self.selected_edge_id = Some(id.clone());
            self.selection.clear();
            Some(id)
        } else {
            self.selected_edge_id = None;
            None
        }
    }

    pub fn set_edge_color(&mut self, color: Option<String>) {
        if let Some(id) = self.selected_edge_id.clone() {
            let _ = self.edit_data(|data| {
                if let Some(mut edge) = data.edge(&id).cloned() {
                    edge.color = color;
                    data.update_edge(&id, edge)?;
                }
                Ok(())
            });
            self.sync_to_raw_editor();
        }
    }

    pub fn set_edge_style(&mut self, style: crate::data::EdgeStyle) {
        if let Some(id) = self.selected_edge_id.clone() {
            let _ = self.edit_data(|data| {
                if let Some(mut edge) = data.edge(&id).cloned() {
                    edge.style = style;
                    data.update_edge(&id, edge)?;
                }
                Ok(())
            });
            self.sync_to_raw_editor();
        }
    }

    pub fn open_edge_context_menu(&mut self, x: u16, y: u16) {
        let specs = menu_specs(
            PinstarMenuType::EdgeMenu,
            false,
            self.format,
            self.settings.enable_image_nodes,
        );
        if specs.is_empty() {
            return;
        }
        self.context_menu = Some(PinstarContextMenu::new(
            x,
            y,
            specs,
            PinstarMenuType::EdgeMenu,
        ));
    }

    /// Opens the edge context menu centered in the given view area.
    pub fn open_edge_menu_centered(&mut self, area: ratatui::layout::Rect) {
        let menu_x = (area.width / 2).saturating_sub(12);
        let menu_y = area.height;
        self.open_edge_context_menu(menu_x, menu_y);
    }

    /// Edges connected to the currently selected node, in stable storage
    /// order. Used by the edge-list overlay and number-key selection.
    pub fn selected_node_edges(&self) -> Vec<&crate::data::CanvasEdge> {
        let Some(node_id) = &self.selection.primary else {
            return Vec::new();
        };
        self.data
            .edges
            .iter()
            .filter(|e| e.from_node == *node_id || e.to_node == *node_id)
            .collect()
    }

    /// Selects the edge at the given 1-based index among the selected node's
    /// connected edges (deselecting the node). Returns its id, or None if out
    /// of range / no node selected.
    pub fn select_edge_of_selected_node(&mut self, index: usize) -> Option<String> {
        let edge_id = {
            let edges = self.selected_node_edges();
            if index >= 1 && index <= edges.len() {
                Some(edges[index - 1].id.clone())
            } else {
                None
            }
        };
        if let Some(edge_id) = edge_id {
            self.selected_edge_id = Some(edge_id.clone());
            self.selection.clear();
            Some(edge_id)
        } else {
            None
        }
    }

    // ── viewport ───────────────────────────────────────────────────────────

    /// Returns true while the view is undergoing continuous transforms
    /// (pan, zoom, node resize, connection drawing). During these states
    /// the pixel image render is suppressed to avoid churning the encode
    /// worker; cheap placeholder text is shown instead.
    pub fn is_view_transforming(&self) -> bool {
        self.resizing_node_id.is_some()
            || self.is_dragging_resize_handle
            || self.drag_start_pos.is_some()
            || self.is_panning
            || self.connection_source_id.is_some()
            || self.deleting_connection_source_id.is_some()
            || self
                .last_zoom_at
                .is_some_and(|t| t.elapsed() < crate::TRANSFORM_SETTLE)
    }

    pub fn sync_from_raw_editor(&mut self) -> Result<()> {
        let content = self.raw_editor.lines().join("\n");
        let result = (|| -> Result<()> {
            let mut data = formats::load_from_format(&self.path, &content, self.format)?;
            if self.format == SupportedFormat::Canvas {
                data.validate()?;
            }
            if data == self.data
                && self.raw_editor.lines() == self.raw_editor_source.as_slice()
                && content.lines().eq(self
                    .pending_source
                    .as_deref()
                    .unwrap_or(&self.source)
                    .lines())
            {
                return self.save();
            }
            self.record_undo_state();
            // Force re-layout if orientation changed
            if data.orientation != self.data.orientation && self.format != SupportedFormat::Canvas {
                formats::apply_hierarchical_layout(&mut data);
            }
            self.has_layout_override = content.contains("pinstar_layout:");
            self.data = data;
            self.pending_source = Some(content);
            self.save()
        })();
        if let Err(error) = &result {
            self.save_failed = true;
            self.save_error = Some(format!("{error:#}"));
        }
        result
    }

    pub fn sync_to_raw_editor(&mut self) {
        if self.raw_editor.lines() != self.raw_editor_source.as_slice() {
            return;
        }
        if self.data == self.saved_data && self.pending_source.is_none() {
            let content = self.source.clone();
            self.set_raw_editor_content(&content);
        } else if let Ok(content) = formats::save_to_format(
            &self.data,
            self.pending_source.as_deref().unwrap_or(&self.source),
            self.format,
            self.has_layout_override,
        ) {
            self.set_raw_editor_content(&content);
        }
    }

    fn set_raw_editor_content(&mut self, content: &str) {
        self.raw_editor = TextArea::from(content.lines().map(String::from).collect::<Vec<_>>());
        self.raw_editor
            .set_cursor_line_style(ratatui::style::Style::default());
        self.raw_editor.set_wrap_mode(WrapMode::WordOrGlyph);
        self.raw_editor_source = self.raw_editor.lines().to_vec();
    }

    fn ensure_raw_applied(&mut self) -> Result<()> {
        if self.raw_editor.lines() != self.raw_editor_source.as_slice()
            && !self.pending_source.as_deref().is_some_and(|source| {
                self.raw_editor
                    .lines()
                    .iter()
                    .map(String::as_str)
                    .eq(source.split('\n'))
            })
        {
            let message =
                "Source edits pending; apply them with Ctrl+S in the source pane before saving";
            self.save_error = Some(message.into());
            anyhow::bail!(message);
        }
        Ok(())
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        if let Some((nx, ny)) = camera::pan_centered(
            self.viewport_x,
            self.viewport_y,
            dx / self.zoom,
            dy / self.zoom,
        ) {
            self.viewport_x = nx;
            self.viewport_y = ny;
        }
    }

    pub fn zoom_in(&mut self) {
        if let Some(z) = camera::zoom_step(self.zoom, 1.1, camera::ZoomDir::In, 0.0) {
            self.zoom = z;
        }
        self.last_zoom_at = Some(std::time::Instant::now());
    }

    pub fn zoom_out(&mut self) {
        if let Some(z) = camera::zoom_step(
            self.zoom,
            1.1,
            camera::ZoomDir::Out,
            camera::CANVAS_ZOOM_MIN,
        ) {
            self.zoom = z;
        }
        self.last_zoom_at = Some(std::time::Instant::now());
    }

    pub fn fit_to_view(&mut self, area: ratatui::layout::Rect) {
        if self.data.nodes.is_empty() {
            return;
        }

        let min_x = self
            .data
            .nodes
            .iter()
            .map(|n| n.pos().0)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let min_y = self
            .data
            .nodes
            .iter()
            .map(|n| n.pos().1)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_x = self
            .data
            .nodes
            .iter()
            .map(|n| n.pos().0 + n.size().0)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let max_y = self
            .data
            .nodes
            .iter()
            .map(|n| n.pos().1 + n.size().1)
            .reduce(f64::max)
            .unwrap_or(0.0);

        let cx = (min_x + max_x) / 2.0;
        let cy = (min_y + max_y) / 2.0;

        let padding = 100.0;
        let bbox_w = (max_x - min_x) + padding * 2.0;
        let bbox_h = (max_y - min_y) + padding * 2.0;

        let avail_w = area.width as f64;
        let avail_h = (area.height.saturating_sub(1)) as f64;

        let zoom_x = if bbox_w > 0.0 { avail_w / bbox_w } else { 1.0 };
        let zoom_y = if bbox_h > 0.0 { avail_h / bbox_h } else { 1.0 };
        let zoom = zoom_x.min(zoom_y).clamp(0.01, 10.0);

        self.viewport_x = cx;
        self.viewport_y = cy;
        self.zoom = zoom;
    }

    pub fn screen_to_canvas(&self, sx: u16, sy: u16, area: ratatui::layout::Rect) -> (f64, f64) {
        let cx = ((sx as f64 + 0.5) - (area.x as f64 + area.width as f64 / 2.0)) / self.zoom
            + self.viewport_x;
        let cy = ((sy as f64 + 0.5) - (area.y as f64 + area.height as f64 / 2.0)) / self.zoom
            + self.viewport_y;
        (camera::clamp_world(cx), camera::clamp_world(cy))
    }

    pub fn node_at(&self, x: f64, y: f64) -> Option<String> {
        let mut best_hit: Option<(String, f64, usize)> = None;

        for (idx, node) in self.data.nodes.iter().enumerate() {
            let (nx, ny) = node.pos();
            let (nw, nh) = node.size();
            let margin = 1.0 / self.zoom;
            let is_hit = match node {
                crate::data::CanvasNode::Group(_) => {
                    let title_height = (2.0 / self.zoom).min(nh);
                    x >= nx - margin
                        && x <= nx + nw + margin
                        && y >= ny - margin
                        && y <= ny + title_height
                }
                _ => {
                    x >= nx - margin
                        && x <= nx + nw + margin
                        && y >= ny - margin
                        && y <= ny + nh + margin
                }
            };
            if is_hit {
                let area = nw * nh;
                let should_replace = match &best_hit {
                    None => true,
                    Some((_, best_area, _)) if area < *best_area => true,
                    Some((_, best_area, best_idx))
                        if (area - *best_area).abs() < 0.0001 && idx > *best_idx =>
                    {
                        true
                    }
                    _ => false,
                };
                if should_replace {
                    best_hit = Some((node.id().to_string(), area, idx));
                }
            }
        }
        best_hit.map(|(id, _, _)| id)
    }

    pub fn select_node_at(&mut self, x: f64, y: f64) -> Option<String> {
        if let Some(id) = self.node_at(x, y) {
            self.selection.select_only(id.clone());
            self.selected_edge_id = None;
            Some(id)
        } else {
            self.selection.clear();
            self.selected_edge_id = None;
            None
        }
    }

    pub fn center_on_selected(&mut self) {
        if let Some(id) = &self.selection.primary
            && let Some(node) = self.data.nodes.iter().find(|n| n.id() == id)
        {
            let (nx, ny) = node.pos();
            let (nw, nh) = node.size();
            self.viewport_x = nx + nw / 2.0;
            self.viewport_y = ny + nh / 2.0;
        }
    }

    pub fn select_node_in_direction(&mut self, dx: f64, dy: f64) {
        let current_node = if let Some(id) = &self.selection.primary {
            self.data.nodes.iter().find(|n| n.id() == id)
        } else {
            None
        };

        let origin = if let Some(n) = current_node {
            let (nx, ny) = n.pos();
            let (nw, nh) = n.size();
            (nx + nw / 2.0, ny + nh / 2.0)
        } else {
            (self.viewport_x, self.viewport_y)
        };

        let mut ids: Vec<String> = Vec::new();
        let mut cands: Vec<(f64, f64)> = Vec::new();
        for node in &self.data.nodes {
            if let Some(id) = &self.selection.primary
                && node.id() == id
            {
                continue;
            }
            let (nx, ny) = node.pos();
            let (nw, nh) = node.size();
            ids.push(node.id().to_string());
            cands.push((nx + nw / 2.0, ny + nh / 2.0));
        }

        if let Some(i) =
            camera::nearest_in_dir(&cands, origin, (dx, dy), std::f64::consts::FRAC_PI_3)
        {
            self.selection.select_only(ids[i].clone());
        } else if self.selection.primary.is_none() && !self.data.nodes.is_empty() {
            self.selection
                .select_only(self.data.nodes[0].id().to_string());
        }
    }

    // ── editors & menus ────────────────────────────────────────────────────

    pub(crate) fn sync_floating_editor(&mut self) -> Result<()> {
        let Some(node_id) = self.selection.primary.clone() else {
            return Ok(());
        };
        let Some(editor) = &self.floating_editor else {
            return Ok(());
        };
        let Some(mut node) = self.data.node(&node_id).cloned() else {
            return Ok(());
        };
        let text = editor.lines().join("\n");
        if node.text() == text {
            return Ok(());
        }
        node.set_text(text);
        if self.floating_editor_undo_recorded {
            self.ensure_raw_applied()?;
            self.data.update_node(&node_id, node)?;
            self.save()
        } else {
            let expected = node.clone();
            let result = self.edit_data(|data| data.update_node(&node_id, node));
            self.floating_editor_undo_recorded = self.data.node(&node_id) == Some(&expected);
            result
        }
    }

    pub fn toggle_editor(&mut self) {
        if self.floating_editor.is_some() {
            let _ = self.sync_floating_editor();
            self.floating_editor = None;
        } else if let Some(node_id) = &self.selection.primary
            && let Some(node) = self.data.node(node_id)
        {
            let mut textarea =
                TextArea::from(node.text().lines().map(String::from).collect::<Vec<_>>());
            textarea.set_cursor_line_style(ratatui::style::Style::default());
            textarea.set_wrap_mode(WrapMode::WordOrGlyph);
            self.floating_editor_undo_recorded = false;
            self.floating_editor = Some(textarea);
        }
    }

    pub fn open_context_menu(&mut self, x: u16, y: u16, canvas_x: f64, canvas_y: f64) {
        let selected_node = self.selection.primary.is_some();
        let mut specs = menu_specs(
            PinstarMenuType::Canvas,
            selected_node,
            self.format,
            self.settings.enable_image_nodes,
        );
        if !selected_node && self.has_clipboard() {
            let mut spec = crate::menu::MenuItemSpec::new("Paste");
            if let Some(c) = crate::menu::menu_item_shortcut_char(PinstarMenuType::Canvas, "Paste")
            {
                spec = spec.shortcut(c);
            }
            specs.push(spec);
        }
        self.context_menu_pos = (canvas_x, canvas_y);
        self.context_menu = Some(PinstarContextMenu::new(
            x,
            y,
            specs,
            PinstarMenuType::Canvas,
        ));
    }

    pub fn open_editor_context_menu(&mut self, x: u16, y: u16) {
        let specs = menu_specs(
            PinstarMenuType::Editor,
            false,
            self.format,
            self.settings.enable_image_nodes,
        );
        self.context_menu = Some(PinstarContextMenu::new(
            x,
            y,
            specs,
            PinstarMenuType::Editor,
        ));
    }

    pub fn open_color_menu(&mut self, x: u16, y: u16, edge: bool) {
        let kind = if edge {
            PinstarMenuType::EdgeColorPicker
        } else {
            PinstarMenuType::ColorPicker
        };
        let specs = menu_specs(kind, false, self.format, self.settings.enable_image_nodes);
        self.context_menu = Some(PinstarContextMenu::new(x, y, specs, kind));
    }

    pub fn open_shape_menu(&mut self, x: u16, y: u16) {
        let specs = menu_specs(
            PinstarMenuType::ShapePicker,
            false,
            self.format,
            self.settings.enable_image_nodes,
        );
        self.context_menu = Some(PinstarContextMenu::new(
            x,
            y,
            specs,
            PinstarMenuType::ShapePicker,
        ));
    }

    pub fn open_orientation_menu(&mut self, x: u16, y: u16) {
        let specs = menu_specs(
            PinstarMenuType::OrientationPicker,
            false,
            self.format,
            self.settings.enable_image_nodes,
        );
        self.context_menu = Some(PinstarContextMenu::new(
            x,
            y,
            specs,
            PinstarMenuType::OrientationPicker,
        ));
    }

    /// Open the rename popup seeded from the selected node.
    /// `Title` mode renames the node title (clin); `Id` mode renames the node
    /// id and rewires edges (standalone bin).
    pub fn open_rename_popup(&mut self, mode: RenameMode) {
        let Some(id) = self.selection.primary.clone() else {
            return;
        };
        let mut textarea = match mode {
            RenameMode::Title => {
                let current_title = self
                    .data
                    .nodes
                    .iter()
                    .find(|n| n.id() == id)
                    .and_then(|n| n.title())
                    .unwrap_or("")
                    .to_string();
                TextArea::from(vec![current_title])
            }
            RenameMode::Id => TextArea::from(vec![id]),
        };
        textarea.set_cursor_line_style(ratatui::style::Style::default());
        let title = match mode {
            RenameMode::Title => " Rename Node - Enter to confirm, Esc to cancel ",
            RenameMode::Id => " Rename Node (ID) - Enter to confirm, Esc to cancel ",
        };
        textarea.set_block(
            ratatui::widgets::Block::default()
                .borders(ratatui::widgets::Borders::ALL)
                .title(title),
        );
        self.rename_popup = Some(textarea);
    }

    pub fn rename_node_title(&mut self, new_title: String) {
        if let Some(node_id) = self.selection.primary.clone() {
            let trimmed = new_title.trim();
            let title = (!trimmed.is_empty()).then(|| trimmed.to_string());
            let _ = self.edit_data(|data| {
                if let Some(mut node) = data.node(&node_id).cloned() {
                    node.set_title(title);
                    data.update_node(&node_id, node)?;
                }
                Ok(())
            });
        }
    }

    pub fn rename_node_id(&mut self, new_id: String) {
        let Some(old_id) = self.selection.primary.clone() else {
            return;
        };
        if old_id == new_id || self.data.node(&old_id).is_none() {
            return;
        }
        if self.ensure_raw_applied().is_err() {
            return;
        }
        let final_id = if new_id.is_empty() {
            format!("node_{}", uuid::Uuid::new_v4().simple())
        } else {
            new_id
        };
        if self.data.nodes.iter().any(|node| node.id() == final_id)
            || !formats::valid_node_id(&final_id, self.format)
        {
            self.save_error =
                Some("Node ID must be unique and valid for this diagram format".into());
            return;
        }
        let mut pending_source = self.pending_source.clone();
        if self.format == SupportedFormat::Canvas {
            let renamed_source = (|| -> Result<String> {
                let mut source: serde_json::Value =
                    serde_json::from_str(self.pending_source.as_deref().unwrap_or(&self.source))?;
                for node in source["nodes"].as_array_mut().into_iter().flatten() {
                    if node["id"].as_str() == Some(&old_id) {
                        node["id"] = final_id.clone().into();
                    }
                }
                Ok(serde_json::to_string(&source)?)
            })();
            match renamed_source {
                Ok(source) => pending_source = Some(source),
                Err(error) => {
                    self.save_error = Some(error.to_string());
                    return;
                }
            }
        }

        self.record_undo_state();
        self.pending_source = pending_source;
        for node in &mut self.data.nodes {
            match node {
                crate::data::CanvasNode::Text(n) if n.id == old_id => n.id = final_id.clone(),
                crate::data::CanvasNode::File(n) if n.id == old_id => n.id = final_id.clone(),
                crate::data::CanvasNode::Link(n) if n.id == old_id => n.id = final_id.clone(),
                crate::data::CanvasNode::Group(n) if n.id == old_id => n.id = final_id.clone(),
                _ => {}
            }
        }

        for edge in &mut self.data.edges {
            if edge.from_node == old_id {
                edge.from_node = final_id.clone();
            }
            if edge.to_node == old_id {
                edge.to_node = final_id.clone();
            }
        }

        self.selection.select_only(final_id);
        let _ = self.save();
    }

    // ── node mutations ─────────────────────────────────────────────────────

    pub fn start_resize(&mut self) {
        let id = self.selection.primary.clone();
        if let Some(id) = id {
            self.record_undo_state();
            self.resizing_node_id = Some(id.clone());
            self.context_menu = None;
        }
    }

    pub fn start_delete_connection(&mut self) {
        if let Some(id) = &self.selection.primary {
            self.deleting_connection_source_id = Some(id.clone());
            self.context_menu = None;
        }
    }

    pub fn delete_node_connections(&mut self) {
        let ids = self.selection.all();
        let _ = self.edit_data(|data| {
            let edges: Vec<_> = data
                .edges
                .iter()
                .filter(|edge| ids.contains(&edge.from_node) || ids.contains(&edge.to_node))
                .map(|edge| edge.id.clone())
                .collect();
            for id in edges {
                data.delete_edge(&id)?;
            }
            Ok(())
        });
    }

    pub fn set_node_color(&mut self, color: Option<String>) {
        let ids = self.selection.all();
        if ids.is_empty() {
            return;
        }
        let _ = self.edit_data(|data| {
            for node in &mut data.nodes {
                if ids.contains(node.id()) {
                    match node {
                        crate::data::CanvasNode::Text(n) => n.color = color.clone(),
                        crate::data::CanvasNode::File(n) => n.color = color.clone(),
                        crate::data::CanvasNode::Link(n) => n.color = color.clone(),
                        crate::data::CanvasNode::Group(n) => n.color = color.clone(),
                    }
                }
            }
            Ok(())
        });
    }

    pub fn set_node_shape(&mut self, shape: crate::data::NodeShape) {
        let ids = self.selection.all();
        if ids.is_empty() {
            return;
        }
        let _ = self.edit_data(|data| {
            for node in &mut data.nodes {
                if ids.contains(node.id())
                    && let crate::data::CanvasNode::Text(n) = node
                {
                    n.shape = shape;
                }
            }
            Ok(())
        });
    }

    pub fn set_orientation(&mut self, orientation: crate::data::DiagramOrientation) {
        let _ = self.edit_data(|data| {
            data.orientation = orientation;
            Ok(())
        });
    }

    pub fn cycle_orientation(&mut self) {
        self.record_undo_state();
        self.data.orientation = match self.data.orientation {
            crate::data::DiagramOrientation::TopDown => crate::data::DiagramOrientation::LeftRight,
            crate::data::DiagramOrientation::LeftRight => {
                crate::data::DiagramOrientation::RightLeft
            }
            crate::data::DiagramOrientation::RightLeft => crate::data::DiagramOrientation::DownTop,
            crate::data::DiagramOrientation::DownTop => crate::data::DiagramOrientation::TopDown,
        };
        formats::apply_hierarchical_layout(&mut self.data);
        self.has_layout_override = false;
        let _ = self.save();
    }

    pub fn has_clipboard(&self) -> bool {
        self.clipboard
            .as_ref()
            .is_some_and(|clip| !clip.nodes.is_empty())
    }

    fn snapshot_selected_elements(&self) -> Option<CanvasClipboard> {
        let ids = self.selection.all();
        if ids.is_empty() {
            return None;
        }
        let nodes: Vec<_> = self
            .data
            .nodes
            .iter()
            .filter(|node| ids.contains(node.id()))
            .cloned()
            .collect();
        if nodes.is_empty() {
            return None;
        }
        let edges: Vec<_> = self
            .data
            .edges
            .iter()
            .filter(|edge| ids.contains(&edge.from_node) && ids.contains(&edge.to_node))
            .cloned()
            .collect();
        let primary_id = self
            .selection
            .primary
            .as_ref()
            .filter(|id| ids.contains(*id))
            .cloned();
        Some(CanvasClipboard {
            nodes,
            edges,
            primary_id,
            paste_count: 0,
        })
    }

    fn insert_cloned_elements(
        &mut self,
        nodes: &[crate::data::CanvasNode],
        edges: &[crate::data::CanvasEdge],
        primary_id: Option<&str>,
        dx: f64,
        dy: f64,
    ) -> bool {
        if nodes.is_empty() {
            return false;
        }
        let mut id_map = std::collections::HashMap::new();
        let mut new_ids = Vec::with_capacity(nodes.len());
        let _ = self.edit_data(|data| {
            let mut used_node_ids: std::collections::HashSet<String> =
                data.nodes.iter().map(|n| n.id().to_string()).collect();
            let mut used_edge_ids: std::collections::HashSet<String> =
                data.edges.iter().map(|e| e.id.clone()).collect();
            let mut group_insert_idx = data
                .nodes
                .iter()
                .take_while(|n| matches!(n, crate::data::CanvasNode::Group(_)))
                .count();

            for node in nodes {
                let is_group = matches!(node, crate::data::CanvasNode::Group(_));
                let new_id = unique_node_id(&mut used_node_ids, is_group);
                let (x, y) = node.pos();
                let mut cloned = node.clone();
                cloned.set_id(new_id.clone());
                cloned.set_pos(camera::clamp_world(x + dx), camera::clamp_world(y + dy));
                id_map.insert(node.id().to_string(), new_id.clone());
                new_ids.push(new_id);
                if is_group {
                    data.nodes.insert(group_insert_idx, cloned);
                    group_insert_idx += 1;
                } else {
                    data.nodes.push(cloned);
                }
            }

            for edge in edges {
                if let (Some(from_node), Some(to_node)) =
                    (id_map.get(&edge.from_node), id_map.get(&edge.to_node))
                {
                    let mut cloned = edge.clone();
                    cloned.id = unique_edge_id(&mut used_edge_ids);
                    cloned.from_node = from_node.clone();
                    cloned.to_node = to_node.clone();
                    data.edges.push(cloned);
                }
            }

            Ok(())
        });

        let Some(first_id) = new_ids.first() else {
            return false;
        };
        if self.data.node(first_id).is_none() {
            return false;
        }

        let new_primary = primary_id
            .and_then(|id| id_map.get(id))
            .cloned()
            .or_else(|| new_ids.first().cloned());
        let mut extra: std::collections::HashSet<String> = new_ids.into_iter().collect();
        if let Some(primary) = &new_primary {
            extra.remove(primary);
        }
        self.selection.replace_set(extra, new_primary);
        self.selected_edge_id = None;
        true
    }

    /// Copy the current node selection (and internal edges) into the canvas clipboard.
    pub fn copy_selected_nodes(&mut self) -> bool {
        let Some(clip) = self.snapshot_selected_elements() else {
            return false;
        };
        self.clipboard = Some(clip);
        true
    }

    /// Paste copied elements with a cascading offset from their copied position.
    pub fn paste_nodes(&mut self) -> bool {
        let Some(clip) = self.clipboard.clone() else {
            return false;
        };
        if clip.nodes.is_empty() {
            return false;
        }
        let step = (clip.paste_count + 1) as f64;
        let inserted = self.insert_cloned_elements(
            &clip.nodes,
            &clip.edges,
            clip.primary_id.as_deref(),
            DUPLICATE_OFFSET_X * step,
            DUPLICATE_OFFSET_Y * step,
        );
        if inserted && let Some(clipboard) = &mut self.clipboard {
            clipboard.paste_count += 1;
        }
        inserted
    }

    /// Paste copied elements so their bounding-box top-left lands at `(x, y)`.
    pub fn paste_nodes_at(&mut self, x: f64, y: f64) -> bool {
        let Some(clip) = self.clipboard.clone() else {
            return false;
        };
        if clip.nodes.is_empty() {
            return false;
        }
        let min_x = clip
            .nodes
            .iter()
            .map(|n| n.pos().0)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let min_y = clip
            .nodes
            .iter()
            .map(|n| n.pos().1)
            .reduce(f64::min)
            .unwrap_or(0.0);
        self.insert_cloned_elements(
            &clip.nodes,
            &clip.edges,
            clip.primary_id.as_deref(),
            x - min_x,
            y - min_y,
        )
    }

    /// Duplicate the current node selection in-place with an offset without touching the clipboard.
    pub fn duplicate_selected_nodes(&mut self) -> bool {
        let Some(snapshot) = self.snapshot_selected_elements() else {
            return false;
        };
        self.insert_cloned_elements(
            &snapshot.nodes,
            &snapshot.edges,
            snapshot.primary_id.as_deref(),
            DUPLICATE_OFFSET_X,
            DUPLICATE_OFFSET_Y,
        )
    }

    pub fn add_text_node(&mut self, x: f64, y: f64) {
        let id = format!("node_{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let _ = self.edit_data(|data| {
            data.add_node(crate::data::CanvasNode::Text(crate::data::TextNode {
                id: id.clone(),
                x,
                y,
                width: 200.0,
                height: 100.0,
                text: "".to_string(),
                title: None,
                color: None,
                shape: Default::default(),
            }))
        });
        if self.data.node(&id).is_none() {
            return;
        }
        self.selection.select_only(id.clone());
        self.resizing_node_id = Some(id);
    }

    pub fn add_group(&mut self, x: f64, y: f64) {
        let id = format!("group_{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let _ = self.edit_data(|data| {
            data.add_node(crate::data::CanvasNode::Group(crate::data::GroupNode {
                id: id.clone(),
                x,
                y,
                width: 400.0,
                height: 300.0,
                label: Some("New Group".to_string()),
                color: None,
            }))?;
            let group = data.nodes.pop().expect("group just added");
            data.nodes.insert(0, group);
            Ok(())
        });
        if self.data.node(&id).is_none() {
            return;
        }
        self.selection.select_only(id.clone());
        self.resizing_node_id = Some(id);
    }

    /// Add an image file node at the given position. The host has already
    /// resolved the file path via its picker dialog.
    pub fn add_image_node_with(&mut self, path: PathBuf, x: f64, y: f64) {
        let id = format!("node_{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let _ = self.edit_data(|data| {
            data.add_node(crate::data::CanvasNode::File(crate::data::FileNode {
                id: id.clone(),
                x,
                y,
                width: 300.0,
                height: 200.0,
                file: path.to_string_lossy().into_owned(),
                subpath: None,
                title: None,
                color: None,
            }))
        });
        if self.data.node(&id).is_none() {
            return;
        }
        self.selection.select_only(id.clone());
    }

    pub fn start_connection(&mut self) {
        if let Some(id) = &self.selection.primary {
            self.connection_source_id = Some(id.clone());
            self.context_menu = None;
        }
    }

    pub fn finish_connection(&mut self, target_id: &str) {
        if let Some(source_id) = self.connection_source_id.take()
            && source_id != target_id
        {
            let _ = self.edit_data(|data| {
                if !data
                    .edges
                    .iter()
                    .any(|edge| edge.from_node == source_id && edge.to_node == target_id)
                {
                    data.add_edge(crate::data::CanvasEdge {
                        id: format!("edge_{source_id}_{target_id}"),
                        from_node: source_id,
                        from_side: Some("right".to_string()),
                        to_node: target_id.to_string(),
                        to_side: Some("left".to_string()),
                        label: None,
                        color: None,
                        style: crate::data::EdgeStyle::Solid,
                    })?;
                }
                Ok(())
            });
        }
    }

    pub fn finish_delete_connection(&mut self, target_id: &str) {
        if let Some(source_id) = self.deleting_connection_source_id.take()
            && source_id != target_id
        {
            let _ = self.edit_data(|data| {
                let edges: Vec<_> = data
                    .edges
                    .iter()
                    .filter(|edge| {
                        (edge.from_node == source_id && edge.to_node == target_id)
                            || (edge.from_node == target_id && edge.to_node == source_id)
                    })
                    .map(|edge| edge.id.clone())
                    .collect();
                for id in edges {
                    data.delete_edge(&id)?;
                }
                Ok(())
            });
        }
    }

    pub fn resize_selected_node(&mut self, dw: f64, dh: f64) {
        if (dw.abs() > 0.001 || dh.abs() > 0.001) && self.resizing_node_id.is_some() {
            self.has_layout_override = true;
        }
        if let Some(id) = &self.resizing_node_id {
            for node in &mut self.data.nodes {
                if node.id() == id {
                    match node {
                        crate::data::CanvasNode::Text(n) => {
                            n.width = (n.width + dw).max(10.0);
                            n.height = (n.height + dh).max(10.0);
                        }
                        crate::data::CanvasNode::File(n) => {
                            n.width = (n.width + dw).max(10.0);
                            n.height = (n.height + dh).max(10.0);
                        }
                        crate::data::CanvasNode::Link(n) => {
                            n.width = (n.width + dw).max(10.0);
                            n.height = (n.height + dh).max(10.0);
                        }
                        crate::data::CanvasNode::Group(n) => {
                            n.width = (n.width + dw).max(10.0);
                            n.height = (n.height + dh).max(10.0);
                        }
                    }
                    break;
                }
            }
        }
    }

    pub fn capture_drag_nodes(&mut self) {
        self.drag_captured_nodes.clear();
        if let Some(id) = &self.selection.primary {
            let mut group_bounds = None;
            for node in &self.data.nodes {
                if node.id() == id {
                    if let crate::data::CanvasNode::Group(n) = node {
                        group_bounds = Some((n.x, n.y, n.width, n.height));
                    }
                    break;
                }
            }

            if let Some((gx, gy, gw, gh)) = group_bounds {
                for node in &self.data.nodes {
                    let nid = node.id();
                    if nid != id {
                        let (nx, ny) = node.pos();
                        let (nw, nh) = node.size();
                        if nx >= gx && ny >= gy && (nx + nw) <= (gx + gw) && (ny + nh) <= (gy + gh)
                        {
                            self.drag_captured_nodes.insert(nid.to_string());
                        }
                    }
                }
            }
            // Also capture multi-selected nodes
            for nid in &self.selection.extra {
                self.drag_captured_nodes.insert(nid.clone());
            }
        } else {
            // When no primary node but multi-selected nodes exist, capture all of them
            for nid in &self.selection.extra {
                self.drag_captured_nodes.insert(nid.clone());
            }
        }
    }

    pub fn capture_group_children(&mut self) {
        self.drag_group_children.clear();
        let mut group_bounds = Vec::new();

        if let Some(id) = &self.selection.primary
            && let Some(crate::data::CanvasNode::Group(n)) =
                self.data.nodes.iter().find(|n| n.id() == id)
        {
            group_bounds.push((n.x, n.y, n.width, n.height));
        }
        for id in &self.drag_captured_nodes {
            if let Some(crate::data::CanvasNode::Group(n)) =
                self.data.nodes.iter().find(|n| n.id() == id)
            {
                group_bounds.push((n.x, n.y, n.width, n.height));
            }
        }

        let mut to_capture = Vec::new();
        for (gx, gy, gw, gh) in group_bounds {
            for node in &self.data.nodes {
                let nid = node.id();
                if self.selection.primary.as_ref().is_none_or(|id| id != nid)
                    && !self.drag_captured_nodes.contains(nid)
                {
                    let (nx, ny) = node.pos();
                    let (nw, nh) = node.size();
                    if nx >= gx && ny >= gy && (nx + nw) <= (gx + gw) && (ny + nh) <= (gy + gh) {
                        to_capture.push(nid.to_string());
                    }
                }
            }
        }

        for id in to_capture {
            self.drag_group_children.insert(id);
        }
    }

    pub fn move_selected_node(&mut self, dx: f64, dy: f64) {
        let has_selection =
            self.selection.primary.is_some() || !self.drag_captured_nodes.is_empty();
        if (dx.abs() > 0.001 || dy.abs() > 0.001) && has_selection {
            self.has_layout_override = true;
        }
        if has_selection {
            let mut to_move = std::collections::HashSet::new();
            if let Some(id) = &self.selection.primary {
                to_move.insert(id.clone());
            }
            for id in &self.drag_captured_nodes {
                to_move.insert(id.clone());
            }
            for id in &self.drag_group_children {
                to_move.insert(id.clone());
            }

            for node in &mut self.data.nodes {
                let nid = node.id();
                if to_move.contains(nid) {
                    match node {
                        crate::data::CanvasNode::Text(n) => {
                            n.x += dx;
                            n.y += dy;
                        }
                        crate::data::CanvasNode::File(n) => {
                            n.x += dx;
                            n.y += dy;
                        }
                        crate::data::CanvasNode::Link(n) => {
                            n.x += dx;
                            n.y += dy;
                        }
                        crate::data::CanvasNode::Group(n) => {
                            n.x += dx;
                            n.y += dy;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_edits_record_one_undo_and_noops_or_failed_edits_record_none() {
        let (_dir, mut state) = canvas_with(vec![text_node("a", 1.0, 1.0)], vec![]);
        state.selection.select_only("a".into());
        state.rename_node_title("Title".into());
        assert_eq!(state.undo_stack.len(), 1);
        state.rename_node_title(" Title ".into());
        state.set_node_color(None);
        state.set_node_shape(Default::default());
        state.set_orientation(Default::default());
        state.delete_node_connections();
        state.toggle_editor();
        state.toggle_editor();
        state.sync_from_raw_editor().unwrap();
        assert_eq!(state.undo_stack.len(), 1);
        let before = state.data.clone();
        assert!(
            state
                .edit_data(|data| {
                    data.nodes.clear();
                    anyhow::bail!("failed edit")
                })
                .is_err()
        );
        assert!(
            state
                .edit_data(|data| {
                    data.nodes.push(data.nodes[0].clone());
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(state.data, before);
        assert_eq!(state.undo_stack.len(), 1);
        state.undo().unwrap();
        assert_eq!(state.data.nodes[0].title(), None);
        state.set_node_color(None);
        assert_eq!(state.redo_stack.len(), 1);
        state.redo().unwrap();
        assert_eq!(state.data.nodes[0].title(), Some("Title"));
    }

    #[test]
    fn semantic_publication_failure_retains_draft_and_undo_for_retry() {
        let (_dir, mut state) = canvas_with(vec![text_node("a", 1.0, 1.0)], vec![]);
        let original = std::fs::read_to_string(&state.path).unwrap();
        state.set_save_handler(|_, _, _| anyhow::bail!("publication failed"));
        let result = state.edit_data(|data| {
            let mut node = data.node("a").unwrap().clone();
            node.set_text("draft".into());
            data.update_node("a", node)
        });
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("publication failed")
        );
        assert!(state.last_save_failed());
        assert!(state.has_unsaved_changes());
        assert_eq!(state.data.node("a").unwrap().text(), "draft");
        assert_eq!(state.undo_stack.len(), 1);
        assert_eq!(std::fs::read_to_string(&state.path).unwrap(), original);
        state.set_save_handler(|path, _, after| crate::atomic_write(path, after));
        state.save().unwrap();
        assert!(!state.has_unsaved_changes());
        state.undo().unwrap();
        assert_eq!(state.data.node("a").unwrap().text(), "");
    }

    #[test]
    fn semantic_save_and_undo_preserve_all_native_extension_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.canvas");
        let original = serde_json::json!({
            "rootExtension": {"nested": [1,2,3]},
            "nodes": [
                {"type":"text","id":"a","x":0,"y":0,"width":10,"height":20,"text":"a","color":"1","extension":{"a":1}},
                {"type":"file","id":"b","x":1,"y":1,"width":10,"height":20,"file":"image.png","extension":false},
                {"type":"link","id":"c","x":1,"y":1,"width":10,"height":20,"url":"https://example.com","extension":[2]},
                {"type":"group","id":"d","x":1,"y":1,"width":10,"height":20,"extension":"group"}
            ],
            "edges": [{"id":"e","fromNode":"a","toNode":"b","fromEnd":"none","toEnd":"arrow","extension":{"edge":true}}]
        });
        std::fs::write(&path, serde_json::to_string(&original).unwrap()).unwrap();
        let mut state = PinstarState::load(&path).unwrap();
        state
            .edit_data(|data| {
                for node in &mut data.nodes {
                    node.set_text("changed".into());
                }
                data.edges[0].label = Some("edge changed".into());
                Ok(())
            })
            .unwrap();
        for undo in [false, true] {
            if undo {
                state.undo().unwrap();
            }
            let saved: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(saved["rootExtension"], original["rootExtension"]);
            for index in 0..4 {
                assert_eq!(
                    saved["nodes"][index]["extension"],
                    original["nodes"][index]["extension"]
                );
            }
            for field in ["extension", "fromEnd", "toEnd"] {
                assert_eq!(saved["edges"][0][field], original["edges"][0][field]);
            }
            assert_eq!(saved["nodes"][0]["color"], "1");
        }
    }

    #[test]
    fn canvas_save_validates_direct_model_changes_without_writing_invalid_data() {
        let (_dir, mut state) = canvas_with(vec![text_node("a", 1.0, 1.0)], vec![]);
        let original = std::fs::read_to_string(&state.path).unwrap();
        if let crate::data::CanvasNode::Text(node) = &mut state.data.nodes[0] {
            node.height = f64::NAN;
        }
        assert!(state.save().is_err());
        assert!(state.has_unsaved_changes());
        assert_eq!(std::fs::read_to_string(&state.path).unwrap(), original);
        assert!(
            formats::save_to_format(&state.data, &original, SupportedFormat::Canvas, false)
                .is_err()
        );
    }

    #[test]
    fn raw_source_preserves_formats_prose_and_unsaved_drafts() {
        let dir = tempfile::tempdir().unwrap();
        for (extension, original) in [
            ("dot", "digraph G {\nA -> B;\n}\n"),
            ("md", "# Old\n```mermaid\ngraph TD\nA --> B\n```\n"),
            ("puml", "@startuml\nA --> B\n@enduml\n"),
        ] {
            let path = dir.path().join(format!("diagram.{extension}"));
            std::fs::write(&path, original).unwrap();
            let mut state = PinstarState::load(&path).unwrap();
            state.sync_to_raw_editor();
            assert!(!state.raw_editor.lines().join("\n").starts_with('{'));
            let edited = original.replace("# Old", "# New");
            state.raw_editor.select_all();
            state.raw_editor.insert_str(&edited);
            state.sync_to_raw_editor();
            assert_eq!(state.raw_editor.lines().join("\n"), edited);
            state.sync_from_raw_editor().unwrap();
            assert_eq!(state.data.edges.len(), 1);
            if extension == "md" {
                assert!(std::fs::read_to_string(&path).unwrap().starts_with("# New"));
            }
        }
    }

    #[test]
    fn raw_sync_propagates_save_failure_and_keeps_draft() {
        let (_dir, mut state) = canvas_with(vec![], vec![]);
        state.set_save_handler(|_, _, _| anyhow::bail!("disk full"));
        state.raw_editor.select_all();
        state
            .raw_editor
            .insert_str(r#"{"nodes":[],"edges":[],"custom":"draft"}"#);
        assert!(
            state
                .sync_from_raw_editor()
                .unwrap_err()
                .to_string()
                .contains("disk full")
        );
        assert!(state.has_unsaved_changes());
        assert!(state.raw_editor.lines().join("\n").contains("draft"));
        state.raw_editor.insert_str(" invalid new edit");
        state.set_save_handler(|path, _, after| crate::atomic_write(path, after));
        assert!(
            state
                .save()
                .unwrap_err()
                .to_string()
                .contains("Source edits pending")
        );
        assert!(
            state
                .raw_editor
                .lines()
                .join("\n")
                .contains("invalid new edit")
        );
        assert!(
            !std::fs::read_to_string(&state.path)
                .unwrap()
                .contains("draft")
        );
    }

    #[test]
    fn concurrent_writer_lock_retains_pending_changes_until_retry() {
        let (_dir, mut state) = canvas_with(vec![], vec![]);
        let lock = std::fs::File::open(&state.path).unwrap();
        lock.lock().unwrap();
        state.add_text_node(0.0, 0.0);
        assert!(state.last_save_failed());
        assert!(state.has_unsaved_changes());
        drop(lock);
        assert_eq!(PinstarState::load(&state.path).unwrap().data.nodes.len(), 0);
        state.save().unwrap();
        assert_eq!(PinstarState::load(&state.path).unwrap().data.nodes.len(), 1);
    }

    #[test]
    fn rename_rejects_duplicates_and_invalid_flowchart_ids() {
        let (_dir, mut state) = canvas_with(
            vec![text_node("a", 1.0, 1.0), text_node("b", 200.0, 1.0)],
            vec![],
        );
        state.selection.select_only("a".into());
        state.rename_node_id("b".into());
        assert_eq!(state.data.nodes[0].id(), "a");
        assert!(state.take_save_error().is_some());
        state.format = SupportedFormat::Dot;
        state.rename_node_id("invalid ID".into());
        assert_eq!(state.data.nodes[0].id(), "a");
        state.rename_node_id("GRAPH".into());
        assert_eq!(state.data.nodes[0].id(), "a");
    }

    #[test]
    fn unchanged_save_keeps_original_bytes_and_conflicts_retain_edits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diagram.canvas");
        let original = "{ \"nodes\": [], \"edges\": [], \"custom\": 42 }\n";
        std::fs::write(&path, original).unwrap();
        let mut state = PinstarState::load(&path).unwrap();
        state.save().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        assert!(!state.has_unsaved_changes());
        std::fs::write(&path, "external edit").unwrap();
        state.add_text_node(20.0, 20.0);
        assert!(state.last_save_failed());
        assert!(state.has_unsaved_changes());
        assert_eq!(state.data.nodes.len(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "external edit");
    }

    #[test]
    fn saves_keep_unmodeled_canvas_fields_without_restoring_deleted_items() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diagram.canvas");
        let original = r#"{"custom":42,"nodes":[{"type":"text","id":"a","x":1,"y":1,"width":100,"height":50,"text":"hello","title":"remove","custom":true}],"edges":[{"id":"e","fromNode":"a","toNode":"a","fromEnd":"none","toEnd":"none","title":"edge metadata"}]}"#;
        std::fs::write(&path, original).unwrap();
        let mut state = PinstarState::load(&path).unwrap();
        state.data.nodes[0].set_text("changed".into());
        state.data.nodes[0].set_title(None);
        state.save().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["custom"], 42);
        assert_eq!(saved["nodes"][0]["custom"], true);
        assert!(saved["nodes"][0].get("title").is_none());
        assert_eq!(saved["edges"][0]["toEnd"], "none");
        assert_eq!(saved["edges"][0]["title"], "edge metadata");
        state.selection.select_only("a".into());
        state.rename_node_id("renamed".into());
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["nodes"][0]["id"], "renamed");
        assert_eq!(saved["nodes"][0]["custom"], true);
        state.undo().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["nodes"][0]["id"], "a");
        assert_eq!(saved["nodes"][0]["custom"], true);
        state.redo().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["nodes"][0]["id"], "renamed");
        assert_eq!(saved["nodes"][0]["custom"], true);
        state.record_undo_state();
        state.data.edges.clear();
        state.save().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["edges"], serde_json::json!([]));
        state.undo().unwrap();
        state.selection.select_only("renamed".into());
        state.delete_selected_node();
        state.undo().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["nodes"][0]["custom"], true);
        assert_eq!(saved["edges"][0]["toEnd"], "none");
        assert_eq!(saved["edges"][0]["title"], "edge metadata");
    }

    #[test]
    fn host_saves_validate_original_source_and_reload_resets_it() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("host.canvas");
        let original = "{\"nodes\":[],\"edges\":[]}";
        std::fs::write(&path, original).unwrap();
        let mut state = PinstarState::load(&path).unwrap();
        state.set_save_handler(move |target, before, after| {
            anyhow::ensure!(
                std::fs::read_to_string(target)? == before,
                "external change"
            );
            crate::atomic_write(target, after)
        });
        state.data.orientation = crate::data::DiagramOrientation::LeftRight;
        state.save().unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, original).unwrap();
        assert!(
            state
                .save()
                .unwrap_err()
                .to_string()
                .contains("external change")
        );
        assert!(state.take_save_error().unwrap().contains("external change"));
        assert!(state.take_save_error().is_none());
        assert!(state.last_save_failed());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        std::fs::write(&path, saved).unwrap();
        state.save().unwrap();
        assert!(!state.last_save_failed());
        std::fs::write(&path, original).unwrap();
        state.reload().unwrap();
        state.save().unwrap();
    }

    fn canvas_with(
        nodes: Vec<crate::data::CanvasNode>,
        edges: Vec<crate::data::CanvasEdge>,
    ) -> (tempfile::TempDir, PinstarState) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.canvas");
        let data = CanvasData {
            nodes,
            edges,
            orientation: Default::default(),
        };
        std::fs::write(&path, serde_json::to_string(&data).unwrap()).unwrap();
        let state = PinstarState::load(&path).unwrap();
        (dir, state)
    }

    fn text_node(id: &str, x: f64, y: f64) -> crate::data::CanvasNode {
        crate::data::CanvasNode::Text(crate::data::TextNode {
            id: id.into(),
            x,
            y,
            width: 100.0,
            height: 50.0,
            text: "".into(),
            title: None,
            color: None,
            shape: Default::default(),
        })
    }

    #[test]
    fn canvas_context_menu_remains_available() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("canvas.json");
        std::fs::write(&path, r#"{"nodes":[],"edges":[]}"#).unwrap();
        let mut state = PinstarState::load(&path).unwrap();

        state.open_context_menu(4, 5, 0.0, 0.0);

        let menu = state.context_menu.expect("menu open");
        assert_eq!(menu.menu_type, PinstarMenuType::Canvas);
    }

    #[test]
    fn connection_flow_and_delete_both_ways() {
        let (_dir, mut s) = canvas_with(
            vec![text_node("a", 0.0, 0.0), text_node("b", 200.0, 0.0)],
            vec![],
        );
        s.selection.select_only("a".into());
        s.start_connection();
        s.select_node_in_direction(1.0, 0.0);
        assert_eq!(s.selection.primary.as_deref(), Some("b"));
        s.finish_connection("b");
        assert_eq!(s.data.edges.len(), 1);
        assert_eq!(s.undo_stack.len(), 1);
        s.connection_source_id = Some("a".into());
        s.finish_connection("b");
        assert_eq!(s.undo_stack.len(), 1);
        // delete both ways: source=b, target=a should remove a->b
        s.selection.select_only("b".into());
        s.start_delete_connection();
        s.finish_delete_connection("a");
        assert_eq!(s.data.edges.len(), 0);
    }

    #[test]
    fn edge_overlay_lists_and_selects_connected_edges() {
        let edges = vec![
            crate::data::CanvasEdge {
                id: "e1".into(),
                from_node: "a".into(),
                from_side: None,
                to_node: "b".into(),
                to_side: None,
                label: None,
                color: None,
                style: crate::data::EdgeStyle::Solid,
            },
            crate::data::CanvasEdge {
                id: "e2".into(),
                from_node: "a".into(),
                from_side: None,
                to_node: "c".into(),
                to_side: None,
                label: None,
                color: None,
                style: crate::data::EdgeStyle::Solid,
            },
        ];
        let (_dir, mut s) = canvas_with(
            vec![
                text_node("a", 0.0, 0.0),
                text_node("b", 200.0, 0.0),
                text_node("c", 0.0, 200.0),
            ],
            edges,
        );
        s.selection.select_only("a".into());
        let edges = s.selected_node_edges();
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0].id, "e1");
        assert_eq!(edges[1].id, "e2");
        assert_eq!(s.select_edge_of_selected_node(2).as_deref(), Some("e2"));
        assert_eq!(s.selected_edge_id.as_deref(), Some("e2"));
        assert_eq!(s.selection.primary, None);
        // out of range -> None
        s.selection.select_only("a".into());
        assert_eq!(s.select_edge_of_selected_node(3), None);
    }

    #[test]
    fn rename_title_and_id_modes() {
        let (_dir, mut s) = canvas_with(vec![text_node("a", 0.0, 0.0)], vec![]);
        s.selection.select_only("a".into());
        s.rename_node_title("My Title".into());
        assert_eq!(s.data.nodes[0].title(), Some("My Title"));
        assert_eq!(s.data.nodes[0].id(), "a");

        s.selection.select_only("a".into());
        s.rename_node_id("renamed".into());
        assert_eq!(s.data.nodes[0].id(), "renamed");
        assert_eq!(s.selection.primary.as_deref(), Some("renamed"));
    }

    #[test]
    fn undo_restores_and_prunes_selection() {
        let (_dir, mut s) = canvas_with(vec![text_node("a", 0.0, 0.0)], vec![]);
        s.selection.select_only("a".into());
        s.delete_selected_node();
        assert!(s.data.nodes.is_empty());
        assert!(s.selection.primary.is_none());
        s.undo().unwrap();
        assert_eq!(s.data.nodes.len(), 1);
    }

    #[test]
    fn screen_to_canvas_center_offset_and_clamp() {
        let (_dir, mut s) = canvas_with(vec![], vec![]);
        s.zoom = 1.0;
        let area = ratatui::layout::Rect::new(0, 0, 100, 50);
        let (cx, cy) = s.screen_to_canvas(50, 25, area);
        // Center of the middle cell maps to the viewport center.
        assert!((cx - 0.5).abs() < 1e-9);
        assert!((cy - 0.5).abs() < 1e-9);
    }

    #[test]
    fn duplicate_clones_all_node_types_offsets_and_undoes_in_one_step() {
        let nodes = vec![
            crate::data::CanvasNode::Group(crate::data::GroupNode {
                id: "g1".into(),
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 300.0,
                label: Some("Grp".into()),
                color: Some("#4caf50".into()),
            }),
            crate::data::CanvasNode::Text(crate::data::TextNode {
                id: "t1".into(),
                x: 10.0,
                y: 20.0,
                width: 200.0,
                height: 100.0,
                text: "Hello".into(),
                title: Some("Card".into()),
                color: Some("#ff5252".into()),
                shape: crate::data::NodeShape::Diamond,
            }),
            crate::data::CanvasNode::File(crate::data::FileNode {
                id: "f1".into(),
                x: 250.0,
                y: 20.0,
                width: 180.0,
                height: 90.0,
                file: "note.md".into(),
                subpath: Some("#heading".into()),
                title: Some("File".into()),
                color: None,
            }),
            crate::data::CanvasNode::Link(crate::data::LinkNode {
                id: "l1".into(),
                x: 500.0,
                y: 20.0,
                width: 150.0,
                height: 80.0,
                url: "https://example.com".into(),
                title: None,
                color: None,
            }),
        ];
        let edges = vec![
            crate::data::CanvasEdge {
                id: "e_internal".into(),
                from_node: "t1".into(),
                from_side: Some("right".into()),
                to_node: "f1".into(),
                to_side: Some("left".into()),
                label: Some("rel".into()),
                color: Some("#2196f3".into()),
                style: crate::data::EdgeStyle::Dashed,
            },
            crate::data::CanvasEdge {
                id: "e_external".into(),
                from_node: "f1".into(),
                from_side: None,
                to_node: "l1".into(),
                to_side: None,
                label: None,
                color: None,
                style: crate::data::EdgeStyle::Solid,
            },
        ];
        let (_dir, mut s) = canvas_with(nodes, edges);
        assert!(!s.duplicate_selected_nodes());

        // Select g1, t1 (primary), f1 — leave l1 unselected.
        let mut extra = std::collections::HashSet::new();
        extra.insert("g1".into());
        extra.insert("f1".into());
        s.selection.replace_set(extra, Some("t1".into()));

        assert!(s.duplicate_selected_nodes());
        assert_eq!(s.data.nodes.len(), 7);
        assert_eq!(s.data.edges.len(), 3); // internal edge cloned; external edge not cloned
        assert_eq!(s.undo_stack.len(), 1);
        assert!(!s.has_clipboard()); // duplicate does not touch clipboard

        // Groups stay before non-group nodes.
        assert!(matches!(s.data.nodes[0], crate::data::CanvasNode::Group(_)));
        assert!(matches!(s.data.nodes[1], crate::data::CanvasNode::Group(_)));

        // Selection moved to the 3 new clones; primary matches cloned t1.
        assert_eq!(s.selection.count(), 3);
        let new_primary = s.selection.primary.clone().unwrap();
        assert_ne!(new_primary, "t1");
        let cloned_text = s.data.node(&new_primary).unwrap();
        assert_eq!(cloned_text.pos(), (50.0, 60.0));
        assert_eq!(cloned_text.text(), "Hello");
        assert_eq!(cloned_text.title(), Some("Card"));
        assert_eq!(cloned_text.shape(), crate::data::NodeShape::Diamond);

        // Cloned internal edge connects the cloned t1 and cloned f1.
        let cloned_edge = s
            .data
            .edges
            .iter()
            .find(|e| e.id != "e_internal" && e.id != "e_external")
            .unwrap();
        assert_eq!(cloned_edge.from_node, new_primary);
        assert_ne!(cloned_edge.to_node, "f1");
        assert!(s.selection.is_selected(&cloned_edge.to_node));
        assert_eq!(cloned_edge.label.as_deref(), Some("rel"));
        assert_eq!(cloned_edge.style, crate::data::EdgeStyle::Dashed);

        // Single undo removes all cloned nodes and edges.
        s.undo().unwrap();
        assert_eq!(s.data.nodes.len(), 4);
        assert_eq!(s.data.edges.len(), 2);
        s.redo().unwrap();
        assert_eq!(s.data.nodes.len(), 7);
        assert_eq!(s.data.edges.len(), 3);
    }

    #[test]
    fn copy_and_paste_cascade_and_survive_original_deletion() {
        let (_dir, mut s) = canvas_with(
            vec![text_node("a", 10.0, 20.0), text_node("b", 110.0, 50.0)],
            vec![],
        );
        assert!(!s.copy_selected_nodes());
        assert!(!s.paste_nodes());

        s.selection.select_only("a".into());
        assert!(s.copy_selected_nodes());
        assert!(s.has_clipboard());

        // Delete original after copying; paste still reproduces the snapshot.
        s.delete_selected_node();
        assert_eq!(s.data.nodes.len(), 1);

        assert!(s.paste_nodes());
        let first_id = s.selection.primary.clone().unwrap();
        assert_eq!(s.data.node(&first_id).unwrap().pos(), (50.0, 60.0));

        // Second paste cascades by another offset step.
        assert!(s.paste_nodes());
        let second_id = s.selection.primary.clone().unwrap();
        assert_ne!(second_id, first_id);
        assert_eq!(s.data.node(&second_id).unwrap().pos(), (90.0, 100.0));

        // Paste at explicit canvas coordinates lands top-left there.
        assert!(s.paste_nodes_at(300.0, 400.0));
        let third_id = s.selection.primary.clone().unwrap();
        assert_eq!(s.data.node(&third_id).unwrap().pos(), (300.0, 400.0));
    }

    #[test]
    fn duplicate_works_in_flowchart_formats() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flow.dot");
        std::fs::write(&path, "digraph G {\n  a [label=\"Start\"];\n}\n").unwrap();
        let mut s = PinstarState::load(&path).unwrap();
        s.selection.select_only("a".into());
        assert!(s.duplicate_selected_nodes());
        assert_eq!(s.data.nodes.len(), 2);
        let reloaded = PinstarState::load(&path).unwrap();
        assert_eq!(reloaded.data.nodes.len(), 2);
    }
}
