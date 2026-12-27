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

/// The four colours a menu box is drawn with.
#[derive(Clone, Copy)]
pub(crate) struct MenuBoxColors {
    pub normal: crate::core::palette::Attr,
    pub selected: crate::core::palette::Attr,
    pub disabled: crate::core::palette::Attr,
    pub shortcut: crate::core::palette::Attr,
}

/// Width of the box for a menu, blank columns included.
///
/// Matches Borland: `getRect` in tmenubox.cpp. The width is 10 or the widest
/// row: name + 6, plus 3 for a submenu arrow or the shortcut + 2. Names count
/// characters, not bytes, and not the `~` markers.
pub(crate) fn menu_box_width(menu: &Menu) -> usize {
    let mut width = 10;
    for item in &menu.items {
        let row = match item {
            MenuItem::Regular { text, shortcut, .. } => {
                text.replace('~', "").chars().count()
                    + 6
                    + shortcut.as_ref().map_or(0, |s| s.chars().count() + 2)
            }
            MenuItem::SubMenu { text, .. } => text.replace('~', "").chars().count() + 6 + 3,
            MenuItem::Separator => 0,
        };
        width = width.max(row);
    }
    width
}

/// Draw a menu box with its top left corner at `(x, y)`, `box_width` columns
/// wide (see [`menu_box_width`]) and `menu.items.len() + 2` rows tall.
///
/// Matches Borland: `TMenuBox::draw` and `frameLine` with frameChars
/// `" ┌─┐  └─┘  │ │  ├─┤ "`. Column 0 and the last column are blank in the
/// normal colour, the frame is at columns 1 and `box_width - 2`, item text
/// starts at column 3 and the shortcut ends at `box_width - 3`. The submenu
/// arrow is at `box_width - 4`.
///
/// Shared by `MenuBox` and the drop-downs of `MenuBar`, so both always draw
/// the same.
pub(crate) fn draw_menu_box(
    terminal: &mut Terminal,
    x: i16,
    y: i16,
    box_width: usize,
    menu: &Menu,
    current: Option<usize>,
    colors: MenuBoxColors,
) {
    if box_width < 6 {
        return; // Too small to draw
    }
    let MenuBoxColors {
        normal: normal_attr,
        selected: selected_attr,
        disabled: disabled_attr,
        shortcut: shortcut_attr,
    } = colors;

    // The frame is two columns narrower than the box and drawn one in.
    let width = box_width - 2;

    let blank_edges = |terminal: &mut Terminal, row: i16| {
        let mut blank = DrawBuffer::new(1);
        blank.put_char(0, ' ', normal_attr);
        write_line_to_terminal(terminal, x, row, &blank);
        write_line_to_terminal(terminal, x + box_width as i16 - 1, row, &blank);
    };
    let edge_row = |left: char, right: char| {
        let mut buf = DrawBuffer::new(width);
        buf.put_char(0, left, normal_attr);
        for i in 1..width - 1 {
            buf.put_char(i, '─', normal_attr);
        }
        buf.put_char(width - 1, right, normal_attr);
        buf
    };

    write_line_to_terminal(terminal, x + 1, y, &edge_row('┌', '┐'));
    blank_edges(terminal, y);

    let mut row = 1;
    for (idx, item) in menu.items.iter().enumerate() {
        let is_selected = Some(idx) == current;

        let buf = match item {
            MenuItem::Separator => edge_row('├', '┤'),
            MenuItem::Regular {
                text,
                enabled,
                shortcut,
                command,
                checked,
                ..
            } => {
                // Disabled = MenuItem flag off OR command disabled globally.
                // Disabled items stay dim even when selected, so the user can
                // see the item cannot be executed. Matches Borland's distinct
                // selected-disabled colour (TMenuView::draw).
                let is_enabled = *enabled && command_set::command_enabled(*command);
                let color = if !is_enabled {
                    disabled_attr
                } else if is_selected {
                    selected_attr
                } else {
                    normal_attr
                };
                let accel_color = if !is_enabled {
                    disabled_attr
                } else if is_selected {
                    selected_attr
                } else {
                    shortcut_attr
                };

                let mut buf = DrawBuffer::new(width);
                buf.put_char(0, '│', normal_attr);
                for i in 1..width - 1 {
                    buf.put_char(i, ' ', color);
                }
                // Flag items get a check mark in the left padding column
                if checked.is_some_and(|f| f()) {
                    buf.put_char(1, '√', color);
                }
                put_menu_text(&mut buf, text, color, accel_color);

                // The shortcut ends at box_width - 3 (frame column width - 2)
                if let Some(shortcut_text) = shortcut {
                    let start = (width - 2).saturating_sub(shortcut_text.chars().count());
                    for (i, ch) in shortcut_text.chars().enumerate() {
                        if start + i < width - 1 {
                            buf.put_char(start + i, ch, color);
                        }
                    }
                }
                buf.put_char(width - 1, '│', normal_attr);
                buf
            }
            MenuItem::SubMenu { text, .. } => {
                let color = if is_selected {
                    selected_attr
                } else {
                    normal_attr
                };
                let accel_color = if is_selected {
                    selected_attr
                } else {
                    shortcut_attr
                };

                let mut buf = DrawBuffer::new(width);
                buf.put_char(0, '│', normal_attr);
                for i in 1..width - 1 {
                    buf.put_char(i, ' ', color);
                }
                put_menu_text(&mut buf, text, color, accel_color);
                // The arrow is at box_width - 4 (frame column width - 3)
                buf.put_char(width - 3, '►', color);
                buf.put_char(width - 1, '│', normal_attr);
                buf
            }
        };
        write_line_to_terminal(terminal, x + 1, y + row as i16, &buf);
        blank_edges(terminal, y + row as i16);
        row += 1;
    }

    write_line_to_terminal(terminal, x + 1, y + row as i16, &edge_row('└', '┘'));
    blank_edges(terminal, y + row as i16);
}

/// Item text from frame column 2 (box column 3), with the `~X~` accelerator
/// in `accel_color`.
fn put_menu_text(
    buf: &mut DrawBuffer,
    text: &str,
    color: crate::core::palette::Attr,
    accel_color: crate::core::palette::Attr,
) {
    let limit = buf.len();
    let mut x = 2;
    let mut in_accel = false;
    for ch in text.chars() {
        if ch == '~' {
            in_accel = !in_accel;
            continue;
        }
        if x >= limit.saturating_sub(1) {
            break;
        }
        buf.put_char(x, ch, if in_accel { accel_color } else { color });
        x += 1;
    }
}

/// The rectangle of a menu box `width` by `height` whose top-left corner is
/// wanted at `origin`, moved back inside `(0, 0)..limit` on each axis where
/// it would pass the far edge.
///
/// Matches Borland: `TMenuBox::getRect`
/// (`if (r.a.x + w < r.b.x) r.b.x = r.a.x + w; else r.a.x = r.b.x - w;`,
/// and the same for `y`), where `r.b` is the owner's size.
pub(crate) fn menu_box_rect(origin: Point, width: i16, height: i16, limit: Point) -> Rect {
    let mut r = Rect::new(origin.x, origin.y, limit.x, limit.y);
    if r.a.x + width < r.b.x {
        r.b.x = r.a.x + width;
    } else {
        r.a.x = r.b.x - width;
    }
    if r.a.y + height < r.b.y {
        r.b.y = r.a.y + height;
    } else {
        r.a.y = r.b.y - height;
    }
    r
}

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
    /// The bounds will be adjusted to fit the menu content: `position` is the
    /// box's top-left corner (its blank column; the frame is one column in).
    /// [`execute`](Self::execute) moves the box back on screen where it would
    /// pass the right or bottom edge, as Borland's `TMenuBox::getRect`.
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
    /// Matches Borland: `getRect()` in tmenubox.cpp, see [`menu_box_width`].
    fn calculate_bounds(position: Point, menu: &Menu) -> Rect {
        let width = menu_box_width(menu);
        let height = menu.items.len() + 2; // Top and bottom borders
        Rect::new(
            position.x,
            position.y,
            position.x + width as i16,
            position.y + height as i16,
        )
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
        // Keep the box on screen (Borland: TMenuBox::getRect against the
        // owner's size, here the whole screen).
        let (width, height) = terminal.size();
        self.core.bounds = menu_box_rect(
            self.core.bounds.a,
            self.core.bounds.width(),
            self.core.bounds.height(),
            Point::new(width, height),
        );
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
        let Some(menu) = self.menu_state.get_menu() else {
            return;
        };
        let colors = MenuBoxColors {
            normal: self.map_color(MENU_NORMAL),
            selected: self.map_color(MENU_SELECTED),
            disabled: self.map_color(MENU_DISABLED),
            shortcut: self.map_color(MENU_SHORTCUT),
        };
        draw_menu_box(
            terminal,
            0,
            0,
            box_width,
            menu,
            self.menu_state.current,
            colors,
        );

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
        assert_eq!(menubox.bounds().width(), 13 + 6);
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

    /// Matches Borland: `TMenuBox::getRect` moves a box that would pass the
    /// owner's right or bottom edge back on screen.
    #[test]
    fn execute_keeps_the_box_on_screen() {
        let mut terminal = crate::test_util::test_terminal(30, 10);
        let menu = MenuBuilder::new()
            .item_key("~O~pen", 100, "F3")
            .item_key("E~x~it", 101, "Alt+X")
            .build();
        let mut menubox = MenuBox::new(Point::new(25, 8), menu);
        let w = menubox.bounds().width();
        terminal
            .event_injector()
            .send(Event::keyboard(crate::core::event::KB_ESC))
            .unwrap();
        assert_eq!(menubox.execute(&mut terminal), 0);
        assert_eq!(menubox.bounds(), Rect::new(30 - w, 10 - 4, 30, 10));
        let top: String = (30 - w..30)
            .map(|x| terminal.read_cell(x, 6).map_or('?', |c| c.ch))
            .collect();
        assert!(top.starts_with(" ┌─") && top.ends_with("─┐ "), "{top:?}");
    }

    #[test]
    fn a_letter_runs_its_item() {
        const FIRST: CommandId = 533;
        const SECOND: CommandId = 534;
        command_set::enable_command(FIRST);
        command_set::enable_command(SECOND);
        let menu = MenuBuilder::new()
            .item("~F~irst", FIRST)
            .item("~S~econd", SECOND)
            .build();
        let mut menubox = MenuBox::new(Point::new(0, 0), menu);

        let mut event = Event::text('s');
        menubox.handle_event(&mut event);
        assert_eq!(event.what, EventType::Command);
        assert_eq!(event.command, SECOND);

        command_set::disable_command(FIRST);
        let mut event = Event::text('f');
        menubox.handle_event(&mut event);
        assert_eq!(event.what, EventType::Nothing, "a disabled command");
    }
}
