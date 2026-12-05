// (C) 2025 - Enzo Lombardi

//! `HistoryViewer` view - displays history items in a scrollable list.
// HistoryViewer - Displays history items in a list
//
// Matches Borland: THistoryViewer (extends TListViewer)
//
// Displays the history items for a specific history ID.
// Used inside HistoryWindow to show the history list.
//
// Usage:
//   let viewer = HistoryViewer::new(bounds, history_id);
//   // Viewer will display items from HistoryManager

use super::list_viewer::{ListViewer, ListViewerState};
use super::view::{View, ViewCore};
use crate::core::event::Event;
use crate::core::geometry::Rect;
use crate::core::history::HistoryManager;
use crate::core::state::State;
use crate::terminal::Terminal;

/// `HistoryViewer` - Displays history items for a specific history ID
///
/// Extends `ListViewer` trait for standard list navigation.
/// Matches Borland: `THistoryViewer` (extends `TListViewer`)
pub struct HistoryViewer {
    core: ViewCore,
    history_id: u16,
    items: Vec<String>,
    list_state: ListViewerState,
}

impl HistoryViewer {
    /// Create a new history viewer for the given history ID
    pub fn new(bounds: Rect, history_id: u16) -> Self {
        let items = HistoryManager::get_list(history_id);
        let mut list_state = ListViewerState::new();
        list_state.set_range(items.len());

        Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                palette_chain: None,
                ..ViewCore::default()
            },
            history_id,
            items,
            list_state,
        }
    }

    /// Refresh the history items from `HistoryManager`
    pub fn refresh(&mut self) {
        self.items = HistoryManager::get_list(self.history_id);
        self.list_state.set_range(self.items.len());
    }

    /// Get the currently selected history item
    pub fn get_selected_item(&self) -> Option<&str> {
        self.list_state
            .focused
            .and_then(|idx| self.items.get(idx).map(std::string::String::as_str))
    }

    /// Get the number of items
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

impl View for HistoryViewer {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        use super::list_viewer::draw_list_row;

        let width = self.core.bounds.width_clamped() as usize;
        let height = self.core.bounds.height_clamped() as usize;

        use crate::core::palette::colors::{
            LISTBOX_FOCUSED, LISTBOX_NORMAL, LISTBOX_SELECTED, LISTBOX_SELECTED_FOCUSED,
        };
        let color_normal = if self.is_focused() {
            LISTBOX_FOCUSED
        } else {
            LISTBOX_NORMAL
        };
        let color_selected = if self.is_focused() {
            LISTBOX_SELECTED_FOCUSED
        } else {
            LISTBOX_SELECTED
        };

        // Draw visible items
        for i in 0..height {
            let item_idx = self.list_state.top_item + i;
            let row = self.items.get(item_idx).map(|text| {
                let color = if Some(item_idx) == self.list_state.focused {
                    color_selected
                } else {
                    color_normal
                };
                ("", text.as_str(), color)
            });
            draw_list_row(
                terminal,
                i as i16,
                width,
                row,
                color_normal,
                i == 0 && self.items.is_empty(),
            );
        }
    }

    fn handle_event(&mut self, event: &mut Event) {
        // Use ListViewer trait's standard event handling
        self.handle_list_event(event);
    }

    fn can_focus(&self) -> bool {
        true
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_HISTORY_VIEWER))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// Implement ListViewer trait for standard navigation
impl ListViewer for HistoryViewer {
    fn list_state(&self) -> &ListViewerState {
        &self.list_state
    }

    fn list_state_mut(&mut self) -> &mut ListViewerState {
        &mut self.list_state
    }

    fn get_text(&self, item: usize, _max_len: usize) -> String {
        self.items.get(item).cloned().unwrap_or_default()
    }
}

/// Builder for creating history viewers with a fluent API.
pub struct HistoryViewerBuilder {
    bounds: Option<Rect>,
    history_id: Option<u16>,
}

impl HistoryViewerBuilder {
    pub fn new() -> Self {
        Self {
            bounds: None,
            history_id: None,
        }
    }

    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    #[must_use]
    pub fn history_id(mut self, history_id: u16) -> Self {
        self.history_id = Some(history_id);
        self
    }

    pub fn build(self) -> HistoryViewer {
        let bounds = self.bounds.expect("HistoryViewer bounds must be set");
        let history_id = self
            .history_id
            .expect("HistoryViewer history_id must be set");
        HistoryViewer::new(bounds, history_id)
    }

    pub fn build_boxed(self) -> Box<HistoryViewer> {
        Box::new(self.build())
    }
}

impl Default for HistoryViewerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_start_on_the_second_column() {
        let _guard = crate::core::history::test_lock();
        HistoryManager::clear_all();
        HistoryManager::add(1, "abc".to_string());
        let mut viewer = HistoryViewer::new(Rect::new(0, 0, 10, 3), 1);
        let mut t = crate::test_util::test_terminal(10, 3);
        viewer.draw(&mut t);
        let row: String = (0..5).map(|x| t.read_cell(x, 0).unwrap().ch).collect();
        assert_eq!(row, " abc ");
    }

    #[test]
    fn test_history_viewer_creation() {
        // Clear and add test data
        let _guard = crate::core::history::test_lock();
        HistoryManager::clear_all();
        HistoryManager::add(1, "test1".to_string());
        HistoryManager::add(1, "test2".to_string());

        let viewer = HistoryViewer::new(Rect::new(0, 0, 20, 10), 1);
        assert_eq!(viewer.item_count(), 2);
        assert_eq!(viewer.get_selected_item(), Some("test2")); // Most recent is first
    }

    #[test]
    fn test_history_viewer_refresh() {
        let _guard = crate::core::history::test_lock();
        HistoryManager::clear_all();
        HistoryManager::add(2, "item1".to_string());

        let mut viewer = HistoryViewer::new(Rect::new(0, 0, 20, 10), 2);
        assert_eq!(viewer.item_count(), 1);

        // Add more items
        HistoryManager::add(2, "item2".to_string());
        HistoryManager::add(2, "item3".to_string());

        viewer.refresh();
        assert_eq!(viewer.item_count(), 3);
    }

    #[test]
    fn test_history_viewer_empty() {
        let _guard = crate::core::history::test_lock();
        HistoryManager::clear_all();

        let viewer = HistoryViewer::new(Rect::new(0, 0, 20, 10), 99);
        assert_eq!(viewer.item_count(), 0);
        assert_eq!(viewer.get_selected_item(), None);
    }

    /// The fill after an entry starts where its characters end: measured in
    /// bytes, "café" left the cell after it unpainted.
    #[test]
    fn fills_the_row_after_a_multibyte_entry() {
        let _guard = crate::core::history::test_lock();
        HistoryManager::clear_all();
        HistoryManager::add(3, "café".to_string());

        let mut terminal = crate::test_util::test_terminal(20, 5);
        let mut viewer = HistoryViewer::new(Rect::new(0, 0, 10, 2), 3);
        crate::views::view::draw_child(&mut terminal, &mut viewer);
        let after = terminal.read_cell(5, 0).unwrap();
        let end = terminal.read_cell(9, 0).unwrap();
        assert_eq!(after.ch, ' ');
        assert_eq!(after.attr, end.attr, "the row is filled in one colour");
    }
}
