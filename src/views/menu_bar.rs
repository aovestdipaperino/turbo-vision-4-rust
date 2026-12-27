// (C) 2025 - Enzo Lombardi

//! `MenuBar` view - horizontal top menu bar with dropdown submenus.
// MenuBar - Horizontal menu bar
//
// Matches Borland: TMenuBar (menubar.h, tmenubar.cc)
//
// A MenuBar displays a horizontal bar of menu items at the top of the screen.
// Clicking on a menu opens a dropdown with that menu's items.
//
// Borland inheritance: TView → TMenuView → TMenuBar
// Rust composition: View + MenuViewer → MenuBar

use super::menu_box::{MenuBox, MenuBoxColors, draw_menu_box, menu_box_rect, menu_box_width};
use super::menu_viewer::{MenuViewer, MenuViewerState};
use super::view::{View, ViewCore, write_line_to_terminal};
use crate::core::command_set;
use crate::core::draw::DrawBuffer;
use crate::core::event::{
    Event, EventType, KB_ALT_A, KB_ALT_B, KB_ALT_C, KB_ALT_D, KB_ALT_E, KB_ALT_F, KB_ALT_G,
    KB_ALT_H, KB_ALT_I, KB_ALT_J, KB_ALT_K, KB_ALT_L, KB_ALT_M, KB_ALT_N, KB_ALT_O, KB_ALT_P,
    KB_ALT_Q, KB_ALT_R, KB_ALT_S, KB_ALT_T, KB_ALT_U, KB_ALT_V, KB_ALT_W, KB_ALT_X, KB_ALT_Y,
    KB_ALT_Z, KB_ENTER, KB_ESC, KB_ESC_ESC, KB_F10, KB_LEFT, KB_RIGHT, KeyCode, MB_LEFT_BUTTON,
};
use crate::core::geometry::{Point, Rect};
use crate::core::menu_data::{Menu, MenuItem};
use crate::core::state::State;
use crate::terminal::Terminal;

// MenuBar palette indices (matches Borland TMenuView)
const MENU_NORMAL: u8 = 1; // Normal item text
const MENU_SELECTED: u8 = 2; // Selected item text
const MENU_DISABLED: u8 = 3; // Disabled item text
const MENU_SHORTCUT: u8 = 4; // Shortcut/accelerator text

/// `SubMenu` represents a top-level menu with dropdown items
pub struct SubMenu {
    pub name: String,
    pub menu: Menu,
}

impl SubMenu {
    pub fn new(name: &str, menu: Menu) -> Self {
        Self {
            name: name.to_string(),
            menu,
        }
    }
}

/// Extract the hotkey character from a menu name with ~X~ markers
///
/// Given a string like "~F~ile" or "~W~indow", returns the character between the tildes.
/// Returns None if no valid hotkey marker is found.
///
/// Examples:
/// - "~F~ile" -> Some('F')
/// - "~W~indow" -> Some('W')
/// - "No hotkey" -> None
fn extract_hotkey(text: &str) -> Option<char> {
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            // Found opening ~, next character is the hotkey
            if let Some(hotkey_ch) = chars.next() {
                // Verify it's followed by closing ~
                if chars.next() == Some('~') {
                    return Some(hotkey_ch);
                }
            }
        }
    }
    None
}

/// `MenuBar` - Horizontal menu bar at top of screen
///
/// Matches Borland: `TMenuBar`
pub struct MenuBar {
    core: ViewCore,
    submenus: Vec<SubMenu>,
    menu_positions: Vec<i16>, // X positions of each menu for dropdown placement
    active_menu_idx: Option<usize>, // Which submenu is currently open
    menu_state: MenuViewerState, // State for dropdown menu items
    /// Optional right-aligned status marker, re-queried on every draw
    right_indicator: Option<fn() -> Option<String>>,
    /// The screen's far corner in the bar's space, recorded at each draw:
    /// drop-downs are kept inside it. `None` before the first draw, when a
    /// drop-down is placed unclamped.
    screen_limit: Option<Point>,
}

impl MenuBar {
    pub fn new(bounds: Rect) -> Self {
        Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                palette_chain: None,
                ..ViewCore::default()
            },
            submenus: Vec::new(),
            menu_positions: Vec::new(),
            active_menu_idx: None,
            menu_state: MenuViewerState::new(),
            right_indicator: None,
            screen_limit: None,
        }
    }

    /// Set a right-aligned marker drawn at the far end of the menu bar.
    ///
    /// The function is called on every draw and returns the text to show, or
    /// `None` to show nothing, so a mode indicator tracks its flag with no
    /// menu rebuild.
    ///
    /// # Example
    /// ```ignore
    /// menu_bar.set_right_indicator(|| block_edit_mode().then(|| "▭".to_string()));
    /// ```
    pub fn set_right_indicator(&mut self, indicator: fn() -> Option<String>) {
        self.right_indicator = Some(indicator);
    }

    pub fn add_submenu(&mut self, submenu: SubMenu) {
        self.submenus.push(submenu);
        self.menu_positions.push(0); // Will be updated during draw
    }

    /// Whether a submenu is dropped down.
    ///
    /// An application whose own `pre_event` claims keys the menu also uses
    /// — `Enter` to send a message, `Esc` to cancel — has to know when the
    /// menu is taking them, or those keys never reach the open menu and it
    /// cannot be driven by keyboard.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.active_menu_idx.is_some()
    }

    /// Open a specific submenu by index
    fn open_menu(&mut self, menu_idx: usize) {
        if menu_idx < self.submenus.len() {
            self.active_menu_idx = Some(menu_idx);
            self.menu_state
                .set_menu(self.submenus[menu_idx].menu.clone());
        }
    }

    /// Close the currently open menu
    fn close_menu(&mut self) {
        self.active_menu_idx = None;
        self.menu_state = MenuViewerState::new();
    }

    /// Find a submenu index by matching Alt+Letter hotkey with ~X~ markers in menu names
    ///
    /// Scans all submenus for a name containing ~X~ where X matches the Alt+Letter keypress.
    /// For example, "~F~ile" matches `KB_ALT_F`, "~W~indow" matches `KB_ALT_W`, etc.
    ///
    /// Returns Some(index) if a matching menu is found, None otherwise.
    fn find_menu_by_hotkey(&self, key_code: KeyCode) -> Option<usize> {
        // Map Alt+Letter keycodes to their corresponding character
        // Use lowercase for comparison since menu hotkeys are case-insensitive
        let hotkey_char = match key_code {
            KB_ALT_A => 'a',
            KB_ALT_B => 'b',
            KB_ALT_C => 'c',
            KB_ALT_D => 'd',
            KB_ALT_E => 'e',
            KB_ALT_F => 'f',
            KB_ALT_G => 'g',
            KB_ALT_H => 'h',
            KB_ALT_I => 'i',
            KB_ALT_J => 'j',
            KB_ALT_K => 'k',
            KB_ALT_L => 'l',
            KB_ALT_M => 'm',
            KB_ALT_N => 'n',
            KB_ALT_O => 'o',
            KB_ALT_P => 'p',
            KB_ALT_Q => 'q',
            KB_ALT_R => 'r',
            KB_ALT_S => 's',
            KB_ALT_T => 't',
            KB_ALT_U => 'u',
            KB_ALT_V => 'v',
            KB_ALT_W => 'w',
            KB_ALT_X => 'x',
            KB_ALT_Y => 'y',
            KB_ALT_Z => 'z',
            _ => return None, // Not an Alt+Letter key
        };

        // Search through all submenus for a matching hotkey
        for (idx, submenu) in self.submenus.iter().enumerate() {
            // Extract the hotkey character from between ~X~ markers
            if let Some(menu_hotkey) = extract_hotkey(&submenu.name) {
                if menu_hotkey.to_ascii_lowercase() == hotkey_char {
                    return Some(idx);
                }
            }
        }

        None
    }

    /// Show a cascading submenu for the currently selected item
    /// Returns Some(command) if a command was selected, None if cancelled
    pub fn check_cascading_submenu(&mut self, terminal: &mut Terminal) -> Option<u16> {
        self.show_cascading_submenu(terminal)
    }

    /// Show a cascading submenu for the currently selected item (internal)
    fn show_cascading_submenu(&mut self, terminal: &mut Terminal) -> Option<u16> {
        // Get the current selected item
        let current_item = self.menu_state.get_current_item()?;

        // Check if it's a SubMenu item
        if let MenuItem::SubMenu { menu, .. } = current_item {
            // Calculate position for the cascading menu
            let current_idx = self.menu_state.current?;
            let menu_idx = self.active_menu_idx?;

            // Position submenu to the right of the dropdown, as drawn (after
            // it was kept on screen); `execute` keeps the sub box on screen.
            let dropdown = self.dropdown_rect(menu_idx)?;
            let item_y = dropdown.a.y + 1 + current_idx as i16; // below the top border

            // The sub box's frame overlaps the right frame of this one by a
            // column, as before the blank columns were added.
            let submenu_x = dropdown.b.x - 3;
            let position = Point::new(submenu_x, item_y);

            // Create and execute the cascading menu
            let mut menu_box = MenuBox::new(position, menu.clone());
            let command = menu_box.execute(terminal);

            return Some(command);
        }

        None
    }

    /// Compute the rendered width of a dropdown for the given menu.
    ///
    /// Single source of truth for the dropdown geometry: `draw_dropdown()`,
    /// mouse hit-testing and `get_item_rect()` all use this so the clickable
    /// area always matches what is drawn on screen. It is the width of a
    /// `MenuBox` for the same menu (Borland: `TMenuBox::getRect`).
    fn dropdown_width(menu: &Menu) -> usize {
        menu_box_width(menu)
    }

    /// The box of the drop-down for menu `menu_idx`, blank columns included,
    /// in the bar's space: one column left of the bar item (so the frame
    /// stays at the item's column) and below the bar, then moved back on
    /// screen where it would pass the right or bottom edge. Drawing,
    /// hit-testing, `get_item_rect` and cascades all use it.
    ///
    /// Matches Borland: `TMenuView::execute` (`r.a.x--` for a menu bar
    /// owner, `r.b = owner->size`) and `TMenuBox::getRect`.
    fn dropdown_rect(&self, menu_idx: usize) -> Option<Rect> {
        let menu_x = *self.menu_positions.get(menu_idx)?;
        let menu = &self.submenus.get(menu_idx)?.menu;
        let width = Self::dropdown_width(menu) as i16;
        let height = menu.items.len() as i16 + 2;
        let origin = Point::new(menu_x - 1, 1);
        Some(match self.screen_limit {
            Some(limit) => menu_box_rect(origin, width, height, limit),
            None => Rect::new(origin.x, origin.y, origin.x + width, origin.y + height),
        })
    }

    /// Draw the dropdown menu
    ///
    /// Drawn by the same routine as `MenuBox`, so a drop-down opened from the
    /// bar looks exactly like a `TMenuBox`.
    fn draw_dropdown(&self, terminal: &mut Terminal, menu_idx: usize) {
        if menu_idx >= self.submenus.len() || menu_idx >= self.menu_positions.len() {
            return;
        }

        let Some(rect) = self.dropdown_rect(menu_idx) else {
            return;
        };
        let menu = &self.submenus[menu_idx].menu;

        let colors = MenuBoxColors {
            normal: self.map_color(MENU_NORMAL),
            selected: self.map_color(MENU_SELECTED),
            disabled: self.map_color(MENU_DISABLED),
            shortcut: self.map_color(MENU_SHORTCUT),
        };

        // The box is shared with hit-testing
        draw_menu_box(
            terminal,
            rect.a.x,
            rect.a.y,
            rect.width() as usize,
            menu,
            self.menu_state.current,
            colors,
        );

        // Draw shadow
        crate::views::view::draw_shadow_bounds(terminal, rect);
    }
}

impl View for MenuBar {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;
        let mut buf = DrawBuffer::new(width);

        let normal_attr = self.map_color(MENU_NORMAL);
        let selected_attr = self.map_color(MENU_SELECTED);
        let shortcut_attr = self.map_color(MENU_SHORTCUT);

        buf.move_char(0, ' ', normal_attr, width);

        // Draw menu names and track their positions
        let mut x: usize = 1;
        for (i, submenu) in self.submenus.iter().enumerate() {
            // Store the starting position of this menu
            if i < self.menu_positions.len() {
                self.menu_positions[i] = x as i16;
            }

            let attr = if self.active_menu_idx == Some(i) {
                selected_attr
            } else {
                normal_attr
            };

            // Parse ~X~ for highlighting
            buf.put_char(x, ' ', attr);
            x += 1;

            let mut chars = submenu.name.chars();
            while let Some(ch) = chars.next() {
                if ch == '~' {
                    // Read all characters until closing ~ in shortcut color
                    let menu_shortcut_attr = if self.active_menu_idx == Some(i) {
                        selected_attr
                    } else {
                        shortcut_attr
                    };
                    for shortcut_ch in chars.by_ref() {
                        if shortcut_ch == '~' {
                            break;
                        }
                        buf.put_char(x, shortcut_ch, menu_shortcut_attr);
                        x += 1;
                    }
                } else {
                    buf.put_char(x, ch, attr);
                    x += 1;
                }
            }

            buf.put_char(x, ' ', attr);
            x += 1;
        }

        // Right-aligned mode marker (e.g. block-edit mode)
        if let Some(text) = self.right_indicator.and_then(|f| f()) {
            let len = text.chars().count();
            if len < width {
                let start = width - len - 1;
                for (i, ch) in text.chars().enumerate() {
                    buf.put_char(start + i, ch, shortcut_attr);
                }
            }
        }

        write_line_to_terminal(terminal, 0, 0, &buf);

        // Drop-downs stay inside the screen (Borland: the owner's size).
        let (screen_w, screen_h) = terminal.size();
        let origin = self.core.bounds.a;
        self.screen_limit = Some(Point::new(screen_w - origin.x, screen_h - origin.y));

        // Draw dropdown if active
        if let Some(idx) = self.active_menu_idx {
            self.draw_dropdown(terminal, idx);
        }
    }

    fn handle_event(&mut self, event: &mut Event) {
        match event.what {
            EventType::MouseDown if event.mouse.buttons & MB_LEFT_BUTTON != 0 => {
                let mouse_pos = event.mouse.pos;

                // Click on menu bar - toggle/switch menus
                if mouse_pos.y == 0 {
                    for (i, &menu_x) in self.menu_positions.iter().enumerate() {
                        if i < self.submenus.len() {
                            let menu_width =
                                self.submenus[i].name.replace('~', "").chars().count() as i16 + 2;
                            if mouse_pos.x >= menu_x && mouse_pos.x < menu_x + menu_width {
                                if self.active_menu_idx == Some(i) {
                                    self.close_menu();
                                } else {
                                    self.open_menu(i);
                                }
                                event.clear();
                                return;
                            }
                        }
                    }
                    // Clicked on bar but not on a menu - close
                    if self.active_menu_idx.is_some() {
                        self.close_menu();
                        event.clear();
                        return;
                    }
                }

                // Click on dropdown - select item
                if let Some(menu_idx) = self.active_menu_idx {
                    let mouse_pos = event.mouse.pos;

                    // Calculate dropdown bounds
                    let dropdown_bounds = self.dropdown_rect(menu_idx);
                    let item_count = self.menu_state.get_menu().map_or(0, |m| m.items.len());

                    if let Some(bounds) = dropdown_bounds {
                        if bounds.contains(mouse_pos) {
                            // Find which item was clicked
                            for i in 0..item_count {
                                let item_rect = self.get_item_rect(i);
                                if item_rect.contains(mouse_pos) {
                                    self.menu_state.current = Some(i);

                                    // Don't execute or show submenu here
                                    // That will be handled by check_cascading_submenu() or on MouseUp
                                    event.clear();
                                    return;
                                }
                            }
                            // On the blank column or frame: selects nothing
                            event.clear();
                        } else {
                            // Clicked outside dropdown - close
                            self.close_menu();
                            event.clear();
                        }
                    }
                }
            }
            EventType::MouseUp => {
                if let Some(menu_idx) = self.active_menu_idx {
                    let mouse_pos = event.mouse.pos;

                    // Calculate dropdown bounds (same as MouseDown)
                    let dropdown_bounds = self.dropdown_rect(menu_idx);
                    let item_count = self.menu_state.get_menu().map_or(0, |m| m.items.len());

                    if let Some(bounds) = dropdown_bounds {
                        if bounds.contains(mouse_pos) {
                            // Check if mouse up is on currently selected item
                            for i in 0..item_count {
                                let item_rect = self.get_item_rect(i);
                                if item_rect.contains(mouse_pos)
                                    && self.menu_state.current == Some(i)
                                {
                                    // Check if it's a submenu - don't clear so check_cascading_submenu can handle it
                                    if let Some(item) = self.menu_state.get_current_item() {
                                        if matches!(item, MenuItem::SubMenu { .. }) {
                                            // Don't clear - will be handled by check_cascading_submenu
                                            return;
                                        }
                                    }

                                    // If it's a regular item, execute it (check both MenuItem enabled AND command_set)
                                    let command =
                                        self.menu_state.get_current_item().and_then(|item| {
                                            if let MenuItem::Regular {
                                                command,
                                                enabled: true,
                                                ..
                                            } = item
                                            {
                                                // Also check if command is enabled in global command_set
                                                command_set::command_enabled(*command)
                                                    .then_some(*command)
                                            } else {
                                                None
                                            }
                                        });

                                    if let Some(cmd) = command {
                                        self.close_menu();
                                        *event = Event::command(cmd);
                                        return;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            EventType::MouseMove => {
                if let Some(menu_idx) = self.active_menu_idx {
                    let mouse_pos = event.mouse.pos;

                    // Hover over dropdown items
                    if mouse_pos.y > 0 {
                        self.handle_menu_event(event);
                    }

                    // Hover over different menu on bar - switch
                    if mouse_pos.y == 0 {
                        for (i, &menu_x) in self.menu_positions.iter().enumerate() {
                            if i < self.submenus.len() && i != menu_idx {
                                let menu_width =
                                    self.submenus[i].name.replace('~', "").chars().count() as i16
                                        + 2;
                                if mouse_pos.x >= menu_x && mouse_pos.x < menu_x + menu_width {
                                    self.open_menu(i);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            EventType::Keyboard => {
                // Hot keys to open specific menus
                if self.active_menu_idx.is_none() {
                    // Special case: F10 always opens first menu
                    // Note: F1 is reserved for context-sensitive help (handled by Application)
                    let menu_to_open = match event.key_code {
                        KB_F10 if !self.submenus.is_empty() => Some(0),
                        _ => {
                            // Dynamically match Alt+Letter based on ~X~ hotkeys in menu names
                            // This extracts the hotkey character from menu names like "~F~ile", "~W~indow", etc.
                            self.find_menu_by_hotkey(event.key_code)
                        }
                    };

                    if let Some(idx) = menu_to_open {
                        self.open_menu(idx);
                        event.clear();
                        return;
                    }

                    // Item shortcuts (F2, Ctrl+O, ...) work while the bar is
                    // closed. Matches Borland: TMenuView::hotKey()/findHotKey()
                    for submenu in &self.submenus {
                        if let Some(cmd) = submenu.menu.find_hotkey(event.key_code) {
                            if command_set::command_enabled(cmd) {
                                *event = Event::command(cmd);
                            }
                            return;
                        }
                    }
                }

                // Handle dropdown navigation
                if let Some(menu_idx) = self.active_menu_idx {
                    // Up, Down and accelerators come from the MenuViewer
                    // trait; an accelerator goes on below as Enter.
                    if self.handle_menu_event(event) {
                        return;
                    }
                    match event.key_code {
                        KB_ESC | KB_ESC_ESC => {
                            self.close_menu();
                            event.clear();
                        }
                        KB_LEFT => {
                            // Previous menu
                            let prev = if menu_idx > 0 {
                                menu_idx - 1
                            } else {
                                self.submenus.len() - 1
                            };
                            self.open_menu(prev);
                            event.clear();
                        }
                        KB_RIGHT => {
                            // Just move to next menu, don't open submenus automatically
                            self.open_menu((menu_idx + 1) % self.submenus.len());
                            event.clear();
                        }
                        KB_ENTER => {
                            // Leave event uncleared if it's a submenu, so check_cascading_submenu can handle it
                            if let Some(item) = self.menu_state.get_current_item() {
                                if matches!(item, MenuItem::SubMenu { .. }) {
                                    // Don't clear - will be handled by check_cascading_submenu
                                    return;
                                }
                            }

                            // Execute current item (if it's a regular item and enabled in command_set)
                            let command = self.menu_state.get_current_item().and_then(|item| {
                                if let MenuItem::Regular {
                                    command,
                                    enabled: true,
                                    ..
                                } = item
                                {
                                    // Also check if command is enabled in global command_set
                                    command_set::command_enabled(*command).then_some(*command)
                                } else {
                                    None
                                }
                            });

                            if let Some(cmd) = command {
                                self.close_menu();
                                *event = Event::command(cmd);
                                return;
                            }
                            event.clear();
                        }
                        _ => {}
                    }
                }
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

// Implement MenuViewer trait for dropdown menu items
impl MenuViewer for MenuBar {
    fn menu_state(&self) -> &MenuViewerState {
        &self.menu_state
    }

    fn menu_state_mut(&mut self) -> &mut MenuViewerState {
        &mut self.menu_state
    }

    fn get_item_rect(&self, item_index: usize) -> crate::core::geometry::Rect {
        if let Some(menu_idx) = self.active_menu_idx {
            if let Some(rect) = self.dropdown_rect(menu_idx) {
                // Items start below the top border, each is 1 row
                // Matches Borland: `TMenuBox::getItemRect`, columns 2..size.x-2.
                return crate::core::geometry::Rect::new(
                    rect.a.x + 2,
                    rect.a.y + 1 + item_index as i16,
                    rect.b.x - 2,
                    rect.a.y + 2 + item_index as i16,
                );
            }
        }
        crate::core::geometry::Rect::new(0, 0, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::menu_data::MenuBuilder;

    fn make_menu_bar() -> MenuBar {
        let menu = MenuBuilder::new()
            .item_key("~O~pen a very long item name", 100, "Ctrl+O")
            .item("~S~ave", 101)
            .build();
        let mut bar = MenuBar::new(Rect::new(0, 0, 80, 1));
        bar.add_submenu(SubMenu::new("~F~ile", menu));
        bar
    }

    /// The flag an application's `pre_event` gates `Enter` and `Esc` on.
    #[test]
    fn is_open_follows_the_dropped_down_menu() {
        let mut bar = make_menu_bar();
        assert!(!bar.is_open(), "nothing is open to start with");
        bar.open_menu(0);
        assert!(bar.is_open());
        bar.close_menu();
        assert!(!bar.is_open());
    }

    #[test]
    fn test_dropdown_width_matches_draw_math() {
        let bar = make_menu_bar();
        let menu = &bar.submenus[0].menu;

        // "Open a very long item name" = 26 chars, shortcut "Ctrl+O" = 6
        // Borland getRect: name + 6 + shortcut + 2
        assert_eq!(MenuBar::dropdown_width(menu), 26 + 6 + 6 + 2);
    }

    #[test]
    fn test_get_item_rect_uses_real_dropdown_width() {
        let mut bar = make_menu_bar();
        bar.open_menu(0);

        let width = MenuBar::dropdown_width(&bar.submenus[0].menu) as i16;
        let rect = bar.get_item_rect(0);

        assert_eq!(
            rect.b.x - rect.a.x,
            width - 4,
            "hit-test rect spans the box minus the blank column and frame on each side"
        );
        assert!(
            rect.b.x - rect.a.x > 20,
            "this menu is wider than the old hardcoded width"
        );
    }

    /// Widths are counted in characters: "Configuración" is 13 characters
    /// but 14 bytes, which made the dropdown one column too wide.
    #[test]
    fn dropdown_width_counts_characters_not_bytes() {
        let menu = MenuBuilder::new().item("~C~onfiguración", 100).build();
        assert_eq!(MenuBar::dropdown_width(&menu), 13 + 6);
    }

    /// A click on the first column of a menu opens that menu, not the one
    /// before it: the hit area of "Edición" was measured in bytes and ran one
    /// column into "Ver".
    #[test]
    fn click_after_a_multibyte_name_opens_the_next_menu() {
        let mut terminal = crate::test_util::test_terminal(40, 10);
        let mut bar = MenuBar::new(Rect::new(0, 0, 40, 1));
        bar.add_submenu(SubMenu::new(
            "~E~dición",
            MenuBuilder::new().item("A", 100).build(),
        ));
        bar.add_submenu(SubMenu::new(
            "~V~er",
            MenuBuilder::new().item("B", 101).build(),
        ));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        let ver_x = bar.menu_positions[1];
        assert_eq!(ver_x, 10, "' Edición ' spans columns 1 to 9");

        let mut event = Event::mouse(
            EventType::MouseDown,
            Point::new(ver_x, 0),
            MB_LEFT_BUTTON,
            false,
        );
        bar.handle_event(&mut event);
        assert_eq!(bar.active_menu_idx, Some(1));
    }

    fn row_text(terminal: &crate::terminal::Terminal, y: i16, x0: i16, x1: i16) -> String {
        (x0..x1)
            .map(|x| terminal.read_cell(x, y).map_or('?', |c| c.ch))
            .collect()
    }

    /// Matches Borland: `TMenuBox::frameLine`. The frame has a blank column on
    /// each side, in the normal menu colour, and stays where the item was.
    #[test]
    fn dropdown_has_blank_columns_outside_the_frame() {
        let mut terminal = crate::test_util::test_terminal(60, 10);
        let menu = MenuBuilder::new()
            .item_key("~O~pen", 100, "F3")
            .item_key("E~x~it", 101, "Alt+X")
            .build();
        let mut bar = MenuBar::new(Rect::new(0, 0, 60, 1));
        bar.add_submenu(SubMenu::new("~F~ile", menu));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(0);
        crate::views::view::draw_child(&mut terminal, &mut bar);

        let x = bar.menu_positions[0];
        assert_eq!(x, 1);
        let w = MenuBar::dropdown_width(&bar.submenus[0].menu) as i16;
        // Box starts at x - 1 (TMenuView::execute `r.a.x--`), so the frame
        // stays at the item column; Borland frameChars rows, text at box
        // column 3 and the shortcut ending at size.x - 3.
        let top = row_text(&terminal, 1, x - 1, x - 1 + w);
        assert_eq!(top, format!(" ┌{}┐ ", "─".repeat(w as usize - 4)));
        let open = row_text(&terminal, 2, x - 1, x - 1 + w);
        let pad = " ".repeat(w as usize - 6 - "Open".len() - "F3".len());
        assert_eq!(open, format!(" │ Open{pad}F3 │ "));
        let exit = row_text(&terminal, 3, x - 1, x - 1 + w);
        assert!(
            exit.starts_with(" │ Exit") && exit.ends_with("Alt+X │ "),
            "{exit:?}"
        );
        // Row 3 is not the selected item.
        let normal = terminal.read_cell(x + 1, 3).unwrap().attr;
        assert_eq!(terminal.read_cell(x - 1, 2).unwrap().attr, normal);
        assert_eq!(terminal.read_cell(x - 1 + w - 1, 2).unwrap().attr, normal);
    }

    /// Matches Borland: `TMenuBox::getItemRect` is columns 2..size.x-2 of the
    /// box, so the outer blank column and the frame select nothing.
    #[test]
    fn dropdown_click_on_blank_column_selects_nothing() {
        let mut terminal = crate::test_util::test_terminal(60, 10);
        let mut bar = make_menu_bar();
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(0);
        bar.menu_state.current = Some(0);
        let box_x = bar.menu_positions[0] - 1;
        let w = MenuBar::dropdown_width(&bar.submenus[0].menu) as i16;
        for x in [box_x, box_x + w - 1] {
            let mut e = Event::mouse(
                EventType::MouseDown,
                Point::new(x, 3),
                MB_LEFT_BUTTON,
                false,
            );
            bar.handle_event(&mut e);
            assert_eq!(bar.menu_state.current, Some(0), "click at column {x}");
        }
        let mut e = Event::mouse(
            EventType::MouseDown,
            Point::new(box_x + 3, 3),
            MB_LEFT_BUTTON,
            false,
        );
        bar.handle_event(&mut e);
        assert_eq!(bar.menu_state.current, Some(1));
    }

    /// Matches Borland: `TMenuBox::getRect` keeps the box on screen: when
    /// the box would pass the owner's right edge it is moved left so its
    /// right blank column is the last screen column. Drawing and clicks
    /// use the same box.
    #[test]
    fn a_drop_down_at_the_right_edge_stays_on_screen() {
        let mut terminal = crate::test_util::test_terminal(30, 12);
        let mut bar = MenuBar::new(Rect::new(0, 0, 30, 1));
        bar.add_submenu(SubMenu::new(
            "~F~ile",
            MenuBuilder::new().item("~N~ew", 100).build(),
        ));
        bar.add_submenu(SubMenu::new(
            "~W~indow",
            MenuBuilder::new().item("~T~ile", 101).build(),
        ));
        bar.add_submenu(SubMenu::new(
            "~H~elp",
            MenuBuilder::new()
                .item_key("~I~ndex", 102, "Shift+F1")
                .item_key("~A~bout", 103, "F1")
                .build(),
        ));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(2);
        crate::views::view::draw_child(&mut terminal, &mut bar);

        let w = MenuBar::dropdown_width(&bar.submenus[2].menu) as i16;
        assert!(bar.menu_positions[2] - 1 + w > 30, "the menu would not fit");
        let box_x = 30 - w;
        let top = row_text(&terminal, 1, box_x, 30);
        assert_eq!(top, format!(" ┌{}┐ ", "─".repeat(w as usize - 4)));
        let about = row_text(&terminal, 3, box_x, 30);
        assert!(about.starts_with(" │ About") && about.ends_with("F1 │ "));

        // A click on the second item's text selects it, and the right
        // blank column selects nothing.
        bar.menu_state.current = Some(0);
        let mut e = Event::mouse(
            EventType::MouseDown,
            Point::new(29, 3),
            MB_LEFT_BUTTON,
            false,
        );
        bar.handle_event(&mut e);
        assert_eq!(bar.menu_state.current, Some(0));
        let mut e = Event::mouse(
            EventType::MouseDown,
            Point::new(box_x + 3, 3),
            MB_LEFT_BUTTON,
            false,
        );
        bar.handle_event(&mut e);
        assert_eq!(bar.menu_state.current, Some(1));
    }

    /// The same rule bottom-up: a drop-down taller than the room below the
    /// bar is moved up so its bottom row is the last screen row.
    #[test]
    fn a_drop_down_taller_than_the_screen_is_moved_up() {
        let mut terminal = crate::test_util::test_terminal(40, 6);
        let mut bar = MenuBar::new(Rect::new(0, 0, 40, 1));
        let mut menu = MenuBuilder::new();
        for i in 0..5 {
            menu = menu.item(&format!("Item {i}"), 100 + i);
        }
        bar.add_submenu(SubMenu::new("~F~ile", menu.build()));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(0);
        crate::views::view::draw_child(&mut terminal, &mut bar);
        // 5 items + 2 frame rows = 7 rows on a 6-row screen: rows -1..6.
        let bottom = row_text(&terminal, 5, 0, 3);
        assert_eq!(bottom, " └─");
        assert_eq!(bar.get_item_rect(4).a.y, 4);
    }

    /// A cascade opened from a drop-down at the right edge is kept on screen
    /// too (Borland: `TMenuBox::getRect` for every sub box).
    #[test]
    fn a_cascade_at_the_right_edge_stays_on_screen() {
        let mut terminal = crate::test_util::test_terminal(30, 12);
        let mut bar = MenuBar::new(Rect::new(0, 0, 30, 1));
        bar.add_submenu(SubMenu::new(
            "~F~ile",
            MenuBuilder::new().item("~N~ew", 100).build(),
        ));
        let sub = MenuBuilder::new()
            .item("~F~irst choice", 101)
            .item("~S~econd choice", 102)
            .build();
        bar.add_submenu(SubMenu::new(
            "~O~ptions",
            MenuBuilder::new().submenu("~M~ore", 0, sub).build(),
        ));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(1);
        bar.menu_state.current = Some(0);
        crate::views::view::draw_child(&mut terminal, &mut bar);
        terminal
            .event_injector()
            .send(Event::keyboard(crate::core::event::KB_ESC))
            .unwrap();
        assert_eq!(bar.check_cascading_submenu(&mut terminal), Some(0));
        // The sub box's top row is the "More" row (row 2); it ends with its
        // blank column at the last screen column.
        let row = row_text(&terminal, 2, 0, 30);
        assert!(row.ends_with("┐ "), "{row:?}");
    }

    /// A drop-down wider than the screen gets a negative origin, as in
    /// Borland: it draws clipped, without panicking, and clicks still hit
    /// the items where they are drawn.
    #[test]
    fn a_drop_down_wider_than_the_screen_is_clipped_on_the_left() {
        let mut terminal = crate::test_util::test_terminal(20, 10);
        let mut bar = make_menu_bar();
        bar.set_bounds(Rect::new(0, 0, 20, 1));
        crate::views::view::draw_child(&mut terminal, &mut bar);
        bar.open_menu(0);
        crate::views::view::draw_child(&mut terminal, &mut bar);
        let w = MenuBar::dropdown_width(&bar.submenus[0].menu) as i16;
        assert!(w > 20);
        let rect = bar.get_item_rect(1);
        assert_eq!(rect.b.x, 20 - 2, "the box ends at the screen edge");
        assert_eq!(rect.a.x, 20 - w + 2);
        let row = row_text(&terminal, 2, 0, 20);
        assert!(row.ends_with("Ctrl+O │ "), "{row:?}");
        let mut e = Event::mouse(
            EventType::MouseDown,
            Point::new(5, 3),
            MB_LEFT_BUTTON,
            false,
        );
        bar.handle_event(&mut e);
        assert_eq!(bar.menu_state.current, Some(1));
    }

    /// Matches Borland: `TMenuView::execute`, where a letter selects its item.
    #[test]
    fn a_letter_runs_its_item_and_closes_the_menu() {
        const FIRST: u16 = 535;
        const SECOND: u16 = 536;
        command_set::enable_command(FIRST);
        command_set::enable_command(SECOND);
        let sub = MenuBuilder::new().item("~D~eep", FIRST).build();
        let menu = MenuBuilder::new()
            .item("~F~irst", FIRST)
            .item("~S~econd", SECOND)
            .submenu("~M~ore", 0, sub)
            .build();
        let mut bar = MenuBar::new(Rect::new(0, 0, 40, 1));
        bar.add_submenu(SubMenu::new("~F~ile", menu));

        bar.open_menu(0);
        let mut event = Event::text('x');
        bar.handle_event(&mut event);
        assert!(bar.is_open(), "no item has this letter");

        let mut event = Event::text('S');
        bar.handle_event(&mut event);
        assert_eq!(event.what, EventType::Command);
        assert_eq!(event.command, SECOND);
        assert!(!bar.is_open());

        // As with Enter, the event is left for check_cascading_submenu.
        bar.open_menu(0);
        let mut event = Event::text('m');
        bar.handle_event(&mut event);
        assert_eq!(event.what, EventType::Keyboard);
        assert_eq!(bar.menu_state.current, Some(2));
        assert!(bar.is_open());

        // Alt with a letter is for the bar, not for the open menu.
        bar.add_submenu(SubMenu::new(
            "~S~earch",
            MenuBuilder::new().item("~N~ext", FIRST).build(),
        ));
        bar.open_menu(0);
        let mut event = Event::keyboard(crate::core::event::KB_ALT_S);
        bar.handle_event(&mut event);
        assert_ne!(event.what, EventType::Command);
        assert!(bar.is_open());
    }
}
