// (C) 2026 - Enzo Lombardi

//! Slider view - a horizontal track with a thumb that picks one integer.
//!
//! Not part of the Borland Turbo Vision widget set; the control comes from the
//! TV Tool Box add-on library. It is the dragging counterpart of `Spinner`.
//!
//! # Keys
//!
//! | Key | Action |
//! |-----|--------|
//! | Left, Right | One step down or up |
//! | Home, End | Minimum or maximum |
//!
//! Clicking or dragging on the track moves the thumb under the mouse.

use super::view::{View, ViewCore, write_line_to_terminal};
use crate::core::command::CommandId;
use crate::core::draw::DrawBuffer;
use crate::core::event::{Event, EventType, KB_END, KB_HOME, KB_LEFT, KB_RIGHT, MB_LEFT_BUTTON};
use crate::core::geometry::Rect;
use crate::core::palette::{INPUT_ARROWS, INPUT_NORMAL, INPUT_SELECTED};
use crate::core::state::{State, StateFlags};
use crate::terminal::Terminal;

/// The track character.
pub const TRACK: char = '─';
/// The thumb character. A CP437 glyph, so it also shows in PNG captures.
pub const THUMB: char = '■';

/// A horizontal value slider over `min..=max`.
pub struct Slider {
    core: ViewCore,
    view_state: StateFlags,
    min: i64,
    max: i64,
    value: i64,
    step: i64,
    /// Broadcast on every user change; 0 sends nothing.
    on_change: CommandId,
}

impl Slider {
    /// A slider over `min..=max`, starting at `min`. Reversed bounds are
    /// swapped.
    pub fn new(bounds: Rect, min: i64, max: i64) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        Self {
            core: ViewCore {
                bounds,
                palette_chain: None,
                ..ViewCore::default()
            },
            view_state: State::empty(),
            min,
            max,
            value: min,
            step: 1,
            on_change: 0,
        }
    }

    /// The current value.
    pub fn value(&self) -> i64 {
        self.value
    }

    /// Set the value, clamped to the range. Returns whether it changed.
    pub fn set_value(&mut self, value: i64) -> bool {
        let value = value.clamp(self.min, self.max);
        let changed = value != self.value;
        self.value = value;
        changed
    }

    /// The bounds, smallest first.
    pub fn range(&self) -> (i64, i64) {
        (self.min, self.max)
    }

    /// How far Left and Right move. At least 1.
    pub fn set_step(&mut self, step: i64) {
        self.step = step.max(1);
    }

    /// Broadcast `command` whenever the user changes the value; 0 turns it off.
    pub fn set_on_change(&mut self, command: CommandId) {
        self.on_change = command;
    }

    /// Whether the user is actively dragging the thumb.
    fn is_dragging(&self) -> bool {
        self.view_state.contains(State::DRAGGING)
    }

    /// Set the dragging state. While dragging, the `Group` will forward
    /// `MouseMove` and `MouseUp` events even if the pointer leaves the track.
    fn set_dragging(&mut self, dragging: bool) {
        self.set_state_flag(State::DRAGGING, dragging);
    }

    /// The span of the range, in a type that cannot overflow.
    fn span(&self) -> i128 {
        i128::from(self.max) - i128::from(self.min)
    }

    /// The column the thumb sits in, for a track `width` cells wide.
    fn thumb_col(&self, width: usize) -> usize {
        let track = i128::try_from(width.saturating_sub(1)).unwrap_or(0);
        let span = self.span();
        if track == 0 || span == 0 {
            return 0;
        }
        let offset = i128::from(self.value) - i128::from(self.min);
        usize::try_from(track * offset / span).unwrap_or(0)
    }

    /// The value under column `col` of a track `width` cells wide.
    fn value_at(&self, col: i16, width: usize) -> i64 {
        let track = i128::try_from(width.saturating_sub(1)).unwrap_or(0);
        if track == 0 {
            return self.min;
        }
        let col = i128::from(col).clamp(0, track);
        let value = i128::from(self.min) + self.span() * col / track;
        i64::try_from(value).unwrap_or(self.max)
    }

    fn report(&self, event: &mut Event, changed: bool) {
        if changed && self.on_change != 0 {
            *event = Event::broadcast(self.on_change);
        } else {
            event.clear();
        }
    }
}

impl View for Slider {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn can_focus(&self) -> bool {
        true
    }

    fn state(&self) -> StateFlags {
        self.view_state
    }

    fn set_state(&mut self, state: StateFlags) {
        self.view_state = state;
    }

    /// Losing focus must end any drag in progress: nothing else clears
    /// `State::DRAGGING` for a view that stops being focused (e.g. the
    /// window manager moves focus elsewhere mid-drag), and a stale
    /// `DRAGGING` flag would make a later unrelated `MouseMove` misbehave.
    fn set_focus(&mut self, focused: bool) {
        self.set_state_flag(State::FOCUSED, focused);
        if !focused {
            self.set_dragging(false);
        }
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = usize::try_from(self.core.bounds.width_clamped()).unwrap_or(0);
        if width == 0 {
            return;
        }
        // Like Spinner: no cursor, so focus borrows the selected-text colour.
        let track_attr = if self.is_focused() {
            self.map_color(INPUT_SELECTED)
        } else {
            self.map_color(INPUT_NORMAL)
        };
        let thumb_attr = self.map_color(INPUT_ARROWS);

        let mut buf = DrawBuffer::new(width);
        buf.move_char(0, TRACK, track_attr, width);
        buf.put_char(self.thumb_col(width), THUMB, thumb_attr);
        write_line_to_terminal(terminal, 0, 0, &buf);
    }

    fn handle_event(&mut self, event: &mut Event) {
        let width = usize::try_from(self.core.bounds.width_clamped()).unwrap_or(0);
        match event.what {
            EventType::MouseDown
                if event.mouse.buttons & MB_LEFT_BUTTON != 0
                    && self.extent().contains(event.mouse.pos) =>
            {
                self.set_dragging(true);
                let changed = self.set_value(self.value_at(event.mouse.pos.x, width));
                self.report(event, changed);
            }
            EventType::MouseMove => {
                // If dragging, continue to update even if the pointer leaves the track.
                if self.is_dragging() {
                    if event.mouse.buttons & MB_LEFT_BUTTON != 0 {
                        let changed = self.set_value(self.value_at(event.mouse.pos.x, width));
                        self.report(event, changed);
                    } else {
                        // Button released; end the drag.
                        self.set_dragging(false);
                        event.clear();
                    }
                }
            }
            EventType::MouseUp => {
                if self.is_dragging() {
                    self.set_dragging(false);
                    event.clear();
                }
            }
            EventType::Keyboard if self.is_focused() => {
                let target = match event.key_code {
                    KB_LEFT => self.value.saturating_sub(self.step),
                    KB_RIGHT => self.value.saturating_add(self.step),
                    KB_HOME => self.min,
                    KB_END => self.max,
                    _ => return,
                };
                let changed = self.set_value(target);
                self.report(event, changed);
            }
            _ => {}
        }
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_INPUT_LINE))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::geometry::Point;

    fn focused(min: i64, max: i64, width: i16) -> Slider {
        let mut s = Slider::new(Rect::new(0, 0, width, 1), min, max);
        s.set_focus(true);
        s
    }

    fn key(s: &mut Slider, code: u16) -> Event {
        let mut e = Event::keyboard(code);
        s.handle_event(&mut e);
        e
    }

    fn click(s: &mut Slider, x: i16) -> Event {
        let mut e = Event::nothing();
        e.what = EventType::MouseDown;
        e.mouse.pos = Point::new(x, 0);
        e.mouse.buttons = MB_LEFT_BUTTON;
        s.handle_event(&mut e);
        e
    }

    fn mouse_down(s: &mut Slider, x: i16, y: i16) -> Event {
        let mut e = Event::nothing();
        e.what = EventType::MouseDown;
        e.mouse.pos = Point::new(x, y);
        e.mouse.buttons = MB_LEFT_BUTTON;
        s.handle_event(&mut e);
        e
    }

    fn mouse_move(s: &mut Slider, x: i16, y: i16, buttons: u8) -> Event {
        let mut e = Event::nothing();
        e.what = EventType::MouseMove;
        e.mouse.pos = Point::new(x, y);
        e.mouse.buttons = buttons;
        s.handle_event(&mut e);
        e
    }

    #[test]
    fn keys_step_and_clamp() {
        let mut s = focused(0, 10, 11);
        s.set_step(3);
        assert_eq!(key(&mut s, KB_RIGHT).what, EventType::Nothing);
        assert_eq!(s.value(), 3);
        key(&mut s, KB_END);
        assert_eq!(s.value(), 10);
        key(&mut s, KB_RIGHT);
        assert_eq!(s.value(), 10);
        key(&mut s, KB_HOME);
        key(&mut s, KB_LEFT);
        assert_eq!(s.value(), 0);
    }

    #[test]
    fn a_click_sets_the_value_under_the_mouse() {
        // 11 cells over 0..=10: one value per cell.
        let mut s = focused(0, 10, 11);
        click(&mut s, 7);
        assert_eq!(s.value(), 7);
        click(&mut s, 50);
        assert_eq!(s.value(), 7, "clicks outside the view are ignored");
    }

    #[test]
    fn on_change_broadcasts_only_real_changes() {
        let mut s = focused(0, 10, 11);
        s.set_on_change(900);
        let e = key(&mut s, KB_RIGHT);
        assert_eq!((e.what, e.command), (EventType::Broadcast, 900));
        key(&mut s, KB_END);
        let e = key(&mut s, KB_RIGHT);
        assert_eq!(e.what, EventType::Nothing, "already at max");
    }

    #[test]
    fn the_thumb_tracks_the_value() {
        let mut s = focused(0, 10, 11);
        s.set_value(10);
        let mut term = crate::test_util::test_terminal(11, 1);
        s.draw(&mut term);
        assert_eq!(term.read_cell(10, 0).unwrap().ch, THUMB);
        assert_eq!(term.read_cell(0, 0).unwrap().ch, TRACK);
    }

    #[test]
    fn degenerate_ranges_do_not_panic() {
        let s = Slider::new(Rect::new(0, 0, 10, 1), 9, 2);
        assert_eq!(s.range(), (2, 9), "reversed bounds are swapped");

        for (min, max, width) in [(5, 5, 10), (0, 100, 1), (i64::MIN, i64::MAX, 20)] {
            let mut s = focused(min, max, width);
            key(&mut s, KB_END);
            key(&mut s, KB_LEFT);
            click(&mut s, width - 1);
            let mut term = crate::test_util::test_terminal(u16::try_from(width).unwrap_or(0), 1);
            s.draw(&mut term);
            let thumbs = (0..width)
                .filter(|&x| term.read_cell(x, 0).unwrap().ch == THUMB)
                .count();
            assert_eq!(
                thumbs, 1,
                "one thumb inside the view for {min}..={max} in {width}"
            );
        }
    }

    #[test]
    fn dragging_past_either_end_clamps() {
        // 11 cells over 0..=10: one value per cell.
        let mut s = focused(0, 10, 11);

        // Start a drag at x=5 (value 5).
        mouse_down(&mut s, 5, 0);
        assert_eq!(s.value(), 5);
        assert!(s.state().contains(State::DRAGGING));

        // Drag far to the right, past the track's edge, clamping to max.
        mouse_move(&mut s, 40, 3, MB_LEFT_BUTTON);
        assert_eq!(s.value(), 10, "drag to x=40 (far right) clamps to max");
        assert!(s.state().contains(State::DRAGGING));

        // Drag far to the left, past the track's edge, clamping to min.
        mouse_move(&mut s, -20, 0, MB_LEFT_BUTTON);
        assert_eq!(s.value(), 0, "drag to x=-20 (far left) clamps to min");
        assert!(s.state().contains(State::DRAGGING));

        // Release with MouseUp; end the drag.
        let mut up_event = Event::nothing();
        up_event.what = EventType::MouseUp;
        up_event.mouse.pos = Point::new(5, 0);
        s.handle_event(&mut up_event);
        assert!(!s.state().contains(State::DRAGGING));

        // A subsequent move at the same position without the button changes nothing.
        mouse_move(&mut s, 5, 0, 0);
        assert_eq!(
            s.value(),
            0,
            "after release, moves without button do nothing"
        );
        assert!(!s.state().contains(State::DRAGGING));
    }

    /// A `MouseMove` broadcast sent while dragging (not just the initial
    /// `MouseDown`) must reach sibling views. The group forwards
    /// `MouseMove`/`MouseUp` straight to the dragging child while
    /// `State::DRAGGING` is set (bypassing the usual hit-test), and that
    /// shortcut has to re-handle a resulting `Broadcast` the same way the
    /// normal positional path does, or a mid-drag `on_change` is silently
    /// dropped.
    #[test]
    fn drag_broadcasts_during_the_move_reach_siblings_not_only_on_mouse_down() {
        use crate::views::group::{Group, GroupLike};
        use std::cell::RefCell;
        use std::rc::Rc;

        /// Records every broadcast command it is handed.
        struct Spy {
            core: ViewCore,
            seen: Rc<RefCell<Vec<CommandId>>>,
        }
        impl View for Spy {
            fn core(&self) -> &ViewCore {
                &self.core
            }
            fn core_mut(&mut self) -> &mut ViewCore {
                &mut self.core
            }
            fn draw(&mut self, _terminal: &mut Terminal) {}
            fn handle_event(&mut self, event: &mut Event) {
                if event.what == EventType::Broadcast {
                    self.seen.borrow_mut().push(event.command);
                }
            }
            fn get_palette(&self) -> Option<crate::core::palette::Palette> {
                None
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        let mut group = Group::new(Rect::new(0, 0, 30, 5));
        let mut slider = Slider::new(Rect::new(2, 1, 13, 2), 0, 10);
        slider.set_on_change(900);
        group.add(slider);

        let seen = Rc::new(RefCell::new(Vec::new()));
        group.add(Spy {
            core: ViewCore {
                bounds: Rect::new(0, 3, 1, 4),
                ..ViewCore::default()
            },
            seen: Rc::clone(&seen),
        });

        group.set_focus_to(0);
        // Focusing the slider broadcasts cmReceivedFocus; not under test here.
        seen.borrow_mut().clear();

        // MouseDown at x=7 (slider-local x=5, value 5).
        let mut down = Event::nothing();
        down.what = EventType::MouseDown;
        down.mouse.pos = Point::new(7, 1);
        down.mouse.buttons = MB_LEFT_BUTTON;
        group.handle_event(&mut down);
        assert_eq!(
            *seen.borrow(),
            vec![900],
            "MouseDown already reaches the spy"
        );
        seen.borrow_mut().clear();

        // MouseMove, left button held, off the track entirely (y=4): still
        // forwarded to the slider because it is State::DRAGGING. Far to the
        // right, so the value changes (5 -> 10) and on_change fires again.
        let mut mv = Event::nothing();
        mv.what = EventType::MouseMove;
        mv.mouse.pos = Point::new(40, 4);
        mv.mouse.buttons = MB_LEFT_BUTTON;
        group.handle_event(&mut mv);
        assert_eq!(
            *seen.borrow(),
            vec![900],
            "the MouseMove broadcast during the drag must reach the spy too, not only MouseDown's"
        );
    }

    /// Losing focus mid-drag (e.g. the window manager focuses another view)
    /// must end the drag, or a later unrelated `MouseMove` with the button up
    /// would be wrongly treated as "still dragging, button released" instead
    /// of simply doing nothing.
    #[test]
    fn losing_focus_ends_a_drag() {
        let mut s = focused(0, 10, 11);
        mouse_down(&mut s, 5, 0);
        assert!(s.state().contains(State::DRAGGING));

        s.set_focus(false);
        assert!(
            !s.state().contains(State::DRAGGING),
            "losing focus must clear DRAGGING"
        );
    }

    #[test]
    fn a_drag_keeps_working_inside_a_group() {
        use crate::views::group::{Group, GroupLike};

        // Create a group and add a slider inside it.
        let mut group = Group::new(Rect::new(0, 0, 30, 5));
        let slider_id = group.add(Slider::new(Rect::new(2, 1, 13, 2), 0, 10));

        // Set focus to the slider so it receives events.
        group.set_focus_to(0);

        // Send a MouseDown event at x=7 (within the group's coordinate space).
        // The slider is at group position (2, 1), so x=7 is x=5 in slider coordinates (0..=10 range).
        let mut down = Event::nothing();
        down.what = EventType::MouseDown;
        down.mouse.pos = Point::new(7, 1);
        down.mouse.buttons = MB_LEFT_BUTTON;
        group.handle_event(&mut down);

        // Send a MouseMove far to the right (x=40), off the slider and group row (y=4).
        let mut move_right = Event::nothing();
        move_right.what = EventType::MouseMove;
        move_right.mouse.pos = Point::new(40, 4);
        move_right.mouse.buttons = MB_LEFT_BUTTON;
        group.handle_event(&mut move_right);

        // Send a MouseUp to end the drag.
        let mut up = Event::nothing();
        up.what = EventType::MouseUp;
        up.mouse.pos = Point::new(40, 4);
        group.handle_event(&mut up);

        // Read the slider back and verify its value changed to max (10).
        let slider = group
            .child_by_id_mut(slider_id)
            .expect("slider should exist")
            .as_any_mut()
            .downcast_mut::<Slider>()
            .expect("child should be a Slider");
        assert_eq!(
            slider.value(),
            10,
            "drag far right in group should clamp to max"
        );
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    #[kani::proof]
    fn proof_slider_mapping_invariants() {
        let ranges: [(i64, i64); 6] = [
            (0, 0),
            (5, 5),
            (-10, 10),
            (10, -10),
            (0, 100),
            (i64::MIN, i64::MAX),
        ];
        let r_idx: usize = kani::any();
        kani::assume(r_idx < ranges.len());
        let (min_in, max_in) = ranges[r_idx];

        let widths: [usize; 6] = [0, 1, 2, 10, 80, 200];
        let w_idx: usize = kani::any();
        kani::assume(w_idx < widths.len());
        let width = widths[w_idx];

        let val_in: i64 = kani::any();

        let mut slider = Slider::new(Rect::new(0, 0, 10, 1), min_in, max_in);
        let (lo, hi) = slider.range();
        assert!(lo <= hi);

        slider.set_value(val_in);
        assert!(slider.value() >= lo && slider.value() <= hi);

        let col = slider.thumb_col(width);
        if width == 0 {
            assert_eq!(col, 0);
        } else {
            assert!(col < width);
        }

        let c1: i16 = kani::any();
        let c2: i16 = kani::any();
        kani::assume(c1 <= c2);
        let v1 = slider.value_at(c1, width);
        let v2 = slider.value_at(c2, width);
        assert!(v1 >= lo && v1 <= hi);
        assert!(v2 >= lo && v2 <= hi);
        assert!(v1 <= v2);
    }
}
