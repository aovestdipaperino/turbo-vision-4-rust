// (C) 2025 - Enzo Lombardi
// Full Demo - Turbo Vision Feature Demonstration
// Port of the classic Borland TV demo application

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
use std::time::SystemTime;
use turbo_vision::app::Application;
use turbo_vision::core::command::{
    CM_CASCADE, CM_CLOSE, CM_NEXT, CM_PREV, CM_QUIT, CM_TILE, CM_ZOOM,
};
use turbo_vision::core::command_set;
use turbo_vision::core::draw::DrawBuffer;
use turbo_vision::core::event::{Event, EventType, KB_ALT_F3, KB_F3, KB_F6};
use turbo_vision::core::geometry::Rect;
use turbo_vision::core::menu_data::MenuItemBuilder;
use turbo_vision::core::menu_data::{Menu, MenuItem};
use turbo_vision::core::palette::{Attr, Palette, TvColor, colors};
use turbo_vision::core::state::Options;
use turbo_vision::core::state::State;
use turbo_vision::core::status_data::StatusItemBuilder;
use turbo_vision::terminal::Terminal;
use turbo_vision::views::GroupLike;
use turbo_vision::views::ViewCore;
use turbo_vision::views::shared::Shared;
use turbo_vision::views::view::{dispatch_to_child, write_line_to_terminal};
use turbo_vision::views::{
    View,
    button::ButtonBuilder,
    chdir_dialog::ChDirDialog,
    dialog::DialogBuilder,
    file_dialog::FileDialogBuilder,
    menu_bar::{MenuBar, SubMenu},
    status_line::StatusLine,
    window::WindowBuilder,
};

// Custom commands
const CM_ABOUT: u16 = 200;
const CM_ASCII_TABLE: u16 = 201;
const CM_CALCULATOR: u16 = 202;
const CM_CALENDAR: u16 = 203;
const CM_PUZZLE: u16 = 204;
const CM_OPEN: u16 = 205;
const CM_CHDIR: u16 = 206;
const CM_START_CRAB: u16 = 207;
const CM_PAUSE_CRAB: u16 = 208;

// Calculator button commands
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_BUTTON: u16 = 300;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_CLEAR: u16 = 300;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_DELETE: u16 = 301;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_PERCENT: u16 = 302;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_PLUSMIN: u16 = 303;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_7: u16 = 304;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_8: u16 = 305;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_9: u16 = 306;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_DIV: u16 = 307;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_4: u16 = 308;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_5: u16 = 309;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_6: u16 = 310;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_MUL: u16 = 311;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_1: u16 = 312;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_2: u16 = 313;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_3: u16 = 314;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_MINUS: u16 = 315;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_0: u16 = 316;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_DECIMAL: u16 = 317;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_EQUAL: u16 = 318;
#[allow(
    dead_code,
    reason = "command ids mirror the full calculator key set; unused ones kept for completeness"
)]
const CM_CALC_PLUS: u16 = 319;

// ClockView - displays live time on menu bar
struct ClockView {
    core: ViewCore,
    palette_chain: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
}

impl ClockView {
    fn new(bounds: Rect) -> Self {
        Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                ..ViewCore::default()
            },
            palette_chain: None,
        }
    }

    fn get_time_string() -> String {
        use chrono::Local;
        Local::now().format("%H:%M:%S").to_string()
    }
}

impl View for ClockView {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;
        let color = colors::MENU_NORMAL;

        let mut buf = DrawBuffer::new(width);
        buf.move_char(0, ' ', color, width);

        let time_str = Self::get_time_string();
        if time_str.len() <= width {
            buf.move_str(0, &time_str, color);
        }

        write_line_to_terminal(terminal, 0, 0, &buf);
    }

    fn handle_event(&mut self, _event: &mut Event) {}
    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn set_palette_chain(
        &mut self,
        node: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
    ) {
        self.palette_chain = node;
    }

    fn get_palette_chain(&self) -> Option<&turbo_vision::core::palette_chain::PaletteChainNode> {
        self.palette_chain.as_ref()
    }

    fn get_palette(&self) -> Option<turbo_vision::core::palette::Palette> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// Animated Crab Widget for Status Bar
struct CrabWidget {
    core: ViewCore,
    position: usize, // Current position (0-9)
    direction: i8,   // 1 for right, -1 for left
    last_update: Instant,
    paused: bool, // Animation paused state
}

impl CrabWidget {
    // Crab emoji is 2 cells wide, so we need width 12 to fit animation range 0-9
    const WIDTH: i16 = 12;
    const MAX_POS: usize = 9; // Max position (emoji occupies pos and pos+1)

    fn new(x: i16, y: i16) -> Self {
        Self {
            core: ViewCore {
                bounds: Rect::new(x, y, x + Self::WIDTH, y + 1),
                state: State::empty(),
                ..ViewCore::default()
            },
            position: 0,
            direction: 1,
            last_update: Instant::now(),
            paused: false,
        }
    }

    fn pause(&mut self) {
        self.paused = true;
    }

    fn start(&mut self) {
        self.paused = false;
        // Reset timer so animation doesn't jump
        self.last_update = Instant::now();
    }

    #[allow(
        dead_code,
        reason = "accessor kept for completeness; pause state is read inside toggle"
    )]
    fn is_paused(&self) -> bool {
        self.paused
    }
}

impl View for CrabWidget {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = CrabWidget::WIDTH as usize;
        let mut buf = DrawBuffer::new(width);
        // Use status line colors (reverse video)
        let color = Attr::new(TvColor::Black, TvColor::LightGray);

        // Fill with spaces
        for i in 0..width {
            buf.move_char(i, ' ', color, 1);
        }

        // Place the crab at current position (emoji is 2 cells wide)
        buf.move_char(self.position, '🦀', color, 1);

        write_line_to_terminal(terminal, 0, 0, &buf);
    }

    fn handle_event(&mut self, _event: &mut Event) {}
    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn get_palette(&self) -> Option<Palette> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn idle(&mut self) {
        // Don't update animation if paused
        if self.paused {
            return;
        }

        // Update animation every 100ms
        if self.last_update.elapsed().as_millis() > 100 {
            // Move the crab
            if self.direction > 0 {
                self.position += 1;
                if self.position >= CrabWidget::MAX_POS {
                    self.direction = -1;
                }
            } else {
                if self.position > 0 {
                    self.position -= 1;
                }
                if self.position == 0 {
                    self.direction = 1;
                }
            }
            self.last_update = Instant::now();
        }
    }
}

/// Convert global keyboard shortcuts (Alt+C, Alt+X, F1) to command events
fn handle_global_shortcuts(event: &mut Event) {
    if event.what != EventType::Keyboard {
        return;
    }

    let command = match event.key_code {
        KB_F6 => Some(CM_NEXT),
        KB_F3 => Some(CM_OPEN),
        KB_ALT_F3 => Some(CM_CLOSE),
        _ => None,
    };

    if let Some(cmd) = command {
        *event = Event::command(cmd);
    }
}

fn create_menu_bar(width: i16) -> MenuBar {
    let mut menu_bar = MenuBar::new(Rect::new(0, 0, width, 1));

    // System menu (using ☼ symbol as in original Borland TV)
    let system_menu_items = vec![
        MenuItemBuilder::new()
            .text("~A~bout...")
            .command(CM_ABOUT)
            .build(),
        MenuItem::separator(),
        MenuItemBuilder::new()
            .text("~A~scii Table")
            .command(CM_ASCII_TABLE)
            .build(),
        MenuItemBuilder::new()
            .text("Ca~l~culator")
            .command(CM_CALCULATOR)
            .build(),
        MenuItemBuilder::new()
            .text("Ca~l~endar")
            .command(CM_CALENDAR)
            .build(),
        MenuItemBuilder::new()
            .text("~P~uzzle")
            .command(CM_PUZZLE)
            .build(),
    ];
    let system_menu = SubMenu::new("~☼~", Menu::from_items(system_menu_items));

    // File menu
    let file_menu_items = vec![
        MenuItemBuilder::new()
            .text("~O~pen...")
            .command(CM_OPEN)
            .key("F3")
            .build(),
        MenuItemBuilder::new()
            .text("~C~hange Dir...")
            .command(CM_CHDIR)
            .build(),
        MenuItem::separator(),
        MenuItemBuilder::new()
            .text("E~x~it")
            .command(CM_QUIT)
            .key("Alt+X")
            .build(),
    ];
    let file_menu = SubMenu::new("~F~ile", Menu::from_items(file_menu_items));

    // Windows menu
    let windows_menu_items = vec![
        MenuItemBuilder::new()
            .text("~Z~oom")
            .command(CM_ZOOM)
            .key("F5")
            .build(),
        MenuItemBuilder::new()
            .text("~N~ext")
            .command(CM_NEXT)
            .key("F6")
            .build(),
        MenuItemBuilder::new()
            .text("~C~lose")
            .command(CM_CLOSE)
            .key("Alt+F3")
            .build(),
        MenuItem::separator(),
        MenuItemBuilder::new()
            .text("~T~ile")
            .command(CM_TILE)
            .build(),
        MenuItemBuilder::new()
            .text("C~a~scade")
            .command(CM_CASCADE)
            .build(),
    ];
    let windows_menu = SubMenu::new("~W~indows", Menu::from_items(windows_menu_items));

    menu_bar.add_submenu(system_menu);
    menu_bar.add_submenu(file_menu);
    menu_bar.add_submenu(windows_menu);

    menu_bar
}

fn create_status_line(width: i16, height: i16) -> StatusLine {
    StatusLine::new(
        Rect::new(0, height - 1, width, height),
        vec![
            // StatusItemBuilder::new().text("~F1~ Help").key("F1").command(CM_ABOUT).build(),
            StatusItemBuilder::new()
                .text("~Alt-X~ Exit")
                .key("Alt+X")
                .command(CM_QUIT)
                .build(),
            // StatusItemBuilder::new().text("~F3~ Open").key("F3").command(CM_OPEN).build(),
            StatusItemBuilder::new()
                .text("~F10~ Menu")
                .key("F10")
                .build(),
        ],
    )
}

fn show_about_dialog(app: &mut Application) {
    use turbo_vision::views::msgbox::{MsgBox, message_box};

    let message = "Turbo Vision Demo\n\
                   Version 1.0\n\
                   \n\
                   A demonstration of the\n\
                   Turbo Vision framework";

    message_box(app, message, MsgBox::ABOUT | MsgBox::OK_BUTTON);
}

// ASCII Table Window
struct AsciiTable {
    core: ViewCore,
    palette_chain: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
}

impl AsciiTable {
    fn new(bounds: Rect) -> Self {
        Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                ..ViewCore::default()
            },
            palette_chain: None,
        }
    }
}

impl View for AsciiTable {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;
        let height = self.core.bounds.height_clamped() as usize;

        // Draw ASCII table (characters 32-255)
        // Format: 4 columns, showing Char Dec Hex
        for row in 0..height {
            let mut buf = DrawBuffer::new(width);
            buf.move_char(0, ' ', colors::EDITOR_NORMAL, width);

            if row == 0 {
                // Header
                buf.move_str(
                    2,
                    "Char Dec  Hex",
                    Attr::new(TvColor::Yellow, TvColor::Blue),
                );
            } else if row > 0 && row <= 56 {
                // 4 columns of characters (32-255 = 224 chars / 4 = 56 rows)
                for col in 0..4 {
                    let ascii_val = 32 + ((row - 1) * 4) + col;
                    if ascii_val < 256 {
                        let x = col * 18 + 1;
                        let ch = if ascii_val < 127 {
                            char::from(ascii_val as u8)
                        } else {
                            '·' // Placeholder for extended ASCII
                        };
                        let text = format!(" {ch}   {ascii_val:3}  {ascii_val:02X}");
                        buf.move_str(x, &text, colors::EDITOR_NORMAL);
                    }
                }
            }

            write_line_to_terminal(terminal, 0, row as i16, &buf);
        }
    }

    fn handle_event(&mut self, _event: &mut Event) {}
    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn set_palette_chain(
        &mut self,
        node: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
    ) {
        self.palette_chain = node;
    }

    fn get_palette_chain(&self) -> Option<&turbo_vision::core::palette_chain::PaletteChainNode> {
        self.palette_chain.as_ref()
    }

    fn get_palette(&self) -> Option<turbo_vision::core::palette::Palette> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn show_ascii_table(app: &mut Application) {
    let (width, height) = app.terminal.size();

    // Create a window in the center of the screen
    // 5 columns narrower than original (was 76, now 71)
    let win_width = 71i16;
    let win_height = 22i16;
    let win_x = (width - win_width) / 2;
    let win_y = (height - win_height - 2) / 2; // -2 for menu and status

    let mut window = WindowBuilder::new()
        .bounds(Rect::new(
            win_x,
            win_y,
            win_x + win_width,
            win_y + win_height,
        ))
        .title("ASCII Table")
        .build();

    // ASCII table fills the interior (coordinates relative to window interior, which starts at 0,0)
    let ascii_table = AsciiTable::new(Rect::new(0, 0, win_width - 2, win_height - 2));

    window.add(ascii_table);
    app.desktop.add(window);
}

// Calculator Implementation
#[derive(Debug, Clone, Copy, PartialEq)]
enum CalcState {
    First,
    Valid,
    Error,
}

struct CalcDisplay {
    core: ViewCore,
    calc_state: CalcState,
    number: String,
    sign: char,
    operator: char,
    operand: f64,
    palette_chain: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
}

impl CalcDisplay {
    fn new(bounds: Rect) -> Self {
        Self {
            core: ViewCore {
                bounds,
                state: State::VISIBLE,
                options: Options::SELECTABLE, // Must be selectable to receive keyboard events
                ..ViewCore::default()
            },
            calc_state: CalcState::First,
            number: "0".to_string(),
            sign: ' ',
            operator: '=',
            operand: 0.0,
            palette_chain: None,
        }
    }

    fn clear(&mut self) {
        self.calc_state = CalcState::First;
        self.number = "0".to_string();
        self.sign = ' ';
        self.operator = '=';
    }

    fn error(&mut self) {
        self.calc_state = CalcState::Error;
        self.number = "Error".to_string();
        self.sign = ' ';
    }

    fn get_display(&self) -> f64 {
        self.number.parse::<f64>().unwrap_or(0.0)
    }

    fn set_display(&mut self, r: f64) {
        if r < 0.0 {
            self.sign = '-';
            self.number = format!("{:.10}", -r);
        } else {
            self.sign = ' ';
            self.number = format!("{r:.10}");
        }

        // Remove trailing zeros after decimal point
        if self.number.contains('.') {
            self.number = self
                .number
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string();
        }

        if self.number.len() > 25 {
            self.error();
        }
    }

    fn check_first(&mut self) {
        if self.calc_state == CalcState::First {
            self.calc_state = CalcState::Valid;
            self.number = "0".to_string();
            self.sign = ' ';
        }
    }

    fn calc_key(&mut self, key: char) {
        if self.calc_state == CalcState::Error && key != 'C' {
            return;
        }

        match key {
            '0'..='9' => {
                self.check_first();
                if self.number.len() < 15 {
                    if self.number == "0" {
                        self.number.clear();
                    }
                    self.number.push(key);
                }
            }
            '\x08' | '\x1b' => {
                // Backspace or Escape
                self.check_first();
                if self.number.len() == 1 {
                    self.number = "0".to_string();
                } else {
                    self.number.pop();
                }
            }
            '_' => {
                // +/- (toggle sign)
                self.sign = if self.sign == ' ' { '-' } else { ' ' };
            }
            '.' => {
                self.check_first();
                if !self.number.contains('.') {
                    self.number.push('.');
                }
            }
            '+' | '-' | '*' | '/' | '=' | '%' | '\r' => {
                if self.calc_state == CalcState::Valid {
                    self.calc_state = CalcState::First;
                    let mut r = self.get_display() * if self.sign == '-' { -1.0 } else { 1.0 };

                    if key == '%' {
                        if self.operator == '+' || self.operator == '-' {
                            r = (self.operand * r) / 100.0;
                        } else {
                            r /= 100.0;
                        }
                    }

                    match self.operator {
                        '+' => self.set_display(self.operand + r),
                        '-' => self.set_display(self.operand - r),
                        '*' => self.set_display(self.operand * r),
                        '/' => {
                            if r == 0.0 {
                                self.error();
                            } else {
                                self.set_display(self.operand / r);
                            }
                        }
                        _ => {}
                    }
                }
                self.operator = key;
                self.operand = self.get_display() * if self.sign == '-' { -1.0 } else { 1.0 };
            }
            'C' => self.clear(),
            _ => {}
        }
    }

    fn handle_command(&mut self, command: u16) {
        let keys = [
            'C', '\x08', '%', '_', '7', '8', '9', '/', '4', '5', '6', '*', '1', '2', '3', '-', '0',
            '.', '=', '+',
        ];
        if (CM_CALC_BUTTON..CM_CALC_BUTTON + 20).contains(&command) {
            let idx = (command - CM_CALC_BUTTON) as usize;
            if idx < keys.len() {
                self.calc_key(keys[idx]);
            }
        }
    }
}

impl View for CalcDisplay {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;
        // Use LightCyan background (closest to RGB(175, 212, 250))
        let color = Attr::new(TvColor::Black, TvColor::LightCyan);

        let mut buf = DrawBuffer::new(width);
        buf.move_char(0, ' ', color, width);

        // Right-align the display
        let display_text = format!("{}{}", self.sign, self.number);
        let x_pos = width.saturating_sub(display_text.len() + 1);
        buf.move_str(x_pos, &display_text, color);

        write_line_to_terminal(terminal, 0, 0, &buf);
    }

    fn handle_event(&mut self, event: &mut Event) {
        // Matches Borland: calcdisp.cc:61-83
        // Handle both keyboard events (when display has focus) and broadcasts from buttons
        match event.what {
            EventType::Keyboard => {
                // Handle keyboard input directly when display has focus
                let key_char = if event.key_code < 256 {
                    (event.key_code as u8) as char
                } else {
                    match event.key_code {
                        turbo_vision::core::event::KB_BACKSPACE => '\x08',
                        turbo_vision::core::event::KB_ESC => '\x1b',
                        turbo_vision::core::event::KB_ENTER => '\r',
                        _ => return,
                    }
                };
                self.calc_key(key_char.to_ascii_uppercase());
                event.what = EventType::Nothing;
            }
            EventType::Broadcast
                // Handle broadcasts from calculator buttons
                // Matches Borland: calcdisp.cc:74-81
                if event.command >= CM_CALC_BUTTON && event.command < CM_CALC_BUTTON + 20 => {
                    self.handle_command(event.command);
                    event.what = EventType::Nothing;
                }
            _ => {}
        }
    }

    fn can_focus(&self) -> bool {
        // CalcDisplay can receive focus to handle keyboard input
        // Matches Borland: ofSelectable is set in constructor (calcdisp.cc:42)
        true
    }

    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn set_palette_chain(
        &mut self,
        node: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
    ) {
        self.palette_chain = node;
    }

    fn get_palette_chain(&self) -> Option<&turbo_vision::core::palette_chain::PaletteChainNode> {
        self.palette_chain.as_ref()
    }

    fn get_palette(&self) -> Option<turbo_vision::core::palette::Palette> {
        None // CalcDisplay uses hardcoded colors
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn show_calculator_placeholder(app: &mut Application) {
    use std::io::Write;
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("calc.log")
        .unwrap();

    writeln!(log, "\n=== show_calculator_placeholder START ===").unwrap();

    let display_len = 25i16;
    let dialog_width = 6 + display_len;
    let dialog_height = 15i16; // Back to original height

    let mut dialog = DialogBuilder::new()
        .bounds(Rect::new(5, 3, 5 + dialog_width, 3 + dialog_height))
        .title("Calculator")
        .build();

    // Add display at top - moved 1 row up and 1 to the left
    let display = CalcDisplay::new(Rect::new(2, 1, 2 + display_len, 2));
    dialog.add(display);

    // Add buttons in 4x5 grid
    let button_labels = [
        "C", "<-", "%", "+-", "7", "8", "9", "/", "4", "5", "6", "*", "1", "2", "3", "-", "0", ".",
        "=", "+",
    ];

    for i in 0..20 {
        // Moved 1 row up and 1 to the left
        let x = (i % 4) * 6 + 2;
        let y = (i / 4) * 2 + 3;
        let mut button = ButtonBuilder::new()
            .bounds(Rect::new(x, y, x + 6, y + 2))
            .title(button_labels[i as usize])
            .command(CM_CALC_BUTTON + i as u16)
            .default(false)
            .build();
        // Make button broadcast and non-selectable
        // Matches Borland: bfBroadcast flag and ofSelectable cleared (calculat.cc:54-55)
        button.set_broadcast(true);
        button.set_selectable(false);
        writeln!(log, "Adding button {}: '{}'", i, button_labels[i as usize]).unwrap();
        dialog.add(button);
    }

    dialog.set_initial_focus();

    // Add to desktop as non-modal window (like Borland does)
    writeln!(log, "Adding dialog to desktop...").unwrap();
    app.desktop.add(dialog);
    writeln!(log, "=== show_calculator_placeholder DONE ===\n").unwrap();
}

// Calendar Implementation
struct CalendarView {
    core: ViewCore,
    month: u32,
    year: u32,
    cur_day: u32,
    cur_month: u32,
    cur_year: u32,
    palette_chain: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
}

impl CalendarView {
    fn new(bounds: Rect) -> Self {
        use std::time::UNIX_EPOCH;

        // Get current date
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Simple date calculation (days since epoch)
        let days_since_epoch = now / 86400;
        let (year, month, day) = Self::epoch_to_date(days_since_epoch as i32);

        Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                ..ViewCore::default()
            },
            month,
            year,
            cur_day: day,
            cur_month: month,
            cur_year: year,
            palette_chain: None,
        }
    }

    fn epoch_to_date(days: i32) -> (u32, u32, u32) {
        // January 1, 1970 was a Thursday
        let mut year = 1970;
        let mut remaining_days = days;

        loop {
            let days_in_year = if Self::is_leap_year(year) { 366 } else { 365 };
            if remaining_days < days_in_year {
                break;
            }
            remaining_days -= days_in_year;
            year += 1;
        }

        let days_in_month = [
            31,
            if Self::is_leap_year(year) { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];

        let mut month = 1;
        for &days in &days_in_month {
            if remaining_days < days {
                break;
            }
            remaining_days -= days;
            month += 1;
        }

        let day = remaining_days + 1;
        (year, month, day as u32)
    }

    fn is_leap_year(year: u32) -> bool {
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
    }

    fn days_in_month(month: u32, year: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if Self::is_leap_year(year) {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        }
    }

    fn day_of_week(day: u32, month: u32, year: u32) -> u32 {
        // Zeller's congruence algorithm
        let mut m = month as i32;
        let mut y = year as i32;

        if m < 3 {
            m += 10;
            y -= 1;
        } else {
            m -= 2;
        }

        let century = y / 100;
        let yr = y % 100;
        let mut dw =
            (((26 * m - 2) / 10) + day as i32 + yr + (yr / 4) + (century / 4) - (2 * century)) % 7;

        if dw < 0 {
            dw += 7;
        }

        dw as u32
    }

    fn month_name(month: u32) -> &'static str {
        match month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "",
        }
    }

    fn next_month(&mut self) {
        self.month += 1;
        if self.month > 12 {
            self.month = 1;
            self.year += 1;
        }
    }

    fn prev_month(&mut self) {
        if self.month == 1 {
            self.month = 12;
            self.year -= 1;
        } else {
            self.month -= 1;
        }
    }
}

impl View for CalendarView {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;

        let color = Attr::new(TvColor::Black, TvColor::Cyan);
        let bold_color = Attr::new(TvColor::Yellow, TvColor::Cyan);

        // Line 0: Month and year with up/down arrows
        let mut buf = DrawBuffer::new(width);
        buf.move_char(0, ' ', color, width);
        let header = format!("↑{:>12} {:4} ↓", Self::month_name(self.month), self.year);
        buf.move_str(0, &header, color);
        write_line_to_terminal(terminal, 0, 0, &buf);

        // Line 1: Day headers
        let mut buf = DrawBuffer::new(width);
        buf.move_char(0, ' ', color, width);
        buf.move_str(0, "Su Mo Tu We Th Fr Sa", color);
        write_line_to_terminal(terminal, 0, 1, &buf);

        // Calculate starting day
        let first_day_of_week = Self::day_of_week(1, self.month, self.year);
        let days_in_month = Self::days_in_month(self.month, self.year);

        let mut current = if first_day_of_week == 0 {
            1
        } else {
            1 - first_day_of_week as i32
        };

        // Lines 2-7: Calendar grid (6 weeks)
        for week in 0..6 {
            let mut buf = DrawBuffer::new(width);
            buf.move_char(0, ' ', color, width);

            for day_of_week in 0..7 {
                if current < 1 || current > days_in_month as i32 {
                    buf.move_str(day_of_week * 3, "   ", color);
                } else {
                    let day_str = format!("{current:2}");
                    let day_color = if self.year == self.cur_year
                        && self.month == self.cur_month
                        && current == self.cur_day as i32
                    {
                        bold_color
                    } else {
                        color
                    };
                    buf.move_str(day_of_week * 3, &day_str, day_color);
                }
                current += 1;
            }

            write_line_to_terminal(terminal, 0, 2 + week as i16, &buf);
        }
    }

    fn handle_event(&mut self, event: &mut Event) {
        use turbo_vision::core::event::{KB_DOWN, KB_UP};

        match event.what {
            EventType::MouseDown => {
                let local_x = event.mouse.pos.x;
                let local_y = event.mouse.pos.y;

                // Check if clicked on up arrow (position 0, character at x=0)
                if local_y == 0 && local_x == 0 {
                    self.prev_month();
                    event.what = EventType::Nothing;
                }
                // Check if clicked on down arrow (position 18)
                else if local_y == 0 && local_x >= 18 {
                    self.next_month();
                    event.what = EventType::Nothing;
                }
            }
            EventType::Keyboard => {
                match event.key_code {
                    KB_DOWN | 0x2B => {
                        // Down arrow or '+'
                        self.next_month();
                        event.what = EventType::Nothing;
                    }
                    KB_UP | 0x2D => {
                        // Up arrow or '-'
                        self.prev_month();
                        event.what = EventType::Nothing;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn set_palette_chain(
        &mut self,
        node: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
    ) {
        self.palette_chain = node;
    }

    fn get_palette_chain(&self) -> Option<&turbo_vision::core::palette_chain::PaletteChainNode> {
        self.palette_chain.as_ref()
    }

    fn get_palette(&self) -> Option<turbo_vision::core::palette::Palette> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn show_calendar_placeholder(app: &mut Application) {
    let mut window = WindowBuilder::new()
        .bounds(Rect::new(1, 1, 24, 11))
        .title("Calendar")
        .resizable(false)
        .build();

    let calendar_view = CalendarView::new(Rect::new(0, 0, 21, 9));
    window.add(calendar_view);

    app.desktop.add(window);
}

// Puzzle Game Implementation
struct PuzzleView {
    core: ViewCore,
    board: [[char; 6]; 6],
    moves: u16,
    solved: bool,
    palette_chain: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
}

impl PuzzleView {
    fn new(bounds: Rect) -> Self {
        let mut puzzle = Self {
            core: ViewCore {
                bounds,
                state: State::empty(),
                ..ViewCore::default()
            },
            board: [[' '; 6]; 6],
            moves: 0,
            solved: false,
            palette_chain: None,
        };

        // Initialize board with starting position
        let board_start = [
            'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', ' ',
        ];

        for i in 0..4 {
            for j in 0..4 {
                puzzle.board[i][j] = board_start[i * 4 + j];
            }
        }

        puzzle.scramble();
        puzzle
    }

    fn scramble(&mut self) {
        //use std::time::{SystemTime, UNIX_EPOCH};
        use std::time::UNIX_EPOCH;

        self.moves = 0;
        self.solved = false;

        // Use system time as seed
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        let mut rng = seed;

        // Make 500 random moves
        for _ in 0..500 {
            // Simple LCG random number generator
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let direction = ((rng >> 16) % 4) as usize;

            match direction {
                0 => self.move_key(turbo_vision::core::event::KB_UP),
                1 => self.move_key(turbo_vision::core::event::KB_DOWN),
                2 => self.move_key(turbo_vision::core::event::KB_RIGHT),
                3 => self.move_key(turbo_vision::core::event::KB_LEFT),
                _ => {}
            }
            self.moves += 1;
        }

        self.moves = 0;
    }

    fn move_key(&mut self, key: u16) {
        // Find the empty space
        let mut empty_x = 0;
        let mut empty_y = 0;
        for (i, row) in self.board.iter().enumerate() {
            for (j, &tile) in row.iter().enumerate() {
                if tile == ' ' {
                    empty_x = j;
                    empty_y = i;
                    break;
                }
            }
        }

        use turbo_vision::core::event::{KB_DOWN, KB_LEFT, KB_RIGHT, KB_UP};

        match key {
            KB_DOWN => {
                if empty_y > 0 {
                    self.board[empty_y][empty_x] = self.board[empty_y - 1][empty_x];
                    self.board[empty_y - 1][empty_x] = ' ';
                    if self.moves < 1000 {
                        self.moves += 1;
                    }
                }
            }
            KB_UP => {
                if empty_y < 3 {
                    self.board[empty_y][empty_x] = self.board[empty_y + 1][empty_x];
                    self.board[empty_y + 1][empty_x] = ' ';
                    if self.moves < 1000 {
                        self.moves += 1;
                    }
                }
            }
            KB_RIGHT => {
                if empty_x > 0 {
                    self.board[empty_y][empty_x] = self.board[empty_y][empty_x - 1];
                    self.board[empty_y][empty_x - 1] = ' ';
                    if self.moves < 1000 {
                        self.moves += 1;
                    }
                }
            }
            KB_LEFT if empty_x < 3 => {
                self.board[empty_y][empty_x] = self.board[empty_y][empty_x + 1];
                self.board[empty_y][empty_x + 1] = ' ';
                if self.moves < 1000 {
                    self.moves += 1;
                }
            }
            _ => {}
        }
    }

    fn move_tile(&mut self, p: turbo_vision::core::geometry::Point) {
        // Convert screen coordinates to local coordinates
        let local_x = p.x;
        let local_y = p.y;

        // Find the empty space
        let mut empty_idx = 0;
        for i in 0..16 {
            if self.board[i / 4][i % 4] == ' ' {
                empty_idx = i;
                break;
            }
        }

        let x = local_x / 3;
        let y = local_y;

        let clicked_idx = (y * 4 + x) as usize;
        let diff = clicked_idx as i32 - empty_idx as i32;

        match diff {
            -4 => self.move_key(turbo_vision::core::event::KB_DOWN),
            -1 => self.move_key(turbo_vision::core::event::KB_RIGHT),
            1 => self.move_key(turbo_vision::core::event::KB_LEFT),
            4 => self.move_key(turbo_vision::core::event::KB_UP),
            _ => {}
        }
    }

    fn win_check(&mut self) {
        if self
            .board
            .iter()
            .flatten()
            .copied()
            .eq("ABCDEFGHIJKLMNO ".chars())
        {
            self.solved = true;
        }
    }
}

impl View for PuzzleView {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        let width = self.core.bounds.width_clamped() as usize;

        // Color map for alternating tile colors
        let map = [0, 1, 0, 1, 1, 0, 1, 0, 0, 1, 0, 1, 1, 0, 1];

        let color_normal = Attr::new(TvColor::LightGray, TvColor::Blue);
        let color_alt = Attr::new(TvColor::White, TvColor::Cyan);
        let color_back = Attr::new(TvColor::LightGray, TvColor::Blue);

        for i in 0..4 {
            let mut buf = DrawBuffer::new(width);
            buf.move_char(0, ' ', color_back, width);

            if i == 1 {
                buf.move_str(13, "Moves", color_back);
            }
            if i == 2 {
                let moves_str = format!("{}", self.moves);
                buf.move_str(14, &moves_str, color_back);
            }

            for j in 0..4 {
                let tile = self.board[i][j];
                let tile_str = format!(" {tile} ");

                let color = if tile == ' ' || self.solved {
                    color_normal
                } else {
                    let tile_idx = (tile as usize).saturating_sub('A' as usize);
                    if tile_idx < 15 && map[tile_idx] == 1 {
                        color_alt
                    } else {
                        color_normal
                    }
                };

                buf.move_str(j * 3, &tile_str, color);
            }

            write_line_to_terminal(terminal, 0, i as i16, &buf);
        }
    }

    fn handle_event(&mut self, event: &mut Event) {
        if self.solved && (event.what == EventType::Keyboard || event.what == EventType::MouseDown)
        {
            self.scramble();
            event.what = EventType::Nothing;
            return;
        }

        match event.what {
            EventType::MouseDown => {
                self.move_tile(event.mouse.pos);
                self.win_check();
                event.what = EventType::Nothing;
            }
            EventType::Keyboard => {
                self.move_key(event.key_code);
                self.win_check();
                event.what = EventType::Nothing;
            }
            _ => {}
        }
    }

    fn update_cursor(&self, _terminal: &mut Terminal) {}

    fn set_palette_chain(
        &mut self,
        node: Option<turbo_vision::core::palette_chain::PaletteChainNode>,
    ) {
        self.palette_chain = node;
    }

    fn get_palette_chain(&self) -> Option<&turbo_vision::core::palette_chain::PaletteChainNode> {
        self.palette_chain.as_ref()
    }

    fn get_palette(&self) -> Option<turbo_vision::core::palette::Palette> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn show_puzzle_placeholder(app: &mut Application) {
    // Create non-resizable window using builder pattern
    // Window: 20 wide x 6 tall
    let mut window = WindowBuilder::new()
        .bounds(Rect::new(1, 1, 21, 7))
        .title("Puzzle")
        .resizable(false) // Non-resizable (like TDialog)
        .build();

    // Puzzle view fills interior (window 20x6 - frame 2x2 = interior 18x4)
    // Coordinates relative to window interior (starts at 0,0)
    let puzzle_view = PuzzleView::new(Rect::new(0, 0, 18, 4));
    window.add(puzzle_view);

    app.desktop.add(window);
}

fn show_open_file_dialog(app: &mut Application, crab: &Rc<RefCell<CrabWidget>>) {
    // Pause the crab animation before showing dialog
    crab.borrow_mut().pause();

    let (width, height) = app.terminal.size();

    // Create centered file dialog
    let dialog_width = 62i16;
    let dialog_height = 18i16;
    let dialog_x = (width - dialog_width) / 2;
    let dialog_y = (height - dialog_height - 2) / 2;

    let mut file_dialog = FileDialogBuilder::new()
        .bounds(Rect::new(
            dialog_x,
            dialog_y,
            dialog_x + dialog_width,
            dialog_y + dialog_height,
        ))
        .title("Open File")
        .wildcard("*.*")
        .build();

    if let Some(path) = file_dialog.execute(app) {
        // Show selected file in a message box
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("(unknown)");
        let msg = format!(
            "Selected file:\n{}\n\nFull path:\n{}",
            filename,
            path.display()
        );
        use turbo_vision::views::msgbox::{MsgBox, message_box};
        message_box(app, &msg, MsgBox::INFORMATION | MsgBox::OK_BUTTON);
    }

    // Hide cursor after dialog closes (file dialog may have left it visible)
    let _ = app.terminal.hide_cursor();

    // Start the crab animation after dialog is closed
    crab.borrow_mut().start();
}

fn show_chdir_dialog(app: &mut Application) {
    // Use the standard ChDirDialog
    let mut chdir_dialog = ChDirDialog::new(None);

    if let Some(new_dir) = chdir_dialog.execute(app) {
        // Directory was changed successfully
        let msg = format!("Changed to: {}", new_dir.display());
        use turbo_vision::views::msgbox::{MsgBox, message_box};
        message_box(app, &msg, MsgBox::INFORMATION | MsgBox::OK_BUTTON);
    }
}

/// Update menu command states based on current desktop state
/// Matches Borland: `TProgram::idle()` checks window count and updates command states
fn update_menu_states(app: &Application) {
    let has_window = app.desktop.child_count() > 0;

    // CM_CLOSE: enabled only if there's at least one window open
    // Matches Borland: cmClose is disabled when no windows are open
    if has_window {
        command_set::enable_command(CM_CLOSE);
    } else {
        command_set::disable_command(CM_CLOSE);
    }
}

/// Setup panic handler to log crashes to crash.log
fn setup_panic_handler() {
    std::panic::set_hook(Box::new(|panic_info| {
        use std::io::Write;
        let mut log_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("crash.log")
            .unwrap();

        let timestamp = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        writeln!(log_file, "\n=== PANIC at timestamp {timestamp} ===").unwrap();
        writeln!(log_file, "{panic_info}").unwrap();

        if let Some(location) = panic_info.location() {
            writeln!(
                log_file,
                "Location: {}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
            .unwrap();
        }

        if let Some(message) = panic_info.payload().downcast_ref::<&str>() {
            writeln!(log_file, "Message: {message}").unwrap();
        } else if let Some(message) = panic_info.payload().downcast_ref::<String>() {
            writeln!(log_file, "Message: {message}").unwrap();
        }

        writeln!(log_file, "Backtrace:").unwrap();
        writeln!(log_file, "{:?}", std::backtrace::Backtrace::capture()).unwrap();
        writeln!(log_file, "=== END PANIC ===\n").unwrap();

        eprintln!("PANIC! Details written to crash.log");
    }));
}

/// Initialize application with menu bar, status line, and widgets
/// Returns (app, clock, `crab_widget`)
fn init_application()
-> turbo_vision::core::error::Result<(Application, ClockView, Rc<RefCell<CrabWidget>>)> {
    let mut app = Application::new()?;
    let (width, height) = app.terminal.size();

    // Create menu bar
    let menu_bar = create_menu_bar(width);
    app.set_menu_bar(menu_bar);

    // Create status line
    let status_line = create_status_line(width, height);
    app.set_status_line(status_line);

    // Create clock view (right side of menu bar)
    let clock_width = 9; // "HH:MM:SS" format + space
    let clock = ClockView::new(Rect::new(width - clock_width, 0, width, 1));

    // Create animated crab widget on the right side of the status bar
    let crab_widget = Rc::new(RefCell::new(CrabWidget::new(
        width - CrabWidget::WIDTH,
        height - 1,
    )));
    app.add_overlay_widget(Shared::new(Rc::clone(&crab_widget)));

    Ok((app, clock, crab_widget))
}

/// Handle event routing through menu bar, status line, and desktop.
///
/// Each view gets the event in its own coordinate space (through
/// `dispatch_to_child`), as `Application::handle_event` does: the desktop
/// starts below the menu bar and the status line sits on the last row, so
/// handing them screen coordinates puts every click one row (or the whole
/// screen) off.
fn handle_event_routing(app: &mut Application, event: &mut Event) {
    // Convert global keyboard shortcuts to commands
    handle_global_shortcuts(event);

    // Menu bar handles events first
    if let Some(ref mut menu_bar) = app.menu_bar {
        dispatch_to_child(menu_bar, event);

        // Check for cascading submenu
        if event.what == EventType::Keyboard || event.what == EventType::MouseUp {
            if let Some(command) = menu_bar.check_cascading_submenu(&mut app.terminal) {
                if command != 0 {
                    *event = Event::command(command);
                }
            }
        }
    }

    // Status line handles events
    if let Some(ref mut status_line) = app.status_line {
        dispatch_to_child(status_line, event);
    }

    // Desktop handles events
    dispatch_to_child(&mut app.desktop, event);
}

/// Handle command events
/// Returns true if redraw is needed
fn handle_commands(
    app: &mut Application,
    command: u16,
    crab_widget: &Rc<RefCell<CrabWidget>>,
) -> bool {
    match command {
        CM_QUIT => {
            app.running = false;
            false
        }
        CM_ABOUT => {
            show_about_dialog(app);
            true
        }
        CM_ASCII_TABLE => {
            show_ascii_table(app);
            true
        }
        CM_CALCULATOR => {
            show_calculator_placeholder(app);
            true
        }
        CM_CALENDAR => {
            show_calendar_placeholder(app);
            true
        }
        CM_PUZZLE => {
            show_puzzle_placeholder(app);
            true
        }
        CM_OPEN => {
            show_open_file_dialog(app, crab_widget);
            true
        }
        CM_CHDIR => {
            show_chdir_dialog(app);
            true
        }
        CM_START_CRAB => {
            crab_widget.borrow_mut().start();
            false
        }
        CM_PAUSE_CRAB => {
            crab_widget.borrow_mut().pause();
            false
        }
        CM_NEXT => {
            app.desktop.select_next();
            false
        }
        CM_PREV => {
            app.desktop.select_prev();
            false
        }
        CM_TILE => {
            app.desktop.tile();
            false
        }
        CM_CASCADE => {
            app.desktop.cascade();
            false
        }
        CM_ZOOM => {
            app.desktop.zoom_top_window();
            false
        }
        CM_CLOSE => {
            let window_count = app.desktop.child_count();
            if window_count > 0 {
                app.desktop.remove_child(window_count - 1);
            }
            true
        }
        _ => false,
    }
}

/// Main event loop
fn run_event_loop(
    app: &mut Application,
    clock: &mut ClockView,
    crab_widget: &Rc<RefCell<CrabWidget>>,
) -> turbo_vision::core::error::Result<()> {
    while app.running {
        // Update menu states based on current desktop state (before drawing)
        update_menu_states(app);

        // Draw everything
        app.draw();
        app.terminal.draw_view(clock);
        app.terminal.flush()?;

        // Poll for events
        if let Ok(Some(mut event)) = app
            .terminal
            .poll_event(std::time::Duration::from_millis(50))
        {
            // Route event through UI components
            handle_event_routing(app, &mut event);

            // Handle command events
            if event.what == EventType::Command {
                let needs_redraw = handle_commands(app, event.command, crab_widget);

                // Redraw if needed (after modal dialogs)
                if needs_redraw {
                    app.draw();
                    app.terminal.draw_view(clock);
                    app.terminal.flush()?;
                }
            }
        }

        // Idle processing and cleanup
        app.idle();
        let _ = app.desktop.remove_closed_windows();
        app.desktop.handle_moved_windows(&mut app.terminal);
    }

    Ok(())
}

fn main() -> turbo_vision::core::error::Result<()> {
    // Setup panic handler
    setup_panic_handler();

    // Initialize application (menu, status, clock, crab widget)
    let (mut app, mut clock, crab_widget) = init_application()?;

    // Initial draw
    app.terminal.draw_view(&mut app.desktop);
    if let Some(ref mut menu_bar) = app.menu_bar {
        app.terminal.draw_view(menu_bar);
    }
    if let Some(ref mut status_line) = app.status_line {
        app.terminal.draw_view(status_line);
    }
    app.terminal.draw_view(&mut clock);
    app.terminal.flush()?;

    // Show about dialog on startup
    show_about_dialog(&mut app);

    // Start application
    app.running = true;

    // Run main event loop
    run_event_loop(&mut app, &mut clock, &crab_widget)?;

    Ok(())
}
