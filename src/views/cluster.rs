// (C) 2025 - Enzo Lombardi

//! Cluster - base trait and state management for grouped button controls.
// Cluster - Base trait and state for button group controls
//
// Matches Borland: TCluster (cluster.h, tcluster.cc)
//
// This module provides the foundational infrastructure for button group controls:
// - ClusterState: Shared state (selection, items, group management)
// - Cluster trait: Common behavior with default implementations
//
// Architecture: Hybrid trait + helper struct approach (same as ListViewer/MenuViewer)
//
// Borland inheritance:
//   TView → TCluster → TCheckBoxes, TRadioButtons
//
// Rust composition:
//   View trait + Cluster trait → CheckBox, RadioButton (embed ClusterState)

use super::view::View;
use crate::core::event::{Event, EventType, alt_code};
use crate::core::palette::Attr;
use crate::core::palette::{CLUSTER_FOCUSED, CLUSTER_NORMAL, CLUSTER_SHORTCUT};
use crate::core::state::State;

/// State management for cluster (button group) components
///
/// Matches Borland: `TCluster` fields
///
/// This struct holds the common state for all button group controls.
/// Components embed this and expose it via the Cluster trait.
#[derive(Clone, Debug)]
pub struct ClusterState {
    /// Current selection value
    /// For `CheckBox`: 0 = unchecked, 1 = checked
    /// For `RadioButton`: index of selected button in group
    pub value: u32,

    /// Group ID for radio button groups
    /// Radio buttons with same `group_id` are mutually exclusive
    pub group_id: u16,

    /// Whether to enable keyboard selection with space and the `~` letter
    pub enable_keyboard: bool,
}

impl ClusterState {
    /// Create a new cluster state
    pub fn new() -> Self {
        Self {
            value: 0,
            group_id: 0,
            enable_keyboard: true,
        }
    }

    /// Create with a specific group ID (for radio buttons)
    pub fn with_group(group_id: u16) -> Self {
        Self {
            value: 0,
            group_id,
            enable_keyboard: true,
        }
    }

    /// Check if a specific item is selected
    pub fn is_selected(&self, item_value: u32) -> bool {
        self.value == item_value
    }

    /// Set the selection value
    pub fn set_value(&mut self, value: u32) {
        self.value = value;
    }

    /// Toggle selection (for checkboxes)
    pub fn toggle(&mut self) {
        self.value = u32::from(self.value == 0);
    }
}

impl Default for ClusterState {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `event` is Alt plus `letter`, or the letter alone, in either case.
///
/// Matches Borland: `TCluster::handleEvent`, which tests `getAltCode(c)` and
/// the typed character.
pub(super) fn is_key_of(event: &Event, letter: char) -> bool {
    let upper = |c: char| c.to_uppercase().next().unwrap_or(c);
    event.what == EventType::Keyboard
        && (alt_code(letter) == Some(event.key_code)
            || event
                .typed_char()
                .is_some_and(|c| upper(c) == upper(letter)))
}

/// Trait for button group (cluster) components
///
/// Matches Borland: `TCluster` virtual methods
///
/// This trait provides the common interface for all button group controls.
/// Components implement this trait and embed `ClusterState` for shared logic.
pub trait Cluster: View {
    /// Get the cluster state (read-only)
    fn cluster_state(&self) -> &ClusterState;

    /// Get the cluster state (mutable)
    fn cluster_state_mut(&mut self) -> &mut ClusterState;

    /// Get the label text for display
    fn get_label(&self) -> &str;

    /// Get the marker string for this control
    ///
    /// Examples:
    /// - `CheckBox` unchecked: "[ ] "
    /// - `CheckBox` checked: `[X] `
    /// - `RadioButton` unselected: "( ) "
    /// - `RadioButton` selected: "(•) "
    fn get_marker(&self) -> &str;

    /// Get the current selection value
    fn get_value(&self) -> u32 {
        self.cluster_state().value
    }

    /// Set the selection value
    fn set_value(&mut self, value: u32) {
        self.cluster_state_mut().set_value(value);
    }

    /// Check if currently selected/checked
    fn is_selected(&self) -> bool {
        self.cluster_state().value != 0
    }

    /// Toggle selection (for checkboxes)
    fn toggle(&mut self) {
        self.cluster_state_mut().toggle();
    }

    /// Get the group ID
    fn group_id(&self) -> u16 {
        self.cluster_state().group_id
    }

    /// Get colors based on focus state
    ///
    /// Returns (`normal_color`, `hotkey_color`)
    fn get_colors(&self) -> (Attr, Attr) {
        // Cluster palette indices:
        // 1: Normal (unfocused), 2: Focused, 3: Shortcut
        if self.is_focused() {
            (
                self.map_color(CLUSTER_FOCUSED),
                self.map_color(CLUSTER_SHORTCUT),
            )
        } else {
            (
                self.map_color(CLUSTER_NORMAL),
                self.map_color(CLUSTER_SHORTCUT),
            )
        }
    }

    /// The `~` letter of the label in upper case, or None without one.
    ///
    /// Matches Borland: `hotKey()`
    fn hotkey(&self) -> Option<char> {
        let letter = self.get_label().split_once('~')?.1.chars().next()?;
        (letter != '~').then(|| letter.to_uppercase().next().unwrap_or(letter))
    }

    /// Whether `event` is the key of the `~` letter: with Alt, or the letter
    /// alone, which gets here only if the focused view had no use for it.
    fn is_hotkey(&self, event: &Event) -> bool {
        self.hotkey().is_some_and(|hotkey| is_key_of(event, hotkey))
    }

    /// Handle standard cluster events
    ///
    /// Matches Borland: `TCluster::handleEvent()` keyboard and mouse logic
    /// Returns true if event was handled
    fn handle_cluster_event(&mut self, event: &mut Event) -> bool {
        match event.what {
            EventType::Keyboard if self.cluster_state().enable_keyboard => {
                let space = self.is_focused() && event.key_code == ' ' as u16;
                // The letter works without the focus, which the owning Group
                // then hands over (`View::focus_on_hotkey`).
                if space || (!self.state().contains(State::DISABLED) && self.is_hotkey(event)) {
                    self.on_space_pressed();
                    self.after_press(event);
                    return true;
                }
            }
            EventType::MouseDown => {
                // Matches Borland: TCluster::handleEvent() evMouseDown press.
                // The owning Group has already focused us on the click.
                use crate::core::event::MB_LEFT_BUTTON;
                let pos = event.mouse.pos;
                if event.mouse.buttons & MB_LEFT_BUTTON != 0 && self.extent().contains(pos) {
                    self.on_space_pressed();
                    self.after_press(event);
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    /// Consume the triggering event after a press.
    ///
    /// Radio buttons override this to broadcast the group change instead.
    fn after_press(&mut self, event: &mut Event) {
        event.clear();
    }

    /// Called when space key is pressed
    ///
    /// Default: toggle for checkboxes, select for radio buttons
    /// Subclasses can override for custom behavior
    fn on_space_pressed(&mut self) {
        // Default behavior: toggle
        self.toggle();
    }

    /// Draw the cluster control with marker and label
    ///
    /// Provides common drawing logic for all cluster controls
    fn draw_cluster(&self, terminal: &mut crate::terminal::Terminal) {
        use crate::core::draw::DrawBuffer;
        use crate::views::view::write_line_to_terminal;

        let width = self.bounds().width_clamped() as usize;
        let mut buffer = DrawBuffer::new(width);

        let (color, hotkey_color) = self.get_colors();

        // Draw marker (checkbox/radio button)
        let marker = self.get_marker();
        buffer.move_str(0, marker, color);

        // Draw label with hotkey support
        let label = self.get_label();
        // Columns, not bytes: the radio marker's bullet is three bytes long.
        buffer.move_str_with_shortcut(marker.chars().count(), label, color, hotkey_color);

        write_line_to_terminal(terminal, 0, 0, &buffer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::event::{KB_ALT_C, KB_ALT_M, KB_ALT_P, KB_ALT_X};
    use crate::core::geometry::Rect;
    use crate::views::GroupLike;
    use crate::views::checkbox::CheckBox;
    use crate::views::dialog::Dialog;
    use crate::views::handle::Handle;
    use crate::views::input_line::InputLine;
    use crate::views::radiobutton::RadioButton;

    /// An input line with the focus, a check box and two radio buttons.
    struct Form {
        dialog: Dialog,
        input: Handle<InputLine>,
        case: Handle<CheckBox>,
        mono: Handle<RadioButton>,
        plain: Handle<RadioButton>,
    }

    fn form() -> Form {
        let row = |y| Rect::new(1, y, 20, y + 1);
        let mut dialog = Dialog::new(Rect::new(0, 0, 40, 12), "Form");
        let input = dialog.add_typed(InputLine::new(row(1), 3));
        let case = dialog.add_typed(CheckBox::new(row(2), "Match ~c~ase"));
        let mut first = RadioButton::new(row(3), "~M~ono", 1);
        first.select();
        let mono = dialog.add_typed(first);
        let plain = dialog.add_typed(RadioButton::new(row(4), "~P~lain", 1));
        dialog.set_initial_focus();
        Form {
            dialog,
            input,
            case,
            mono,
            plain,
        }
    }

    impl Form {
        fn press(&mut self, mut event: Event) -> Event {
            self.dialog.handle_event(&mut event);
            event
        }

        fn checked(&self) -> bool {
            self.dialog.get(self.case).unwrap().is_checked()
        }

        /// Whether the first and the second radio button is selected.
        fn radios(&self) -> (bool, bool) {
            let on = |h| self.dialog.get::<RadioButton>(h).unwrap().is_selected();
            (on(self.mono), on(self.plain))
        }
    }

    #[test]
    fn alt_and_the_letter_toggle_a_check_box_and_focus_it() {
        let mut form = form();
        let event = form.press(Event::keyboard(KB_ALT_C));
        assert_eq!(event.what, EventType::Nothing, "the key is used up");
        assert!(form.checked());
        assert!(form.dialog.get(form.case).unwrap().is_focused());
        assert!(!form.dialog.get(form.input).unwrap().is_focused());
        // With the focus on the box, too, one key is one toggle.
        form.press(Event::keyboard(KB_ALT_C));
        assert!(!form.checked());
    }

    #[test]
    fn alt_and_the_letter_select_one_radio_button_of_the_group() {
        let mut form = form();
        // From the input line, then from one button to the other and back.
        form.press(Event::keyboard(KB_ALT_P));
        assert_eq!(form.radios(), (false, true));
        assert!(form.dialog.get(form.plain).unwrap().is_focused());
        form.press(Event::keyboard(KB_ALT_M));
        assert_eq!(form.radios(), (true, false));
        form.press(Event::keyboard(KB_ALT_P));
        assert_eq!(form.radios(), (false, true));
        form.press(Event::keyboard(KB_ALT_P));
        assert_eq!(form.radios(), (false, true), "selecting is no toggle");
        assert!(!form.checked());
    }

    #[test]
    fn a_letter_alone_belongs_to_the_input_line_that_has_the_focus() {
        let mut form = form();
        // The line holds three characters: the fourth finds no room.
        for _ in 0..4 {
            let event = form.press(Event::text('c'));
            assert_eq!(event.what, EventType::Nothing);
        }
        assert_eq!(form.dialog.get(form.input).unwrap().text(), "ccc");
        assert!(!form.checked());
        // On a check box or a radio button nobody types.
        form.press(Event::keyboard(KB_ALT_P));
        form.press(Event::text('C'));
        assert!(form.checked());
        form.press(Event::text('m'));
        assert_eq!(form.radios(), (true, false));
    }

    #[test]
    fn a_disabled_box_does_not_answer_its_letter() {
        let mut form = form();
        let case = form.dialog.get_mut(form.case).unwrap();
        case.set_state_flag(State::DISABLED, true);
        let event = form.press(Event::keyboard(KB_ALT_C));
        assert_eq!(event.what, EventType::Keyboard, "the key goes on");
        assert!(!form.checked());
        assert!(form.dialog.get(form.input).unwrap().is_focused());
    }

    #[test]
    fn keyboard_use_can_be_switched_off() {
        let mut form = form();
        let case = form.dialog.get_mut(form.case).unwrap();
        case.cluster_state_mut().enable_keyboard = false;
        form.press(Event::keyboard(KB_ALT_C));
        assert!(!form.checked());
    }

    #[test]
    fn only_the_marked_letter_counts() {
        let hotkey = |label| CheckBox::new(Rect::new(0, 0, 20, 1), label).hotkey();
        assert_eq!(hotkey("Match ~c~ase"), Some('C'));
        assert_eq!(hotkey("Gr~ö~ße"), Some('Ö'));
        for label in ["Match case", "", "~", "~~"] {
            assert_eq!(hotkey(label), None, "{label:?}");
        }
        let mut plain = CheckBox::new(Rect::new(0, 0, 20, 1), "x");
        for mut event in [Event::keyboard(KB_ALT_X), Event::text('x')] {
            plain.handle_event(&mut event);
            assert_eq!(event.what, EventType::Keyboard);
        }
        assert!(!plain.is_checked());
    }

    /// `Box` and `Shared` hand on that the view wants the focus.
    #[test]
    fn a_shared_radio_button_is_selected_by_its_letter() {
        use crate::views::shared::Shared;
        use std::{cell::RefCell, rc::Rc};
        let mut form = form();
        let button = RadioButton::new(Rect::new(1, 6, 20, 7), "~X~", 1);
        let shared = Rc::new(RefCell::new(button));
        form.dialog.add(Box::new(Shared::new(Rc::clone(&shared))));
        form.press(Event::keyboard(KB_ALT_X));
        assert!(shared.borrow().is_selected());
        assert!(shared.borrow().is_focused());
        assert_eq!(form.radios(), (false, false));
    }

    #[test]
    fn test_cluster_state_creation() {
        let state = ClusterState::new();
        assert_eq!(state.value, 0);
        assert_eq!(state.group_id, 0);
        assert!(state.enable_keyboard);
    }

    #[test]
    fn test_cluster_state_with_group() {
        let state = ClusterState::with_group(5);
        assert_eq!(state.value, 0);
        assert_eq!(state.group_id, 5);
    }

    #[test]
    fn test_cluster_state_selection() {
        let mut state = ClusterState::new();

        assert!(!state.is_selected(1));
        state.set_value(1);
        assert!(state.is_selected(1));
        assert!(!state.is_selected(2));
    }

    #[test]
    fn test_cluster_state_toggle() {
        let mut state = ClusterState::new();

        assert_eq!(state.value, 0);
        state.toggle();
        assert_eq!(state.value, 1);
        state.toggle();
        assert_eq!(state.value, 0);
    }
}
