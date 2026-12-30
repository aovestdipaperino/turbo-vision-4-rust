// (C) 2025 - Enzo Lombardi

//! `RadioButton` view - mutually exclusive selection control (one choice from many).
// RadioButton - Mutually exclusive selection control
//
// Matches Borland: TRadioButtons (extends TCluster)
//
// A radio button control displays a circle with a label. Only one radio button
// in a group can be selected at a time. Radio buttons with the same group_id
// form a mutually exclusive group.
//
// Visual appearance:
//   ( ) Unselected option
//   (•) Selected option
//
// Architecture: Uses Cluster trait for shared button group behavior
//
// Usage:
//   let radio1 = RadioButton::new(
//       Rect::new(3, 5, 20, 6),
//       "Option 1",
//       1,  // group_id
//   );

use super::cluster::{Cluster, ClusterState};
use super::view::{View, ViewCore};
use crate::core::event::Event;
use crate::core::geometry::Rect;
use crate::core::state::{Options, State};
use crate::terminal::Terminal;

/// `RadioButton` - A mutually exclusive selection control with a label
///
/// Now implements Cluster trait for standard button group behavior.
/// Matches Borland: `TRadioButtons` (extends `TCluster`)
#[derive(Debug)]
pub struct RadioButton {
    core: ViewCore,
    label: String,
    cluster_state: ClusterState,
}

impl RadioButton {
    /// Create a new radio button with the given bounds, label, and group ID
    ///
    /// Radio buttons with the same `group_id` are mutually exclusive.
    pub fn new(bounds: Rect, label: &str, group_id: u16) -> Self {
        RadioButton {
            core: ViewCore {
                bounds,
                state: State::empty(),
                options: Options::POST_PROCESS, // The `~` letter works without the focus
                palette_chain: None,
                ..ViewCore::default()
            },
            label: label.to_string(),
            cluster_state: ClusterState::with_group(group_id),
        }
    }

    /// Set the selected state
    pub fn set_selected(&mut self, selected: bool) {
        self.cluster_state.set_value(u32::from(selected));
    }

    /// Get the selected state
    pub fn is_selected(&self) -> bool {
        self.cluster_state.value != 0
    }

    /// Select this radio button (should deselect others in the group)
    pub fn select(&mut self) {
        self.cluster_state.set_value(1);
    }

    /// Deselect this radio button
    pub fn deselect(&mut self) {
        self.cluster_state.set_value(0);
    }
}

impl View for RadioButton {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn handle_event(&mut self, event: &mut Event) {
        use crate::core::command::CM_RADIO_SELECTED;
        use crate::core::event::EventType;

        // Mutual exclusion: another radio in our group was selected.
        // The selecting button is focused; everyone else deselects.
        if event.what == EventType::Broadcast
            && event.command == CM_RADIO_SELECTED
            && event.info == self.group_id()
            && !self.is_focused()
        {
            self.deselect();
            return;
        }

        // Use Cluster trait's standard event handling
        self.handle_cluster_event(event);
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        // Use Cluster trait's standard drawing
        self.draw_cluster(terminal);
    }

    fn can_focus(&self) -> bool {
        true
    }

    fn focus_on_hotkey(&self) -> bool {
        true
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_CLUSTER))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// Implement Cluster trait
impl Cluster for RadioButton {
    fn cluster_state(&self) -> &ClusterState {
        &self.cluster_state
    }

    fn cluster_state_mut(&mut self) -> &mut ClusterState {
        &mut self.cluster_state
    }

    fn get_label(&self) -> &str {
        &self.label
    }

    fn get_marker(&self) -> &str {
        if self.is_selected() { "(•) " } else { "( ) " }
    }

    /// Radio buttons select (don't toggle) on space
    fn on_space_pressed(&mut self) {
        self.select();
    }

    /// Broadcast the selection so siblings in the same group deselect.
    ///
    /// The owning Group re-dispatches converted broadcasts to all children.
    fn after_press(&mut self, event: &mut Event) {
        use crate::core::command::CM_RADIO_SELECTED;
        *event = Event::broadcast_with_info(CM_RADIO_SELECTED, self.group_id());
    }
}

/// Builder for creating radio buttons with a fluent API.
///
/// # Examples
///
/// ```ignore
/// use turbo_vision::views::radiobutton::RadioButtonBuilder;
/// use turbo_vision::core::geometry::Rect;
///
/// // Create a radio button in group 1
/// let radio = RadioButtonBuilder::new()
///     .bounds(Rect::new(3, 5, 25, 6))
///     .label("Option 1")
///     .group_id(1)
///     .build();
///
/// // Create a pre-selected radio button
/// let radio = RadioButtonBuilder::new()
///     .bounds(Rect::new(3, 6, 25, 7))
///     .label("Option 2")
///     .group_id(1)
///     .selected(true)
///     .build();
/// ```
pub struct RadioButtonBuilder {
    bounds: Option<Rect>,
    label: Option<String>,
    group_id: u16,
    selected: bool,
}

impl RadioButtonBuilder {
    /// Creates a new `RadioButtonBuilder` with default values.
    pub fn new() -> Self {
        Self {
            bounds: None,
            label: None,
            group_id: 0,
            selected: false,
        }
    }

    /// Sets the radio button bounds (required).
    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Sets the radio button label (required).
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the group ID for mutual exclusion (default: 0).
    #[must_use]
    pub fn group_id(mut self, group_id: u16) -> Self {
        self.group_id = group_id;
        self
    }

    /// Sets whether the radio button is initially selected (default: false).
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Builds the `RadioButton`.
    ///
    /// # Panics
    ///
    /// Panics if required fields (bounds, label) are not set.
    pub fn build(self) -> RadioButton {
        let bounds = self.bounds.expect("RadioButton bounds must be set");
        let label = self.label.expect("RadioButton label must be set");

        let mut radio = RadioButton::new(bounds, &label, self.group_id);
        if self.selected {
            radio.set_selected(true);
        }
        radio
    }

    /// Builds the `RadioButton` as a Box.
    pub fn build_boxed(self) -> Box<RadioButton> {
        Box::new(self.build())
    }
}

impl Default for RadioButtonBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_follows_the_marker_whether_selected_or_not() {
        let row = |radio: &mut RadioButton| {
            let mut t = crate::test_util::test_terminal(20, 1);
            radio.draw(&mut t);
            (0..12)
                .map(|x| t.read_cell(x, 0).map_or('?', |c| c.ch))
                .collect::<String>()
        };
        let mut radio = RadioButton::new(Rect::new(0, 0, 12, 1), "Mono", 1);
        assert_eq!(row(&mut radio), "( ) Mono    ");
        radio.select();
        assert_eq!(row(&mut radio), "(•) Mono    ");
    }

    #[test]
    fn test_radiobutton_creation() {
        let radio = RadioButton::new(Rect::new(0, 0, 20, 1), "Option 1", 1);
        assert!(!radio.is_selected());
        assert_eq!(radio.label, "Option 1");
        assert_eq!(radio.group_id(), 1);
    }

    #[test]
    fn test_radiobutton_select() {
        let mut radio = RadioButton::new(Rect::new(0, 0, 20, 1), "Option 1", 1);
        assert!(!radio.is_selected());

        radio.select();
        assert!(radio.is_selected());

        radio.deselect();
        assert!(!radio.is_selected());
    }

    #[test]
    fn test_radiobutton_set_selected() {
        let mut radio = RadioButton::new(Rect::new(0, 0, 20, 1), "Option 1", 1);

        radio.set_selected(true);
        assert!(radio.is_selected());

        radio.set_selected(false);
        assert!(!radio.is_selected());
    }

    #[test]
    fn test_radiobutton_group_id() {
        let radio1 = RadioButton::new(Rect::new(0, 0, 20, 1), "Option 1", 1);
        let radio2 = RadioButton::new(Rect::new(0, 1, 20, 2), "Option 2", 1);
        let radio3 = RadioButton::new(Rect::new(0, 2, 20, 3), "Option 3", 2);

        assert_eq!(radio1.group_id(), 1);
        assert_eq!(radio2.group_id(), 1);
        assert_eq!(radio3.group_id(), 2);
    }

    #[test]
    fn test_radio_group_mutual_exclusion() {
        use crate::core::command::CM_RADIO_SELECTED;
        use crate::core::event::EventType;

        let mut radio1 = RadioButton::new(Rect::new(0, 0, 20, 1), "One", 1);
        let mut radio2 = RadioButton::new(Rect::new(0, 1, 20, 2), "Two", 1);
        let mut other_group = RadioButton::new(Rect::new(0, 2, 20, 3), "Other", 2);
        radio2.set_selected(true);
        other_group.set_selected(true);

        // Space on focused radio1 converts the event into a group broadcast
        radio1.set_focus(true);
        let mut event = Event::keyboard(' ' as u16);
        radio1.handle_event(&mut event);
        assert!(radio1.is_selected());
        assert_eq!(event.what, EventType::Broadcast);
        assert_eq!(event.command, CM_RADIO_SELECTED);
        assert_eq!(event.info, 1);

        // The broadcast deselects unfocused same-group radios only
        radio2.handle_event(&mut event);
        other_group.handle_event(&mut event);
        assert!(!radio2.is_selected());
        assert!(other_group.is_selected());
        // The focused originator keeps its selection
        radio1.handle_event(&mut event);
        assert!(radio1.is_selected());
    }

    #[test]
    fn test_radio_mouse_click_selects() {
        use crate::core::event::{EventType, MB_LEFT_BUTTON};
        use crate::core::geometry::Point;

        let mut radio = RadioButton::new(Rect::new(0, 0, 20, 1), "One", 1);
        let mut event = Event::mouse(
            EventType::MouseDown,
            Point::new(2, 0),
            MB_LEFT_BUTTON,
            false,
        );
        radio.handle_event(&mut event);
        assert!(radio.is_selected());
        assert_eq!(event.what, EventType::Broadcast);
    }

    #[test]
    fn test_radiobutton_builder() {
        let radio = RadioButtonBuilder::new()
            .bounds(Rect::new(3, 5, 25, 6))
            .label("Test Option")
            .group_id(5)
            .build();

        assert_eq!(radio.label, "Test Option");
        assert_eq!(radio.group_id(), 5);
        assert!(!radio.is_selected());
    }

    #[test]
    fn test_radiobutton_builder_selected() {
        let radio = RadioButtonBuilder::new()
            .bounds(Rect::new(3, 5, 25, 6))
            .label("Selected")
            .group_id(1)
            .selected(true)
            .build();

        assert!(radio.is_selected());
    }
}
