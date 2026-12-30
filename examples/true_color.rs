// (C) 2026 - Enzo Lombardi

//! True-color themes, shadow colors and screen settings, switched from menus.
//!
//! What each menu item calls:
//!
//! - **Theme**: `Application::set_colors`, which gives the entries of the
//!   application palette as RGB attributes.
//! - **Options | Shadow color**: `view::set_shadow_attr`, one attribute for all
//!   shadows instead of darkened cells.
//! - **Options | Windows to the edge**: `state::set_shadow_in_limits(false)`,
//!   which lets a window touch the far edges of the desktop. The window in the
//!   corner is placed again, so the difference shows at once.
//! - **Options | Redraw after a pause**: `Terminal::set_redraw_after_pause`. On
//!   macOS, press Cmd+K to clear the terminal, wait a second and press a key.
//!
//! Run with: `cargo run --example true_color`

use std::cell::Cell;
use std::time::Duration;
use turbo_vision::app::{AppHandler, Application};
use turbo_vision::core::command::{CM_QUIT, CM_USER, CommandId};
use turbo_vision::core::event::Event;
use turbo_vision::core::geometry::Rect;
use turbo_vision::core::menu_data::{Menu, MenuBuilder, MenuItemBuilder};
use turbo_vision::core::palette::{Attr, TvColor, colors, palettes};
use turbo_vision::core::state::{Grow, set_shadow_in_limits, shadow_in_limits};
use turbo_vision::core::status_data::StatusItemBuilder;
use turbo_vision::views::background::Background;
use turbo_vision::views::button::Button;
use turbo_vision::views::cluster_group::{CheckBoxes, RadioButtons};
use turbo_vision::views::dialog::Dialog;
use turbo_vision::views::input_line::InputLine;
use turbo_vision::views::menu_bar::{MenuBar, SubMenu};
use turbo_vision::views::static_text::StaticText;
use turbo_vision::views::status_line::StatusLine;
use turbo_vision::views::view::{set_shadow_attr, shadow_attr};
use turbo_vision::views::window::Window;
use turbo_vision::views::{GroupLike, Handle, View, ViewId};

const CLASSIC: CommandId = CM_USER + 300;
const NIGHT: CommandId = CM_USER + 301;
const PAPER: CommandId = CM_USER + 302;
const SHADOW_COLOR: CommandId = CM_USER + 303;
const TO_THE_EDGE: CommandId = CM_USER + 304;
const REDRAW: CommandId = CM_USER + 305;

/// The entry of the application palette that colors the shadow of a button.
const BUTTON_SHADOW_ENTRY: usize = 46;

/// RGB values for the 16 colors, by the number the palette's bytes use.
struct Theme {
    /// Text colors, 0 to 15.
    text: [u32; 16],
    /// Background colors, 0 to 7.
    ground: [u32; 8],
    /// Text and background of the desktop's pattern.
    desktop: (u32, u32),
    /// Text and background under a shadow, when that option is on.
    shadow: (u32, u32),
}

#[rustfmt::skip]
const NIGHT_THEME: Theme = Theme {
    text: [
        0xD8DEE9, 0x8FB3FF, 0xA3BE8C, 0x88C0D0, 0xFF8F87, 0xC9A0DC, 0xD9A066, 0xC0C7D6,
        0x7A8296, 0x9DB8FF, 0xB5E48C, 0x9BE7FF, 0xFFA8A0, 0xF0A6E0, 0xFFD479, 0xFFFFFF,
    ],
    ground: [
        0x11131A, 0x1F2540, 0x2F6B54, 0x2C3654, 0x5A2A33, 0x46305A, 0x4F3E28, 0x2B2F3A,
    ],
    desktop: (0x262B3B, 0x161923),
    shadow: (0x565E73, 0x07080C),
};

#[rustfmt::skip]
const PAPER_THEME: Theme = Theme {
    text: [
        0x2E2A25, 0x1F4E8C, 0x2F6B3F, 0x1F6F78, 0xA63228, 0x7A3B84, 0x8A5A1E, 0x4A453D,
        0x958C7C, 0x2A66B8, 0x2F7D3C, 0x17697A, 0xC0392B, 0x9B3FA0, 0xA8480F, 0x14110E,
    ],
    ground: [
        0xB9AE98, 0xFBF6E9, 0xC5DDB4, 0xE6DBBF, 0xF0C4BC, 0xE2CBE6, 0xE8D3AE, 0xF3EAD6,
    ],
    desktop: (0xC2B596, 0xD6CAAE),
    shadow: (0x8A7F69, 0xAA9E84),
};

fn rgb(value: u32) -> TvColor {
    let [_, r, g, b] = value.to_be_bytes();
    TvColor::Rgb { r, g, b }
}

fn attr((text, ground): (u32, u32)) -> Attr {
    Attr::new(rgb(text), rgb(ground))
}

impl Theme {
    /// Every entry of the standard palette, with its two colors looked up here.
    fn colors(&self) -> Vec<Attr> {
        let mut colors: Vec<Attr> = palettes::CP_APP_COLOR
            .iter()
            .map(|&byte| {
                let text = self.text[usize::from(byte & 0x0F)];
                let ground = self.ground[usize::from(byte >> 4 & 0x07)];
                attr((text, ground))
            })
            .collect();
        // The shadow is the text color of its entry, black in the original.
        colors[BUTTON_SHADOW_ENTRY - 1].fg = rgb(self.shadow.1);
        colors
    }
}

thread_local! {
    // A menu item asks a plain function for its check mark, so the two
    // settings that the library has no getter for are kept here.
    static THEME: Cell<CommandId> = const { Cell::new(CLASSIC) };
    static REDRAWS: Cell<bool> = const { Cell::new(false) };
}

fn theme() -> Option<&'static Theme> {
    match THEME.get() {
        NIGHT => Some(&NIGHT_THEME),
        PAPER => Some(&PAPER_THEME),
        _ => None,
    }
}

/// The attribute the Shadow color option gives in the current theme.
fn shadow_color() -> Attr {
    theme().map_or(Attr::new(TvColor::DarkGray, TvColor::Black), |theme| {
        attr(theme.shadow)
    })
}

struct Demo {
    background: Handle<Background>,
    corner: ViewId,
}

impl Demo {
    fn new(app: &mut Application) -> Self {
        // The desktop's own background has fixed colors; this one, below the
        // windows, follows the theme.
        let background = app.desktop.add_typed(background(app.desktop.extent()));
        let mut demo = Self {
            background,
            corner: add_corner_window(app),
        };
        app.desktop.add(controls());
        demo.set_theme(app, CLASSIC);
        demo
    }

    fn set_theme(&mut self, app: &mut Application, theme_command: CommandId) {
        THEME.set(theme_command);
        app.set_colors(theme().map(Theme::colors));
        if shadow_attr().is_some() {
            set_shadow_attr(Some(shadow_color()));
        }
        if let Some(view) = app.desktop.get_mut(self.background) {
            *view = background(view.bounds());
        }
    }
}

impl AppHandler for Demo {
    fn handle_command(&mut self, app: &mut Application, command: CommandId, _: &Event) -> bool {
        match command {
            CLASSIC | NIGHT | PAPER => self.set_theme(app, command),
            SHADOW_COLOR => {
                set_shadow_attr(shadow_attr().is_none().then(shadow_color));
            }
            TO_THE_EDGE => {
                set_shadow_in_limits(!shadow_in_limits());
                app.desktop.remove_child_by_id(self.corner);
                self.corner = add_corner_window(app);
            }
            REDRAW => {
                REDRAWS.set(!REDRAWS.get());
                let pause = REDRAWS.get().then_some(Duration::from_secs(1));
                app.terminal.set_redraw_after_pause(pause);
            }
            _ => return false,
        }
        true
    }
}

fn background(bounds: Rect) -> Background {
    let color = theme().map_or(colors::DESKTOP, |theme| attr(theme.desktop));
    let mut background = Background::new(bounds, '░', color);
    background.set_grow_mode(Grow::HI_X | Grow::HI_Y);
    background
}

/// A window that asks for the far corner of the desktop.
///
/// `Desktop::add` moves it so that its shadow fits, unless
/// `set_shadow_in_limits(false)` was called.
fn add_corner_window(app: &mut Application) -> ViewId {
    let far = app.desktop.extent().b;
    let bounds = Rect::new(far.x - 34, far.y - 8, far.x, far.y);
    let mut window = Window::new(bounds, "In the corner");
    window.add(StaticText::new(
        Rect::new(1, 1, 31, 5),
        "Options | Windows to the edge\nlets this window touch the\nedges of the desktop, with its\nshadow going past them.",
    ));
    app.desktop.add(window)
}

/// Controls in several states, to see the theme on.
fn controls() -> Dialog {
    let mut dialog = Dialog::new(Rect::new(4, 2, 48, 17), "Controls");
    dialog.add(StaticText::new(Rect::new(2, 1, 12, 2), "Name"));
    let mut name = InputLine::new(Rect::new(12, 1, 40, 2), 40);
    name.set_text("Ada Lovelace");
    dialog.add(name);
    let mut boxes = CheckBoxes::new(
        Rect::new(2, 3, 20, 6),
        vec!["~B~old".into(), "~I~talic".into(), "~U~nderline".into()],
    );
    boxes.set_checked(1, true);
    dialog.add(boxes);
    dialog.add(RadioButtons::new(
        Rect::new(22, 3, 40, 6),
        vec!["~L~eft".into(), "~C~entre".into(), "~R~ight".into()],
    ));
    dialog.add(StaticText::new(
        Rect::new(2, 7, 41, 9),
        "Pick a theme here or in the menu.\nAlt and a letter work from any field.",
    ));
    dialog.add(Button::new(
        Rect::new(2, 10, 14, 12),
        "Cl~a~ssic",
        CLASSIC,
        false,
    ));
    dialog.add(Button::new(
        Rect::new(16, 10, 27, 12),
        "~N~ight",
        NIGHT,
        false,
    ));
    dialog.add(Button::new(
        Rect::new(29, 10, 40, 12),
        "~P~aper",
        PAPER,
        false,
    ));
    dialog.set_initial_focus();
    dialog
}

fn menu_bar(width: i16) -> MenuBar {
    let checked = |text: &str, command, key: &str, on: fn() -> bool| {
        MenuItemBuilder::new()
            .text(text)
            .command(command)
            .key(key)
            .checked(on)
            .build()
    };
    let themes = Menu::from_items(vec![
        checked("~C~lassic", CLASSIC, "F2", || THEME.get() == CLASSIC),
        checked("~N~ight", NIGHT, "F3", || THEME.get() == NIGHT),
        checked("~P~aper", PAPER, "F4", || THEME.get() == PAPER),
    ]);
    let options = Menu::from_items(vec![
        checked("~S~hadow color", SHADOW_COLOR, "F7", || {
            shadow_attr().is_some()
        }),
        checked("~W~indows to the edge", TO_THE_EDGE, "F8", || {
            !shadow_in_limits()
        }),
        checked("~R~edraw after a pause", REDRAW, "F9", || REDRAWS.get()),
    ]);
    let mut bar = MenuBar::new(Rect::new(0, 0, width, 1));
    bar.add_submenu(SubMenu::new(
        "~F~ile",
        MenuBuilder::new()
            .item_key("E~x~it", CM_QUIT, "Alt+X")
            .build(),
    ));
    bar.add_submenu(SubMenu::new("~T~heme", themes));
    bar.add_submenu(SubMenu::new("~O~ptions", options));
    bar
}

fn main() -> turbo_vision::core::error::Result<()> {
    let mut app = Application::new()?;
    let (width, height) = app.terminal.size();
    app.set_menu_bar(menu_bar(width));
    let item = |text: &str, key: &str, command| {
        StatusItemBuilder::new()
            .text(text)
            .key(key)
            .command(command)
            .build()
    };
    app.set_status_line(StatusLine::new(
        Rect::new(0, height - 1, width, height),
        vec![
            item("~Alt-X~ Exit", "Alt+X", CM_QUIT),
            item("~F3~ Night", "F3", NIGHT),
            item("~F4~ Paper", "F4", PAPER),
            item("~F7~ Shadow", "F7", SHADOW_COLOR),
            item("~F8~ Edge", "F8", TO_THE_EDGE),
        ],
    ));
    let mut demo = Demo::new(&mut app);
    app.run_with(&mut demo);
    Ok(())
}
