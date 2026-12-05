// (C) 2025 - Enzo Lombardi

//! `MenuBox` view - popup menu container for dropdown menus.
// MenuBox - Popup menu container
//
// Matches Borland: TMenuBox (menubox.h, tmenubox.cc)
//
// A MenuBox is a popup/dropdown menu that displays menu items in a
// vertical list with borders and optional shadows.
//
// Borland inheritance: TView → TMenuView → TMenuBox
// Rust composition: View + MenuViewer → MenuBox

use super::menu_viewer::{MenuViewer, MenuViewerState};
use super::view::{View, ViewCore, write_line_to_terminal};
use crate::core::command::CommandId;
use crate::core::command_set;
use crate::core::draw::DrawBuffer;
use crate::core::event::{Event, EventType, KB_ENTER, KB_ESC, KB_ESC_ESC, MB_LEFT_BUTTON};
use crate::core::geometry::{Point, Rect};
use crate::core::menu_data::{Menu, MenuItem};
use crate::core::state::State;
use crate::terminal::Terminal;

// MenuBox palette indices (same as MenuBar - matches Borland TMenuView)
const MENU_NORMAL: u8 = 1; // Normal item text
const MENU_SELECTED: u8 = 2; // Selected item text
const MENU_DISABLED: u8 = 3; // Disabled item text
const MENU_SHORTCUT: u8 = 4; // Shortcut/accelerator text

/// `MenuBox` - Popup menu container
///
/// Displays a vertical menu with borders, shadows, and selection highlighting.
/// Matches Borland: `TMenuBox`
pub struct MenuBox {
    core: ViewCore,
    menu_state: MenuViewerState,
    mouse_down_in_menu: bool, // Track if MouseDown occurred in this menu
}

impl MenuBox {
    /// Create a new menu box
    ///
    /// Matches Borland: TMenuBox(bounds, menu, parentMenu)
    ///
    /// The bounds will be adjusted to fit the menu content.
    pub fn new(position: Point, menu: Menu) -> Self {
        // Calculate required size for menu
        let bounds = Self::calculate_bounds(position, &menu);

        Self {
            core: ViewCore {
                bounds,
                state: State::SHADOW, // MenuBox has shadow by default
                palette_chain: None,
                ..ViewCore::default()
            },
            menu_state: MenuViewerState::with_menu(menu),
            mouse_down_in_menu: false,
        }
    }

    /// Calculate bounds for menu based on content
    ///
    /// Matches Borland: `getRect()` in tmenubox.cc
    fn calculate_bounds(position: Point, menu: &Menu) -> Rect {
        let mut width = 10; // Minimum width
        let mut height = 2; // Top and bottom borders

        // Calculate maximum width needed
        for item in &menu.items {
            let item_width = match item {
                MenuItem::Regular { text, shortcut, .. } => {
                    let text_len = text.replace('~', "").chars().count();
                    let shortcut_len = shortcut.as_ref().map_or(0, |s| s.chars().count() + 2);
                    text_len + shortcut_len + 6 // Padding
                }
                MenuItem::SubMenu { text, .. } => {
                    let text_len = text.replace('~', "").chars().count();
                    text_len + 6 + 3 // Padding + submenu arrow
                }
                MenuItem::Separator => 4, // Just borders
            };
            width = width.max(item_width);
            height += 1;
        }

        // Matches Borland: TMenuBox::getRect. The box is two columns wider
        // than its frame, for the blank column outside each side.
        let width = width + 2;
        Rect::new(
            position.x,
            position.y,
            position.x + width as i16,
            position.y + height as i16,
        )
    }

    /// The blank column on each side of a row. Matches Borland:
    /// `TMenuBox::frameLine` (`moveBuf(0, ..., cNormal, 2)`).
    fn draw_blank_edges(
        terminal: &mut Terminal,
        y: i16,
        box_width: usize,
        attr: crate::core::palette::Attr,
    ) {
        let mut blank = DrawBuffer::new(1);
        blank.put_char(0, ' ', attr);
        write_line_to_terminal(terminal, 0, y, &blank);
        write_line_to_terminal(terminal, box_width as i16 - 1, y, &blank);
    }

    /// Get the command from the currently selected item
    pub fn get_selected_command(&self) -> Option<CommandId> {
        self.menu_state
            .get_current_item()
            .and_then(super::super::core::menu_data::MenuItem::command)
    }

    /// Execute the menu modally
    ///
    /// Matches Borland: `TMenuView::execute()`
    /// Returns the selected command, or 0 if cancelled. The cursor is hidden
    /// while the menu is up and put back when it closes.
    pub fn execute(&mut self, terminal: &mut Terminal) -> CommandId {
        terminal.with_cursor_hidden(|terminal| self.run(terminal))
    }

    /// The loop behind [`execute`](Self::execute).
    fn run(&mut self, terminal: &mut Terminal) -> CommandId {
        loop {
            // Nothing owns this popup, so it pushes its own origin and
            // translates the raw screen events itself.
            terminal.push_origin(self.core.bounds.a);
            self.draw(terminal);
            terminal.pop_origin();
            let _ = terminal.flush();

            // Get event
            if let Ok(Some(mut event)) = terminal.poll_event(std::time::Duration::from_millis(50)) {
                let origin = self.core.bounds.a;
                event.mouse.pos.x -= origin.x;
                event.mouse.pos.y -= origin.y;
                self.handle_event(&mut event);

                // Check for selection or cancellation
                match event.what {
                    EventType::Command => {
                        // Command event - return the command
                        return event.command;
                    }
                    EventType::Nothing => {
                        // Event was handled, continue
                    }
                    _ => {
                        // Other events - continue
                    }
                }
            }
        }
    }
}

impl View for MenuBox {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let box_width = self.core.bounds.width_clamped() as usize;
        let height = self.core.bounds.height_clamped() as usize;

        if height < 2 || box_width < 6 {
            return; // Too small to draw
        }

        let Some(menu) = self.menu_state.get_menu() else {
            return;
        };

        // Matches Borland: `TMenuBox::frameLine`. Column 0 and the last column
        // are blank, so the frame is two columns narrower than the box and
        // drawn one column in.
        let width = box_width - 2;
        let normal_attr = self.map_color(MENU_NORMAL);
        let selected_attr = self.map_color(MENU_SELECTED);
        let disabled_attr = self.map_color(MENU_DISABLED);
        let shortcut_attr = self.map_color(MENU_SHORTCUT);

        // Draw top border
        let mut buf = DrawBuffer::new(width);
        buf.put_char(0, '┌', normal_attr);
        for i in 1..width - 1 {
            buf.put_char(i, '─', normal_attr);
        }
        buf.put_char(width - 1, '┐', normal_attr);
        write_line_to_terminal(terminal, 1, 0, &buf);
        Self::draw_blank_edges(terminal, 0, box_width, normal_attr);

        // Draw menu items
        let mut y = 1;
        for (idx, item) in menu.items.iter().enumerate() {
            if y >= height - 1 {
                break; // No more room
            }

            let mut buf = DrawBuffer::new(width);
            let is_selected = Some(idx) == self.menu_state.current;

            match item {
                MenuItem::Separator => {
                    // Draw separator line
                    buf.put_char(0, '├', normal_attr);
                    for i in 1..width - 1 {
                        buf.put_char(i, '─', normal_attr);
                    }
                    buf.put_char(width - 1, '┤', normal_attr);
                }
                MenuItem::Regular {
                    text,
                    enabled,
                    shortcut,
                    command,
                    checked,
                    ..
                } => {
                    // Disabled = MenuItem flag off OR command disabled globally
                    let is_enabled = *enabled && command_set::command_enabled(*command);
                    // Disabled items stay dim even when selected, so the user
                    // can see the item cannot be executed. Matches Borland's
                    // distinct selected-disabled color (TMenuView::draw);
                    // menu_bar.rs draws disabled items the same way.
                    let color = if !is_enabled {
                        disabled_attr
                    } else if is_selected {
                        selected_attr
                    } else {
                        normal_attr
                    };

                    // Left border
                    buf.put_char(0, '│', normal_attr);

                    // Fill with spaces
                    for i in 1..width - 1 {
                        buf.put_char(i, ' ', color);
                    }

                    // Flag items get a check mark in the left padding column
                    if checked.is_some_and(|f| f()) {
                        buf.put_char(1, '√', color);
                    }

                    // Draw text with accelerator highlighting
                    let mut x = 2;
                    let mut chars = text.chars();
                    while let Some(ch) = chars.next() {
                        if ch == '~' {
                            // Read accelerator
                            if let Some(accel_ch) = chars.next() {
                                if accel_ch == '~' {
                                    break; // End of accelerator
                                }
                                let accel_color = if is_selected {
                                    selected_attr
                                } else {
                                    shortcut_attr
                                };
                                buf.put_char(x, accel_ch, accel_color);
                                x += 1;
                            }
                        } else {
                            buf.put_char(x, ch, color);
                            x += 1;
                        }
                    }

                    // Draw shortcut right-aligned
                    if let Some(shortcut_text) = shortcut {
                        let shortcut_x = width - shortcut_text.chars().count() - 2;
                        for (i, ch) in shortcut_text.chars().enumerate() {
                            buf.put_char(shortcut_x + i, ch, shortcut_attr);
                        }
                    }

                    // Right border
                    buf.put_char(width - 1, '│', normal_attr);
                }
                MenuItem::SubMenu { text, .. } => {
                    let color = if is_selected {
                        selected_attr
                    } else {
                        normal_attr
                    };

                    // Left border
                    buf.put_char(0, '│', normal_attr);

                    // Fill with spaces
                    for i in 1..width - 1 {
                        buf.put_char(i, ' ', color);
                    }

                    // Draw text
                    let mut x = 2;
                    let mut chars = text.chars();
                    while let Some(ch) = chars.next() {
                        if ch == '~' {
                            if let Some(accel_ch) = chars.next() {
                                if accel_ch == '~' {
                                    break;
                                }
                                let accel_color = if is_selected {
                                    selected_attr
                                } else {
                                    shortcut_attr
                                };
                                buf.put_char(x, accel_ch, accel_color);
                                x += 1;
                            }
                        } else {
                            buf.put_char(x, ch, color);
                            x += 1;
                        }
                    }

                    // Draw submenu arrow
                    buf.put_char(width - 2, '►', color);

                    // Right border
                    buf.put_char(width - 1, '│', normal_attr);
                }
            }

            write_line_to_terminal(terminal, 1, y as i16, &buf);
            Self::draw_blank_edges(terminal, y as i16, box_width, normal_attr);
            y += 1;
        }

        // Draw bottom border
        let mut buf = DrawBuffer::new(width);
        buf.put_char(0, '└', normal_attr);
        for i in 1..width - 1 {
            buf.put_char(i, '─', normal_attr);
        }
        buf.put_char(width - 1, '┘', normal_attr);
        write_line_to_terminal(terminal, 1, y as i16, &buf);
        Self::draw_blank_edges(terminal, y as i16, box_width, normal_attr);

        // Draw shadow
        if self.core.state.contains(State::SHADOW) {
            self.draw_shadow(terminal);
        }
    }

    fn handle_event(&mut self, event: &mut Event) {
        // Try standard menu navigation first
        if self.handle_menu_event(event) {
            return;
        }

        // Handle MenuBox-specific events
        match event.what {
            EventType::Keyboard => {
                match event.key_code {
                    KB_ENTER => {
                        // Activate current item
                        if let Some(item) = self.menu_state.get_current_item() {
                            match item {
                                MenuItem::Regular {
                                    command,
                                    enabled: true,
                                    ..
                                    // Also require the command to be enabled in the
                                    // global command set (matches menu_bar.rs).
                                } if command_set::command_enabled(*command) => {
                                    *event = Event::command(*command);
                                }
                                _ => {
                                    event.clear();
                                }
                            }
                        }
                    }
                    KB_ESC | KB_ESC_ESC => {
                        // Cancel menu - return 0 to signal cancellation
                        *event = Event::command(0);
                    }
                    _ => {}
                }
            }
            EventType::MouseDown => {
                let mouse_pos = event.mouse.pos;

                if event.mouse.buttons & MB_LEFT_BUTTON != 0 {
                    // Check if clicked outside menu - cancel
                    if !self.extent().contains(mouse_pos) {
                        *event = Event::command(0); // Cancel
                        return;
                    }

                    // Mark that mouse down occurred in this menu
                    self.mouse_down_in_menu = true;

                    // Track which item is under the mouse
                    if let Some(menu) = self.menu_state.get_menu() {
                        for (idx, _item) in menu.items.iter().enumerate() {
                            let item_rect = self.get_item_rect(idx);
                            if item_rect.contains(mouse_pos) {
                                // Update selection to clicked item
                                self.menu_state.current = Some(idx);
                                break;
                            }
                        }
                    }
                    event.clear();
                }
            }
            EventType::MouseUp => {
                let mouse_pos = event.mouse.pos;

                if event.mouse.buttons & MB_LEFT_BUTTON != 0 {
                    // Check if clicked outside menu - cancel
                    if !self.extent().contains(mouse_pos) {
                        *event = Event::command(0); // Cancel
                        return;
                    }
                }

                // Only execute if there was a corresponding MouseDown in this menu
                if self.mouse_down_in_menu {
                    // Execute the currently selected item on mouse up
                    if let Some(MenuItem::Regular {
                        command,
                        enabled: true,
                        ..
                    }) = self.menu_state.get_current_item()
                    {
                        // Also require the command to be enabled in the
                        // global command set (matches menu_bar.rs).
                        if command_set::command_enabled(*command) {
                            *event = Event::command(*command);
                            return;
                        }
                    }
                }
                event.clear();
            }
            _ => {}
        }
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_MENU_BAR))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl MenuViewer for MenuBox {
    fn menu_state(&self) -> &MenuViewerState {
        &self.menu_state
    }

    fn menu_state_mut(&mut self) -> &mut MenuViewerState {
        &mut self.menu_state
    }

    fn get_item_rect(&self, item_index: usize) -> Rect {
        // Items start at y=1 (after top border)
        // Each item is 1 row tall
        // Matches Borland: `TMenuBox::getItemRect`, Rect(2, y, size.x - 2, y + 1)
        Rect::new(
            2,
            1 + item_index as i16,
            self.extent().b.x - 2,
            2 + item_index as i16,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::menu_data::MenuBuilder;

    #[test]
    fn test_menubox_creation() {
        let menu = MenuBuilder::new()
            .item("~O~pen", 100)
            .item("~S~ave", 101)
            .build();

        let menubox = MenuBox::new(Point::new(10, 5), menu);

        assert_eq!(menubox.bounds().a.x, 10);
        assert_eq!(menubox.bounds().a.y, 5);
        assert!(menubox.bounds().width() >= 10); // At least minimum width
        assert_eq!(menubox.bounds().height(), 4); // 2 items + 2 borders
    }

    /// The box is as wide as its text in characters, not bytes.
    #[test]
    fn test_menubox_width_counts_characters() {
        let menu = MenuBuilder::new().item("~C~onfiguración", 100).build();
        let menubox = MenuBox::new(Point::new(0, 0), menu);
        assert_eq!(menubox.bounds().width(), 13 + 6 + 2);
    }

    #[test]
    fn test_menubox_with_separators() {
        let menu = MenuBuilder::new()
            .item("Item 1", 100)
            .separator()
            .item("Item 2", 101)
            .build();

        let menubox = MenuBox::new(Point::new(0, 0), menu);

        assert_eq!(menubox.bounds().height(), 5); // 2 items + 1 separator + 2 borders
    }

    #[test]
    fn test_menubox_get_item_rect() {
        let menu = MenuBuilder::new()
            .item("Item 1", 100)
            .item("Item 2", 101)
            .build();

        let menubox = MenuBox::new(Point::new(10, 5), menu);

        // Item rectangles are in the box's own space, wherever it sits
        let rect0 = menubox.get_item_rect(0);
        assert_eq!(rect0.a.y, 1); // border

        let rect1 = menubox.get_item_rect(1);
        assert_eq!(rect1.a.y, 2); // border + item
    }

    #[test]
    fn test_menubox_enter_ignores_globally_disabled_command() {
        // Item enabled at the MenuItem level, but the command is disabled in
        // the global command set - Enter must not execute it.
        const TEST_CMD: CommandId = 530;
        command_set::disable_command(TEST_CMD);

        let menu = MenuBuilder::new().item("~T~est", TEST_CMD).build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);

        let mut event = Event::keyboard(KB_ENTER);
        menubox.handle_event(&mut event);

        assert_ne!(
            event.what,
            EventType::Command,
            "globally disabled menu command must not execute"
        );
    }

    #[test]
    fn test_menubox_mouse_up_ignores_globally_disabled_command() {
        const TEST_CMD: CommandId = 531;
        command_set::disable_command(TEST_CMD);

        let menu = MenuBuilder::new().item("~T~est", TEST_CMD).build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);

        let item_pos = menubox.get_item_rect(0).a;
        let mut down = Event::mouse(EventType::MouseDown, item_pos, MB_LEFT_BUTTON, false);
        menubox.handle_event(&mut down);
        let mut up = Event::mouse(EventType::MouseUp, item_pos, MB_LEFT_BUTTON, false);
        menubox.handle_event(&mut up);

        assert_ne!(
            up.what,
            EventType::Command,
            "globally disabled menu command must not execute on click"
        );
    }

    #[test]
    fn test_menubox_enter_executes_enabled_command() {
        const TEST_CMD: CommandId = 532;
        command_set::enable_command(TEST_CMD);

        let menu = MenuBuilder::new().item("~T~est", TEST_CMD).build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);

        let mut event = Event::keyboard(KB_ENTER);
        menubox.handle_event(&mut event);

        assert_eq!(event.what, EventType::Command);
        assert_eq!(event.command, TEST_CMD);
    }

    #[test]
    fn test_menubox_selection() {
        let menu = MenuBuilder::new()
            .item("Item 1", 100)
            .item("Item 2", 101)
            .build();

        let mut menubox = MenuBox::new(Point::new(0, 0), menu);

        assert_eq!(menubox.current_item(), Some(0));

        menubox.menu_state_mut().select_next();
        assert_eq!(menubox.current_item(), Some(1));

        assert_eq!(menubox.get_selected_command(), Some(101));
    }

    fn row_text(terminal: &Terminal, y: i16, w: i16) -> String {
        (0..w)
            .map(|x| terminal.read_cell(x, y).map_or('?', |c| c.ch))
            .collect()
    }

    /// Matches Borland: `TMenuBox::frameLine` with frameChars
    /// `" ┌─┐  └─┘  │ │  ├─┤ "`.
    #[test]
    fn box_has_blank_columns_outside_the_frame() {
        let mut terminal = crate::test_util::test_terminal(40, 10);
        let menu = MenuBuilder::new()
            .item_key("~O~pen", 100, "F3")
            .separator()
            .item_key("E~x~it", 101, "Alt+X")
            .build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);
        crate::views::view::draw_child(&mut terminal, &mut menubox);
        let w = menubox.bounds().width();

        let top = row_text(&terminal, 0, w);
        assert!(top.starts_with(" ┌─") && top.ends_with("─┐ "), "{top:?}");
        let open = row_text(&terminal, 1, w);
        assert!(
            open.starts_with(" │ Open") && open.ends_with("F3 │ "),
            "{open:?}"
        );
        let sep = row_text(&terminal, 2, w);
        assert!(sep.starts_with(" ├─") && sep.ends_with("─┤ "), "{sep:?}");
        let bottom = row_text(&terminal, 4, w);
        assert!(
            bottom.starts_with(" └─") && bottom.ends_with("─┘ "),
            "{bottom:?}"
        );
        // Row 3 is not the selected item.
        let normal = terminal.read_cell(2, 3).unwrap().attr;
        assert_eq!(terminal.read_cell(0, 1).unwrap().attr, normal);
        assert_eq!(terminal.read_cell(w - 1, 1).unwrap().attr, normal);
    }

    /// Matches Borland: `TMenuBox::getItemRect` is Rect(2, y, size.x - 2, y + 1).
    #[test]
    fn click_on_item_text_selects_it_and_blank_column_selects_nothing() {
        let menu = MenuBuilder::new()
            .item("Item 1", 100)
            .item("Item 2", 101)
            .build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);
        let w = menubox.bounds().width();

        for x in [0, 1, w - 2, w - 1] {
            let mut e = Event::mouse(
                EventType::MouseDown,
                Point::new(x, 2),
                MB_LEFT_BUTTON,
                false,
            );
            menubox.handle_event(&mut e);
            assert_eq!(menubox.current_item(), Some(0), "click at column {x}");
        }
        let mut e = Event::mouse(
            EventType::MouseDown,
            Point::new(3, 2),
            MB_LEFT_BUTTON,
            false,
        );
        menubox.handle_event(&mut e);
        assert_eq!(menubox.current_item(), Some(1));
    }
}
