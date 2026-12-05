// (C) 2025 - Enzo Lombardi

//! Label view - static text display with optional linked control focus.

use super::view::{View, ViewCore, ViewId, write_line_to_terminal};
use crate::core::command::{CM_RECEIVED_FOCUS, CM_RELEASED_FOCUS};
use crate::core::draw::DrawBuffer;
use crate::core::event::{Event, EventType};
use crate::core::geometry::Rect;
use crate::core::palette::{LABEL_NORMAL, LABEL_SELECTED, LABEL_SHORTCUT, LABEL_SHORTCUT_SELECTED};
use crate::core::state::Options;
use crate::core::state::State;
use crate::terminal::Terminal;

pub struct Label {
    core: ViewCore,
    text: String,
    link: Option<ViewId>, // ID of linked control
    /// Drawn in the error colour: its field holds an invalid value.
    error: bool,
    /// Lit while the linked view has the focus.
    /// Matches Borland: `TLabel::light`
    light: bool,
}

impl Label {
    pub fn new(bounds: Rect, text: &str) -> Self {
        Self {
            core: ViewCore {
                bounds,
                palette_chain: None,
                state: State::empty(),
                options: Options::POST_PROCESS, // Labels need PostProcess to handle keyboard shortcuts
                ..ViewCore::default()
            },
            text: text.to_string(),
            link: None,
            error: false,
            light: false,
        }
    }

    /// Set the linked control by its `ViewId`
    /// Matches Borland: `TLabel` constructor takes `TView`* aLink parameter
    /// When label is clicked, focus transfers to the linked control
    pub fn set_link(&mut self, view_id: ViewId) {
        self.link = Some(view_id);
    }

    /// The label text, including any `~` hotkey markers.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replace the label text.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    /// Mark the label as naming a field with an invalid value: it is drawn in
    /// red until cleared.
    pub fn set_error(&mut self, error: bool) {
        self.error = error;
    }

    /// Whether the label is drawn lit, i.e. its link holds the focus.
    #[cfg(test)]
    pub(crate) fn is_lit(&self) -> bool {
        self.light
    }

    /// Whether the label is marked as naming an invalid field.
    pub fn is_error(&self) -> bool {
        self.error
    }

    /// Extract the hotkey character from the label text
    /// Returns the uppercase character following the first '~', or None if no hotkey
    /// Matches Borland: `hotKey()` function
    fn get_hotkey(&self) -> Option<char> {
        let mut chars = self.text.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                // Next character is the hotkey
                if let Some(hotkey) = chars.next() {
                    return Some(hotkey.to_uppercase().next().unwrap_or(hotkey));
                }
            }
        }
        None
    }
}

impl View for Label {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;
        let mut buf = DrawBuffer::new(width);

        // Matches Borland: TLabel::draw
        // lit: getColor(0x0402), otherwise getColor(0x0301)
        let (normal_index, shortcut_index) = if self.light {
            (LABEL_SELECTED, LABEL_SHORTCUT_SELECTED)
        } else {
            (LABEL_NORMAL, LABEL_SHORTCUT)
        };
        let mut normal_attr = self.map_color(normal_index);
        let mut shortcut_attr = self.map_color(shortcut_index);
        if self.error {
            // Keep the background, so the label still sits on its dialog.
            normal_attr.fg = crate::core::palette::TvColor::Red;
            shortcut_attr.fg = crate::core::palette::TvColor::Red;
        }

        buf.move_char(0, ' ', normal_attr, width);
        buf.move_str_with_shortcut(1, &self.text, normal_attr, shortcut_attr);

        write_line_to_terminal(terminal, 0, 0, &buf);
    }

    fn handle_event(&mut self, event: &mut Event) {
        // Light up while the linked view has the focus.
        // Matches Borland: TLabel::handleEvent (cmReceivedFocus, cmReleasedFocus)
        if event.what == EventType::Broadcast
            && (event.command == CM_RECEIVED_FOCUS || event.command == CM_RELEASED_FOCUS)
            && self
                .link
                .is_some_and(|link| link.as_u16() == event.key_code)
        {
            self.light = event.command == CM_RECEIVED_FOCUS;
            // Broadcasts stay uncleared: other views may want them.
        }
        // Labels handle keyboard shortcuts in PostProcess phase
        // Matches Borland: TLabel::handleEvent() with ofPostProcess flag
        if event.what == EventType::Keyboard {
            // Check if we have a linked control and a hotkey
            if let (Some(link_id), Some(hotkey)) = (self.link, self.get_hotkey()) {
                // Alt plus the `~` letter (Borland: getAltCode)
                if crate::core::event::alt_code(hotkey) == Some(event.key_code) {
                    // Hotkey matched! Transform event to a broadcast with the
                    // label's linked ViewId. Group::handle_event processes
                    // FocusLink broadcasts by calling focus_by_view_id().
                    // This safely replaces the old unsafe owner cast to &mut Group.
                    event.what = crate::core::event::EventType::Broadcast;
                    event.command = crate::core::command::CM_FOCUS_LINK;
                    event.key_code = link_id.as_u16();
                }
            }
        }
    }

    /// Return the linked control `ViewId` for this label
    /// Matches Borland: `TLabel::link` field
    fn label_link(&self) -> Option<ViewId> {
        self.link
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_LABEL))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Builder for creating labels with a fluent API.
pub struct LabelBuilder {
    bounds: Option<Rect>,
    text: Option<String>,
    link: Option<ViewId>,
}

impl LabelBuilder {
    pub fn new() -> Self {
        Self {
            bounds: None,
            text: None,
            link: None,
        }
    }

    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    #[must_use]
    pub fn link(mut self, view_id: ViewId) -> Self {
        self.link = Some(view_id);
        self
    }

    pub fn build(self) -> Label {
        let bounds = self.bounds.expect("Label bounds must be set");
        let text = self.text.expect("Label text must be set");
        let mut label = Label::new(bounds, &text);
        if let Some(link) = self.link {
            label.link = Some(link);
        }
        label
    }

    pub fn build_boxed(self) -> Box<Label> {
        Box::new(self.build())
    }
}

impl Default for LabelBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::palette::TvColor;
    use crate::test_util::test_terminal;

    #[test]
    fn the_text_starts_on_the_second_column() {
        let mut t = crate::test_util::test_terminal(20, 1);
        let mut label = Label::new(Rect::new(0, 0, 10, 1), "~N~ame");
        label.draw(&mut t);
        let row: String = (0..6).map(|x| t.read_cell(x, 0).unwrap().ch).collect();
        assert_eq!(row, " Name ");
    }

    #[test]
    fn the_label_lights_while_its_field_has_the_focus() {
        use crate::core::palette::LABEL_SELECTED;
        let field = ViewId::from_u16(7);
        let mut label = Label::new(Rect::new(0, 0, 10, 1), "~N~ame");
        label.set_link(field);
        let mut t = crate::test_util::test_terminal(20, 1);
        let attr = |label: &mut Label, t: &mut Terminal| {
            label.draw(t);
            t.read_cell(2, 0).unwrap().attr // the 'a' of "Name"
        };
        let dark = attr(&mut label, &mut t);
        let mut e = Event::broadcast(CM_RECEIVED_FOCUS);
        e.key_code = field.as_u16();
        label.handle_event(&mut e);
        let lit = attr(&mut label, &mut t);
        assert_ne!(dark, lit);
        assert_eq!(lit, label.map_color(LABEL_SELECTED));
        let mut e = Event::broadcast(CM_RELEASED_FOCUS);
        e.key_code = field.as_u16();
        label.handle_event(&mut e);
        assert_eq!(attr(&mut label, &mut t), dark);
    }

    #[test]
    fn an_error_label_is_drawn_in_red_and_a_clear_one_is_not() {
        use crate::views::GroupLike;
        use crate::views::dialog::Dialog;
        let mut terminal = test_terminal(40, 10);
        let mut dialog = Dialog::new(Rect::new(0, 0, 30, 6), "T");
        let label = dialog.add_typed(Label::new(Rect::new(0, 0, 10, 1), "~N~ame"));
        // The label's second letter, one row and column inside the frame.
        let cell = |terminal: &Terminal| terminal.read_cell(2, 1).unwrap().attr;

        terminal.draw_view(&mut dialog);
        let normal = cell(&terminal);
        assert_ne!(normal.fg, TvColor::Red, "a dialog's label is not red");

        dialog.get_mut(label).unwrap().set_error(true);
        assert!(dialog.get(label).unwrap().is_error());
        terminal.draw_view(&mut dialog);
        let red = cell(&terminal);
        assert_eq!(red.fg, TvColor::Red);
        assert_eq!(red.bg, normal.bg, "the background is kept");

        dialog.get_mut(label).unwrap().set_error(false);
        terminal.draw_view(&mut dialog);
        assert_eq!(cell(&terminal), normal);
    }

    use crate::views::GroupLike;

    /// The attribute of the "a" in the label "Name" and its column.
    fn name_cell(app: &crate::app::Application) -> (i16, crate::core::palette::Attr) {
        let (x, y) = (0..24_i16)
            .flat_map(|y| (0..60_i16).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let at = |dx: i16| app.terminal.read_cell(x + dx, y).map(|c| c.ch);
                [at(0), at(1), at(2), at(3)] == [Some('N'), Some('a'), Some('m'), Some('e')]
            })
            .expect("the label is on screen");
        (x, app.terminal.read_cell(x + 1, y).unwrap().attr)
    }

    #[test]
    fn the_label_is_lit_while_its_field_has_the_focus_and_dark_after_tab() {
        let mut app =
            crate::app::Application::with_terminal(crate::test_util::test_terminal(60, 24));
        let mut dialog = crate::views::dialog::Dialog::new(Rect::new(2, 2, 50, 10), "Form");
        let mut label = Label::new(Rect::new(1, 1, 10, 2), "~N~ame");
        let name = dialog.add_typed(crate::views::input_line::InputLine::new(
            Rect::new(12, 1, 40, 2),
            30,
        ));
        dialog.add_typed(crate::views::input_line::InputLine::new(
            Rect::new(12, 3, 40, 4),
            30,
        ));
        label.set_link(name.id());
        dialog.add(Box::new(label));
        app.desktop.add(Box::new(dialog));
        app.draw();

        let (_, lit) = name_cell(&app);

        let injector = app.terminal.event_injector();
        let tab = |app: &mut crate::app::Application| {
            injector
                .send(Event::keyboard(crate::core::event::KB_TAB))
                .unwrap();
            let event = app
                .terminal
                .poll_event(std::time::Duration::from_millis(10))
                .unwrap()
                .expect("the injected Tab");
            app.step(&mut (), Some(event));
            app.draw();
        };

        tab(&mut app);
        let (_, dark) = name_cell(&app);
        assert_ne!(lit, dark, "tabbing away puts the label out");

        tab(&mut app);
        let (_, back) = name_cell(&app);
        assert_eq!(back, lit, "tabbing back lights it again");
    }
}
