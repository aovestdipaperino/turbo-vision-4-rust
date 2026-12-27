// (C) 2025 - Enzo Lombardi

//! `HelpWindow` view - window container for displaying context-sensitive help.
// HelpWindow - Help display window
//
// Matches Borland: THelpWindow (help.h)
//
// A window containing a HelpViewer with navigation and topic selection.

use super::group::{Group, GroupLike};
use super::help_file::HelpFile;
use super::help_viewer::HelpViewer;
use super::shared::Shared;
use super::view::View;
use super::window::{Window, WindowLike};
use crate::core::command::{CM_CANCEL, CommandId};
use crate::core::event::{
    Event, EventType, KB_ALT_F1, KB_BACKSPACE, KB_ENTER, KB_ESC, MB_LEFT_BUTTON,
};
use crate::core::geometry::{Point, Rect};
use crate::core::state::{Grow, StateFlags};
use std::cell::RefCell;
use std::rc::Rc;

/// History entry storing topic ID with scroll state for restoration.
struct HistoryEntry {
    topic_id: String,
    delta: Point,
    selected: usize,
}

/// `HelpWindow` - Window containing help viewer
///
/// Matches Borland: `THelpWindow` (parent-child hierarchy)
pub struct HelpWindow {
    window: Window,
    viewer: Rc<RefCell<HelpViewer>>, // Shared reference for API access
    help_file: Rc<RefCell<HelpFile>>,
    /// Topic history for back/forward navigation
    history: Vec<HistoryEntry>,
    /// Current position in history
    history_pos: usize,
}

impl HelpWindow {
    /// Create a new help window
    ///
    /// Matches Borland: `THelpWindow` constructor creates `TWindow` and inserts `THelpViewer` as child
    /// Uses cyan window palette (cHelpWindow) for the classic help window appearance
    pub fn new(bounds: Rect, title: &str, help_file: Rc<RefCell<HelpFile>>) -> Self {
        let mut window = Window::new_for_help(bounds, title);

        // Viewer fills the window interior
        let viewer_bounds = Rect::new(1, 1, bounds.width() - 2, bounds.height() - 2);
        let mut viewer = HelpViewer::new(viewer_bounds).with_scrollbar();
        // and grows with it (Borland: growMode = gfGrowHiX | gfGrowHiY)
        viewer.set_grow_mode(Grow::HI_X | Grow::HI_Y);
        let viewer = Rc::new(RefCell::new(viewer));

        // Insert viewer as a child of window (matches Borland's window->insert(viewer))
        window.add(Shared::new(Rc::clone(&viewer)));

        Self {
            window,
            viewer,
            help_file,
            history: Vec::new(),
            history_pos: 0,
        }
    }

    /// Show a topic by ID
    /// Does not add to history (use switchToTopic for navigation with history)
    pub fn show_topic(&mut self, topic_id: &str) -> bool {
        let help = self.help_file.borrow();
        if let Some(topic) = help.get_topic(topic_id) {
            self.viewer.borrow_mut().set_topic(topic);
            true
        } else {
            false
        }
    }

    /// Show the default topic
    pub fn show_default_topic(&mut self) {
        let help = self.help_file.borrow();
        if let Some(topic) = help.get_default_topic() {
            self.viewer.borrow_mut().set_topic(topic);
        }
    }

    /// Get the current topic ID
    pub fn current_topic(&self) -> Option<String> {
        self.viewer
            .borrow()
            .current_topic()
            .map(std::string::ToString::to_string)
    }

    /// Shared access to the viewer (Borland: `THelpWindow`'s viewer child).
    pub fn viewer(&self) -> std::cell::Ref<'_, HelpViewer> {
        self.viewer.borrow()
    }

    pub fn viewer_mut(&self) -> std::cell::RefMut<'_, HelpViewer> {
        self.viewer.borrow_mut()
    }

    /// Get a cloned Rc to the viewer for advanced access
    #[deprecated(since = "3.0.0", note = "use `viewer()` / `viewer_mut()`")]
    pub fn viewer_rc(&self) -> Rc<RefCell<HelpViewer>> {
        Rc::clone(&self.viewer)
    }

    /// Get reference to the help file
    pub fn help_file(&self) -> &Rc<RefCell<HelpFile>> {
        &self.help_file
    }

    /// Switch to a topic (with history tracking)
    /// Matches Borland: `THelpViewer::switchToTopic()`
    /// This is the method to use for hyperlink navigation
    pub fn switch_to_topic(&mut self, topic_id: &str) -> bool {
        let help = self.help_file.borrow();
        if help.get_topic(topic_id).is_none() {
            return false;
        }
        drop(help);

        // Truncate future history if not at the end
        if self.history_pos < self.history.len() {
            self.history.truncate(self.history_pos);
        }

        // Save current topic + scroll state to history before switching
        if let Some(current) = self
            .viewer
            .borrow()
            .current_topic()
            .map(std::string::ToString::to_string)
        {
            let (delta, selected) = self.viewer.borrow().get_scroll_state();
            self.history.push(HistoryEntry {
                topic_id: current,
                delta,
                selected,
            });
        }

        let success = self.show_topic(topic_id);
        if success {
            self.history_pos = self.history.len();
        }
        success
    }

    /// Navigate back in history
    /// Returns true if navigation occurred
    pub fn go_back(&mut self) -> bool {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let entry = &self.history[self.history_pos];
            let topic_id = entry.topic_id.clone();
            let delta = entry.delta;
            let selected = entry.selected;
            self.show_topic(&topic_id);
            self.viewer.borrow_mut().set_scroll_state(delta, selected);
            true
        } else {
            false
        }
    }

    /// Navigate forward in history
    /// Returns true if navigation occurred
    pub fn go_forward(&mut self) -> bool {
        if self.history_pos < self.history.len() {
            let entry = &self.history[self.history_pos];
            let topic_id = entry.topic_id.clone();
            let delta = entry.delta;
            let selected = entry.selected;
            self.history_pos += 1;
            self.show_topic(&topic_id);
            self.viewer.borrow_mut().set_scroll_state(delta, selected);
            true
        } else {
            false
        }
    }

    /// Check if we can go back
    pub fn can_go_back(&self) -> bool {
        self.history_pos > 0
    }

    /// Check if we can go forward
    pub fn can_go_forward(&self) -> bool {
        self.history_pos < self.history.len()
    }

    /// Create and show a topic selection dialog
    /// Matches Borland: `THelpViewer::makeSelectTopic()`
    /// Returns the selected topic ID, or None if cancelled
    pub fn make_select_topic(&self) -> Option<String> {
        // Get all available topics from help file
        let help = self.help_file.borrow();
        let topics = help.get_topic_ids();

        if topics.is_empty() {
            return None;
        }

        // For now, return the first topic as a placeholder
        // TODO: Show a proper selection dialog (ListBox in a Dialog)
        // This would require access to Application to show modal dialog
        Some(topics[0].clone())
    }

    /// Execute the help window modally
    pub fn execute(&mut self, app: &mut crate::app::Application) -> CommandId {
        app.execute_modal(self, |_, _| crate::app::ModalTick::Continue)
    }

    /// End the modal event loop
    pub fn end_modal(&mut self, command: CommandId) {
        self.window.end_modal(command);
    }
}

impl GroupLike for HelpWindow {
    fn group(&self) -> &Group {
        self.window.group()
    }
    fn group_mut(&mut self) -> &mut Group {
        self.window.group_mut()
    }
}

impl WindowLike for HelpWindow {
    fn window(&self) -> &Window {
        &self.window
    }
    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

crate::impl_view_for_window!(HelpWindow {
    fn handle_event(&mut self, event: &mut Event) {
        match event.what {
            EventType::Keyboard => {
                match event.key_code {
                    KB_ESC => {
                        // ESC closes the help window
                        self.end_modal(CM_CANCEL);
                        event.clear();
                        return;
                    }
                    KB_ENTER => {
                        // Follow selected link
                        // Matches Borland: THelpViewer::handleEvent() kbEnter (help.cc:189-194)
                        let target = self
                            .viewer
                            .borrow()
                            .get_selected_target()
                            .map(std::string::ToString::to_string);
                        if let Some(target) = target {
                            self.switch_to_topic(&target);
                            event.clear();
                            return;
                        }
                    }
                    KB_ALT_F1 | KB_BACKSPACE => {
                        // Go back in history
                        // Matches Borland: THelpViewer::handleEvent() kbAltF1 (help.cc:195-200)
                        // Also supports Backspace as an intuitive alternative
                        self.go_back();
                        event.clear();
                        return;
                    }
                    _ => {}
                }
            }
            EventType::MouseDown
                if event.mouse.buttons & MB_LEFT_BUTTON != 0 => {
                    // Let the window (and viewer) handle the click first
                    self.window_handle_event(event);

                    // If a link was clicked, follow it
                    let target = self
                        .viewer
                        .borrow()
                        .get_selected_target()
                        .map(std::string::ToString::to_string);
                    if let Some(target) = target {
                        // Check if click was actually on a cross-ref
                        let mouse_pos = event.mouse.pos;
                        let hit = self
                            .viewer
                            .borrow()
                            .get_cross_ref_at_public(mouse_pos.x, mouse_pos.y);
                        if hit > 0 {
                            self.switch_to_topic(&target);
                        }
                    }
                    event.clear();
                    return;
                }
            _ => {}
        }

        // Window handles events and dispatches to children (including viewer)
        self.window_handle_event(event);
    }

    fn set_state(&mut self, state: StateFlags) {
        self.window.set_state(state);
        self.viewer.borrow_mut().set_state(state);
    }
});

/// Builder for creating help windows with a fluent API.
pub struct HelpWindowBuilder {
    bounds: Option<Rect>,
    title: Option<String>,
    help_file: Option<Rc<RefCell<HelpFile>>>,
}

impl HelpWindowBuilder {
    pub fn new() -> Self {
        Self {
            bounds: None,
            title: None,
            help_file: None,
        }
    }

    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    #[must_use]
    pub fn help_file(mut self, help_file: Rc<RefCell<HelpFile>>) -> Self {
        self.help_file = Some(help_file);
        self
    }

    pub fn build(self) -> HelpWindow {
        let bounds = self.bounds.expect("HelpWindow bounds must be set");
        let title = self.title.expect("HelpWindow title must be set");
        let help_file = self.help_file.expect("HelpWindow help_file must be set");
        HelpWindow::new(bounds, &title, help_file)
    }

    pub fn build_boxed(self) -> Box<HelpWindow> {
        Box::new(self.build())
    }
}

impl Default for HelpWindowBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::Options;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_help_file() -> (NamedTempFile, Rc<RefCell<HelpFile>>) {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "# Test Topic {{#test}}").unwrap();
        writeln!(file).unwrap();
        writeln!(file, "This is test content.").unwrap();
        file.flush().unwrap();

        let help = HelpFile::new(file.path().to_str().unwrap()).unwrap();
        (file, Rc::new(RefCell::new(help)))
    }

    #[test]
    fn test_help_window_creation() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 70, 20);
        let window = HelpWindow::new(bounds, "Help", help);

        assert_eq!(window.bounds(), bounds);
    }

    #[test]
    fn test_show_topic() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 70, 20);
        let mut window = HelpWindow::new(bounds, "Help", help);

        assert!(window.show_topic("test"));
        assert_eq!(window.current_topic(), Some("test".to_string()));
    }

    #[test]
    fn test_show_default_topic() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 70, 20);
        let mut window = HelpWindow::new(bounds, "Help", help);

        window.show_default_topic();
        assert_eq!(window.current_topic(), Some("test".to_string()));
    }

    #[test]
    fn test_show_nonexistent_topic() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 70, 20);
        let mut window = HelpWindow::new(bounds, "Help", help);

        assert!(!window.show_topic("nonexistent"));
    }

    #[test]
    fn test_help_window_options_delegation() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 70, 20);
        let window = HelpWindow::new(bounds, "Help", help);

        let options = window.options();
        assert!(
            !options.is_empty(),
            "HelpWindow should delegate options() to inner window"
        );
        assert!(
            options.contains(Options::SELECTABLE),
            "HelpWindow should have Options::SELECTABLE"
        );
        assert!(
            options.contains(Options::TOP_SELECT),
            "HelpWindow should have Options::TOP_SELECT for click-to-focus"
        );
        assert!(
            options.contains(Options::TILEABLE),
            "HelpWindow should have Options::TILEABLE"
        );
    }

    fn mouse(what: EventType, x: i16, y: i16) -> Event {
        let mut e = Event::nothing();
        e.what = what;
        e.mouse.buttons = MB_LEFT_BUTTON;
        e.mouse.pos = Point::new(x, y);
        e
    }

    /// The viewer lies in the interior of the window, whose coordinates do not
    /// depend on where the window stands. It has the place a new window of the
    /// same size gives it.
    fn assert_viewer_fits(window: &HelpWindow, how: &str) {
        let (_file, help) = create_test_help_file();
        let fresh = HelpWindow::new(window.bounds(), "Help", help);
        let place = fresh.viewer.borrow().bounds();
        assert_eq!(window.viewer.borrow().bounds(), place, "{how}");
    }

    #[test]
    fn the_viewer_follows_every_change_of_the_window() {
        let (_file, help) = create_test_help_file();
        let mut window = HelpWindow::new(Rect::new(10, 5, 50, 20), "Help", help);

        window.set_bounds(Rect::new(10, 5, 50, 20));
        assert_viewer_fits(&window, "the same bounds again");
        window.set_bounds(Rect::new(4, 3, 54, 21));
        assert_viewer_fits(&window, "moved and resized");

        window.handle_event(&mut mouse(EventType::MouseDown, 49, 17));
        window.handle_event(&mut mouse(EventType::MouseMove, 39, 11));
        window.handle_event(&mut mouse(EventType::MouseUp, 39, 11));
        assert_eq!(window.bounds(), Rect::new(4, 3, 44, 15));
        assert_viewer_fits(&window, "resized with the mouse");

        window.zoom(Rect::new(0, 0, 80, 23));
        assert_viewer_fits(&window, "zoomed");
        window.zoom(Rect::new(0, 0, 80, 23));
        assert_viewer_fits(&window, "restored");
    }

    #[test]
    fn the_text_stays_in_place_when_the_bounds_are_set() {
        let (_file, help) = create_test_help_file();
        let bounds = Rect::new(10, 5, 50, 20);
        let mut window = HelpWindow::new(bounds, "Help", help);
        window.show_topic("test");
        let mut terminal = crate::test_util::test_terminal(80, 25);
        let mut shown = |window: &mut HelpWindow| {
            terminal.draw_view(window);
            (0..25)
                .flat_map(|y| (0..80).map(move |x| (x, y)))
                .map(|(x, y)| terminal.read_cell(x, y).map(|c| c.ch))
                .collect::<Vec<_>>()
        };
        let before = shown(&mut window);
        window.set_bounds(bounds);
        assert!(before == shown(&mut window), "the text moved");
    }
}
