# Turbo Vision - Rust TUI Library

<p align="center">
  <a href="https://tv.enzolombardi.net/"><img src="https://img.shields.io/badge/docs-tv.enzolombardi.net-1a1a8c?style=flat-square&labelColor=101010" alt="Documentation"></a>
  <a href="https://crates.io/crates/turbo-vision"><img src="https://img.shields.io/crates/v/turbo-vision?style=flat-square&labelColor=101010" alt="crates.io"></a>
  <a href="https://ai.enzolombardi.net/"><img src="https://img.shields.io/badge/built%20with-AI-D97757?style=flat-square&labelColor=101010&logo=anthropic&logoColor=white" alt="Built with AI — part of Enzo Lombardi's AI portfolio"></a>
</p>

<p align="center">
  <b><a href="https://tv.enzolombardi.net/">Documentation site</a></b> &middot;
  <a href="https://tv.enzolombardi.net/getting-started/">Getting started</a> &middot;
  <a href="https://tv.enzolombardi.net/guide/">User guide</a> &middot;
  <a href="https://tv.enzolombardi.net/tutorials/">Tutorials</a> &middot;
  <a href="https://tv.enzolombardi.net/compare/app-model/">vs. C++</a> &middot;
  <a href="https://tv.enzolombardi.net/whats-new/">What's new</a> &middot;
  <a href="https://tv.enzolombardi.net/reference/upgrading/">Upgrading to 3.0</a> &middot;
  <a href="https://tv.enzolombardi.net/reference/upgrading-4.0/">Upgrading to 4.0</a>
</p>


<img src="https://raw.githubusercontent.com/aovestdipaperino/turbo-vision-4-rust/main/logo.png" alt="Turbo Vision Logo" width="384" align="right" />

A Rust implementation of the classic Borland Turbo Vision text user interface framework.

Full documentation, user guide, tutorials and a side-by-side comparison with the original
C++ application model live at **[tv.enzolombardi.net](https://tv.enzolombardi.net/)**.

**Version 4.5.0 - PRODUCTION READY** ✅

New in 4.5: 42 Kani formal verification proofs covering core primitives, terminal input parsing,
PNG/DEFLATE screenshot encoding, picture mask validation, and widget layout/clamping math, plus
fixes for every overflow, underflow, and infinite-loop edge case uncovered by the proofs (see
[KANI-BUGS.md](KANI-BUGS.md) and [What's new](https://tv.enzolombardi.net/whats-new/)).

New in 4.4: themes in true colors, a color of your own for shadows, windows that reach the edge of
the desktop, built-in German, letters that work in open menus, check boxes, radio buttons and the
file list, and a run of window and mouse fixes, contributed by
[Thomas Tanner](https://github.com/ttanner). 4.4.1 adds Italian. See [What's new](https://tv.enzolombardi.net/whats-new/).

New in 4.3: labels, lists, menu boxes, the input box and modal dialogs draw and behave as
Borland's Turbo Vision 2.0 by default (labels light with their focused field, lists keep their
margin and say `<empty>`, menus keep `TMenuBox`'s outer column and stay on screen), plus windows
that cannot be closed, list boxes linked to a scroll bar and removable overlay widgets. See
[What's new](https://tv.enzolombardi.net/whats-new/).

New in 4.2: translations (English, Spanish and Catalan built in, your own languages added with
Project Fluent), contributed by [Antoni Aloy](https://github.com/aaloy). See
[Chapter 19](docs/user-guide/Chapter-19-Localization.md).

Based on
kloczek Borland Turbo Vision C++ port [here](https://github.com/kloczek/tvision)

Other C++ implementations:
- [Magiblot Turbo Vision for C++](https://github.com/magiblot/tvision)
- [Borland Original Turbo Vision 2.0.3 code](http://www.sigala.it/sergio/tvision/source/tv2orig.zip)

This port achieves **100% API parity** with
kloczek port of Borland Turbo Vision C++. All features from the original framework have been implemented. While the codebase is complete and production-ready, it may contain bugs. Please report any issues you encounter!

## Screenshots

### Showcase: Multiple Windows

The showcase demo with Calculator, Calendar, ASCII Table, and Puzzle windows demonstrating overlapping window management, z-ordering, and shadows.

![Showcase](screenshots/showcase-v2.png)

### Code Editor

A full-featured text editor (`pascal_ide`) editing its own source code, with menu bar, status line, and scrollable editing area.

![Code Editor](screenshots/code-editor-v2.png)

### Help Window

Context-sensitive help system (F1) with scrollable content, rendered over the editor window.

![Help Window](screenshots/help-window-v2.png)

### File System Tree

A tree view widget displaying a hierarchical file system with expandable/collapsible directories, keyboard navigation, and selection highlighting.

![File System Tree](screenshots/file-tree-v2.png)

### File Chooser Dialog

The built-in file dialog with directory navigation, file list, and keyboard/mouse support.

![File Dialog](screenshots/file-dialog-v2.png)

## Features

- **Complete UI Component Set**: Windows, dialogs, buttons, input fields, menus, status bars, scrollbars
- **Z-Order Management**: Click any non-modal window to bring it to the front
- **Modal Dialog Support**: Modal dialogs block interaction with background windows
- **Borland-Accurate Styling**: Menu borders and shadows match original Borland Turbo Vision
- **Scrollable Views**: Built-in scrollbar support with keyboard navigation
- **Text Viewer**: Ready-to-use scrollable text viewer with line numbers
- **Event-Driven Architecture**:
  - Three-phase event processing (PreProcess → Focused → PostProcess)
  - Event re-queuing for deferred processing
  - Owner-aware broadcast system to prevent echo back to sender
- **Mouse Support**: Full mouse support for buttons, menus, status bar, dialog close buttons, scroll wheel, and double-click detection
- **Window Dragging and Resizing**: Drag windows by title bar, resize by bottom-right corner
- **Owner-Relative Layout**: Children keep coordinates relative to their owner, as in Borland's `TView::origin`; views draw at `(0,0)` and the owners translate (see `docs/OWNER-COORDINATES.md`)
- **Color Support**: 16-color palette with Borland-accurate attribute system and context-aware remapping
- **Text Styling**: Bold, dim, italic, underline, reverse, and strikethrough attributes — composable via `Attr::new(fg, bg).bold().italic()`, emitted as real SGR codes on the terminal and in ANSI dumps (see `cargo run --example text_styling`)
- **Editor Selection**: Stream selection (Shift+arrows / drag) plus rectangular **block selection** with columnar copy/cut and single-step undo, switched with the global block-edit mode (`Application::set_block_edit_mode`, `CM_TOGGLE_BLOCK_MODE`) rather than a modifier key; `CM_SELECT_ALL` command and Ctrl+A select all content of the focused window
- **Cross-Platform**: Built on crossterm for wide terminal compatibility
- **Modal Dialogs**: Built-in support for modal dialog execution
- **Focus Management**: Tab navigation and keyboard shortcuts
- **Screen Capture**: F12 saves an ASCII (ANSI) dump of the whole screen; Ctrl+F12 saves a PNG screenshot. Programmatic dumps of screen/views/regions via `dump_screen`/`dump_region`/`dump_to_file`
- **`screenshot` Feature** (on by default): the PNG capture and its embedded 8x16 font; build with `--no-default-features --features native` to leave it out (F12 dumps and the capture hook still work)

## Extensions

Niche features that version on their own pace live in the separate
[`tv-extensions`](https://github.com/aovestdipaperino/tv-extensions) crate: an
SSH server (`ssh`), remote input over TCP for testing and automation
(`remote-input`), Kitty images and ANSI-art backgrounds (`graphics`), the log
window and terminal widget (`log`), a CSV table editor (`csv`), host-driven
embedding for a non-terminal host such as a WASM guest (`host`, no feature
flag), plus `ScrollPane` and popup menus (no feature flag). See
[UPGRADING-TO-4.0.md](UPGRADING-TO-4.0.md) if you used any of these from core
before 4.0.0.

## Quick Start

```rust
use turbo_vision::prelude::*;

fn main() -> turbo_vision::core::error::Result<()> {
    // Create a window
    let mut dialog = turbo_vision::views::dialog::DialogBuilder::new().bounds(Rect::new(10, 5, 50, 15)).title("My First Dialog").build();

    // Create a button and add it to the window
    let button = turbo_vision::views::button::Button::new(Rect::new(26, 6, 36, 8), "Quit", turbo_vision::core::command::CM_OK, true);
    dialog.add(Box::new(button));

    // Create the application and add the dialog to its desktop
    let mut app = Application::new()?;
    app.desktop.add(Box::new(dialog));

    // Event loop
    app.running = true;
    while app.running {
        app.desktop.draw(&mut app.terminal);
        app.terminal.flush()?;
        if let Ok(Some(mut event)) = app.terminal.poll_event(std::time::Duration::from_millis(50)) {
            app.desktop.handle_event(&mut event);
            if event.command == CM_OK {
                // Handle button click
                app.running = false;
            }
        }
    }
    Ok(())
}
```

**Tip**: Capture the screen at any time —
- **F12** saves an ASCII (ANSI-colored) dump of the whole screen to `screen-YYYYMMDD-HHMMSS.ans` (view it with `cat` or `less -R`).
- **Ctrl+F12** saves a PNG screenshot of the whole screen to `screenshot-YYYYMMDD-HHMMSS.png`.

For programmatic use, see `Terminal::dump_screen(path)`, `Terminal::dump_region(...)`, and `Terminal::save_screenshot_png(path)`.

## Palette System

The color palette system accurately replicates Borland Turbo Vision's behavior:

- **Context-Aware Remapping**: Views automatically remap colors based on their container (Dialog, Window, or Desktop)
- **Owner Type Support**: Each view tracks its owner type for correct palette inheritance
- **Borland-Accurate Colors**: All UI elements (menus, buttons, labels, dialogs) match original Borland colors
- **Runtime Customization**: Change the entire application palette at runtime with `app.set_palette()` for custom themes

The palette system uses a three-level mapping chain:
1. View palette (e.g., Button, Label) → indices 1-31
2. Container palette (Dialog/Window) → remaps to indices 32-63
3. Application palette → final RGB colors

### Custom Palettes and Theming

You can customize the entire application palette at runtime to create custom themes:

```rust
// Create a custom palette (63 bytes, each encoding foreground << 4 | background)
let dark_palette = vec![/* 63 color bytes */];

// Set the palette - redraw happens automatically!
app.set_palette(Some(dark_palette));

// Reset to default Borland palette
app.set_palette(None);
```

See `examples/palette_themes_demo.rs` for a complete example with multiple themes.

## Module Overview

- **core**: Fundamental types (geometry, events, drawing, colors)
- **terminal**: Terminal I/O abstraction layer
- **views**: UI components (dialogs, buttons, menus, etc.)
- **app**: Application framework and event loop

## Documentation

This project includes extensive documentation for different audiences and use cases. Here's a recommended reading order based on your goals:

### 🚀 New to Turbo Vision? Start Here

If you're new to Turbo Vision frameworks, follow this path:

0. **[AGENTS.md](AGENTS.md)** - The Turbo Vision way in one page, the application skeleton, an index of every component, recipes and rules. Written for people and AI assistants alike; its examples are compiled as tests.
1. **Quick Start** (above) - Get a minimal example running
2. **[Examples Overview](examples/README.md)** - Browse 30+ working examples
   ```bash
   cargo run --example showcase    # Comprehensive feature showcase
   cargo run --example gallery     # Every component, live, with its code
   cargo run --bin pascal_ide     # Full-featured text editor
   ```
3. **[User Guide - Chapter 1](docs/user-guide/Chapter-01-Stepping-into-Turbo-Vision.md)** - Learn the basics
4. **[User Guide - Chapter 2](docs/user-guide/Chapter-02-Responding-to-Commands.md)** - Handle events and commands
5. **[User Guide - Chapter 3](docs/user-guide/Chapter-03-Adding-Windows.md)** - Create your first window

**Continue with**: Chapters 4-18 in the [User Guide](docs/user-guide/) for comprehensive coverage of all features.

### 🎯 Building Your First App

For practical application development:

1. **[Custom Application Example](docs/CUSTOM-APPLICATION-RUST-EXAMPLE.md)** - Complete walkthrough
2. **[Biorhythm Calculator Tutorial](docs/BIORHYTHM-CALCULATOR-TUTORIAL.md)** - Build a real app step-by-step
3. **[examples/showcase.rs](examples/showcase.rs)** - Study the comprehensive demo
4. **[pascal_ide source](examples/pascal_ide.rs)** - See a production-ready editor

### 🔧 Coming from Borland/C++ Turbo Vision?

If you're familiar with Borland Turbo Vision:

1. **[Architecture Overview](docs/user-guide/Chapter-07-Architecture-Overview.md)** - Understand Rust adaptations
2. **[Rust Implementation Reference](docs/RUST-IMPLEMENTATION-REFERENCE.md)** - Technical details
3. **[Turbo Vision Design](docs/TURBO-VISION-DESIGN.md)** - Complete design document
4. **[Class Diagram](docs/CLASS-DIAGRAM.md)** - How the core types compose, as a Mermaid diagram

**Key Differences**: The Rust port uses composition over inheritance, but maintains the same event loop patterns, drawing system, and API structure as Borland's original.

### 📚 Feature-Specific Guides

When you need specific functionality:

- **Palette & Colors**: [Palette System](docs/PALETTE-SYSTEM.md), [Borland Palette Chart](docs/BORLAND-PALETTE-CHART.md), [Chapter 14](docs/user-guide/Chapter-14-Palettes-and-Color-Selection.md)
- **Event Handling**: [Chapter 9 - Event-Driven Programming](docs/user-guide/Chapter-09-Event-Driven-Programming.md)
- **Forms & Input**: [Chapter 5 - Data Entry Forms](docs/user-guide/Chapter-05-Creating-Data-Entry-Forms.md), [Chapter 13 - Validation](docs/user-guide/Chapter-13-Data-Validation.md)
- **Text Editing**: [Chapter 15 - Editor and Text Views](docs/user-guide/Chapter-15-Editor-and-Text-Views.md)
- **Collections & Lists**: [Chapter 6 - Managing Data Collections](docs/user-guide/Chapter-06-Managing-Data-Collections.md)
- **Persistence**: [Serialization Guide](docs/SERIALIZATION-PERSISTENCE.md), [Quick Reference](docs/SERIALIZATION-QUICK-REFERENCE.md)
- **Application Structure**: [Chapter 10 - Application Objects](docs/user-guide/Chapter-10-Application-Objects.md)
- **Windows & Dialogs**: [Chapter 11 - Window and Dialog Box Objects](docs/user-guide/Chapter-11-Window-and-Dialog-Box-Objects.md)

### 📖 API Reference

For API lookups and function signatures:

- **[Documentation Index](docs/DOCUMENTATION-INDEX.md)** - Master index of all documentation
- **[Rust API Catalog](docs/RUST-API-CATALOG.md)** - Complete API listing
- **[API Catalog Index](docs/RUST-API-CATALOGUE-INDEX.md)** - Quick reference guide
- **Inline Docs**: Run `cargo doc --open` for generated documentation

### 🛠️ Contributing to the Project

If you want to modify or extend the codebase:

1. **[Rust Coding Guidelines](docs/RUST-CODING-GUIDELINES.md)** - Code style and best practices
2. **[Chapter 8 - Views and Groups](docs/user-guide/Chapter-08-Views-and-Groups.md)** - Understanding the view hierarchy
3. Study existing tests in `src/views/*/tests` modules

### 📂 Complete Documentation Structure

```
docs/
├── DOCUMENTATION-INDEX.md              # Master index
├── RUST-CODING-GUIDELINES.md          # Code style guide
├── CUSTOM-APPLICATION-RUST-EXAMPLE.md  # Complete app walkthrough
├── BIORHYTHM-CALCULATOR-TUTORIAL.md    # Step-by-step tutorial
├── PALETTE-SYSTEM.md                   # Color system explained
├── BORLAND-PALETTE-CHART.md            # Color reference
├── RUST-API-CATALOG.md                 # API reference
├── TURBO-VISION-DESIGN.md              # Complete design document
├── CLASS-DIAGRAM.md                    # Mermaid class diagram of the core types
├── HOW-TO-BUILD-AND-DEPLOY-WEBSITE.md  # Building and deploying the MkDocs site
├── SERIALIZATION-PERSISTENCE.md         # Saving/loading data
└── user-guide/                         # 19-chapter comprehensive guide
    ├── Chapter-01-Stepping-into-Turbo-Vision.md
    ├── Chapter-02-Responding-to-Commands.md
    ├── ... (Chapters 3-17)
    └── Chapter-18-Resources.md

examples/
├── README.md                           # Examples index with descriptions
├── showcase.rs                         # Comprehensive demo
├── biorhythm.rs                        # Complete calculator app
└── ... (30+ more examples)

demo/
└── pascal_ide.rs                      # Production text editor
```

### 🔗 Quick Links

- **Start Coding**: [Quick Start](#quick-start) → [Examples](examples/README.md)
- **Learn Concepts**: [User Guide Chapter 1](docs/user-guide/Chapter-01-Stepping-into-Turbo-Vision.md)
- **Build an App**: [Custom Application Example](docs/CUSTOM-APPLICATION-RUST-EXAMPLE.md)
- **Get Help**: [Documentation Index](docs/DOCUMENTATION-INDEX.md)
- **Report Issues**: [GitHub Issues](https://github.com/aovestdipaperino/turbo-vision-4-rust/issues)



## Status

Currently implements:
- ✅ Core drawing and event system
- ✅ Dialog boxes with frames and close buttons
- ✅ Buttons with keyboard shortcuts
- ✅ Static text labels (with centered text support)
- ✅ Input fields
- ✅ Menu bar with dropdowns and keyboard shortcut display
- ✅ Status line with hot spots (hover highlighting, context-sensitive hints)
- ✅ Desktop manager
- ✅ Scrollbars (vertical and horizontal)
- ✅ Scroller base class for scrollable views
- ✅ Indicator (position display)
- ✅ Text viewer with scrolling
- ✅ CheckBoxes and RadioButtons (single, or multi-item clusters with one bitmask value)
- ✅ ListBoxes (single selection, or multi-select with Space and Shift+click, lazy item provider)
- ✅ Memo (multi-line text editor)
- ✅ ProgressBar (determinate and marquee, three glyph styles)
- ✅ ComboBox (read-only field with a drop-down list)
- ✅ Spinner (numeric field with steppers, range-clamped)
- ✅ Slider (horizontal value slider, keyboard step and mouse drag)
- ✅ Table (grid with header row, sized columns, cell focus, optional column separators, lazy row provider)
- ✅ TabbedPane (enclosed tabs over a stack of pages)
- ✅ SplitPane (two panes with a draggable divider)
- ✅ Tooltip (hover hints for a dialog's controls)
- ✅ Mouse support (buttons, menus, status bar, close buttons, hover effects, listbox clicks, scroll wheel, double-click detection)
- ✅ Window dragging and resizing (drag by title bar, resize from bottom-right corner with minimum size constraints)
- ✅ Window closing (non-modal windows close with close button, modal dialogs convert to cancel)
- ✅ File Dialog (fully functional with mouse/keyboard support and directory navigation)
- ✅ ANSI Dump for debugging (dump screen/views to text files with colors)
- ✅ Input Validators (FilterValidator, RangeValidator with hex/octal, LookupValidator)
- ✅ Editor with search/replace and file I/O (load_file, save_file, save_as)
- ✅ EditWindow (ready-to-use editor window wrapper)
- ✅ OS Clipboard integration (cross-platform with arboard)
- ✅ Help System (markdown-based with HelpFile, HelpViewer, HelpWindow, HelpContext)

## SSH Support

SSH support moved to [tv-extensions](https://github.com/aovestdipaperino/tv-extensions)
in 4.0.0: `tv_extensions::ssh` (feature `ssh`) serves TUI applications over SSH
connections the same way core's removed `ssh` feature did, built on the same
`Backend` trait abstraction — `SshBackend` plugs in beside `CrosstermBackend`,
and `InputParser` (still public in core) converts raw bytes to events either
way. See tv-extensions' [SSH docs](https://github.com/aovestdipaperino/tv-extensions/blob/main/docs/ssh.md)
and [UPGRADING-TO-4.0.md](UPGRADING-TO-4.0.md).

## Architecture

This implementation closely follows Borland Turbo Vision's architecture, adapted for Rust:

- **Event Loop**: `Application::run_with` takes an `AppHandler` for the program's own commands (Borland's `TApplication::handleEvent` and `idle` overrides); `Application::execute_modal` is the one modal loop behind `Dialog::execute`
- **Modal Dialogs**: Use Borland's `endModal()` pattern to exit event loops; `CloseOn` says which commands close a dialog
- **View Hierarchy**: Borland's `TView > TGroup > TWindow > TDialog` is expressed as layered traits over shared cores: every view owns a `ViewCore`, `GroupLike` and `WindowLike` carry `TGroup`'s and `TWindow`'s behaviour as `group_*` / `window_*` default methods, and a window-shaped type gets its `View` impl from `impl_view_for_window!` with overrides written inline. Overrides are late-bound: `Dialog::get_palette` is what `window_draw` paints with. See [docs/MISSING-INHERITANCE.md](docs/MISSING-INHERITANCE.md) for the analysis behind it.
- **Drawing**: Event-driven redraws with Borland's `drawUnderRect` pattern for efficient updates
- **Event System**:
  - Three-phase processing (PreProcess → Focused → PostProcess) matching Borland's `TGroup::handleEvent()`
  - Event re-queuing via `Terminal::put_event()` matching Borland's `TProgram::putEvent()`
  - Owner-aware broadcasts via `Group::broadcast()` matching Borland's `message(owner, ...)` pattern


### Class Diagram

A non-exhaustive map of the main types. Traits are marked `<<trait>>`; dashed hollow arrows are trait implementations, filled diamonds are ownership by value. The full page with notes lives in [docs/CLASS-DIAGRAM.md](docs/CLASS-DIAGRAM.md).

```mermaid
classDiagram
    direction TB

    class View {
        <<trait>>
        +bounds() Rect
        +set_bounds(Rect)
        +draw(Terminal)
        +handle_event(Event)
        +can_focus() bool
        +set_focus(bool)
        +state() StateFlags
        +options() u16
        +grow_mode() GrowFlags
    }

    class IdleView {
        <<trait>>
        +idle()
    }
    class Cluster {
        <<trait>>
        +cluster_state()
    }
    class ListViewer {
        <<trait>>
        +list_state()
        +item_count() usize
    }
    class MenuViewer {
        <<trait>>
        +menu_state()
    }
    class Editor {
        <<trait>>
        +undo()
        +redo()
        +cut() bool
        +copy() bool
        +paste() bool
    }
    class FileEditor {
        <<trait>>
        +load(PathBuf)
        +save()
        +save_as(PathBuf)
    }

    View <|-- IdleView
    View <|-- Cluster
    View <|-- ListViewer
    View <|-- MenuViewer
    View <|-- Editor
    Editor <|-- FileEditor

    class Application {
        +terminal: Terminal
        +desktop: Desktop
        +menu_bar: Option~MenuBar~
        +status_line: Option~StatusLine~
        +running: bool
        +run()
        +handle_event(Event)
    }

    class Desktop {
        -children: Group
        +add(Box~View~)
        +cascade()
        +tile()
        +bring_to_front(ViewId)
    }

    class Group {
        -children: Vec~Box~View~~
        -focused: usize
        -end_state: CommandId
        +add(Box~View~) ViewId
        +execute() CommandId
        +end_modal(CommandId)
        +broadcast(Event, owner)
    }

    class Window {
        -frame: Frame
        -interior: Group
        -number: Option~u8~
        -zoom_rect: Rect
        +add(Box~View~) ViewId
        +zoom(Rect)
    }

    class Frame {
        -title: String
        -resizable: bool
        -zoomable: bool
        +is_zoomed() bool
    }

    class Dialog {
        -window: Window
        -result: CommandId
        +execute(Application) CommandId
    }

    class MenuBar {
        -submenus: Vec~SubMenu~
    }
    class MenuBox
    class StatusLine {
        -items: Vec~StatusItem~
    }

    class Button {
        -title: String
        -command: CommandId
        -is_default: bool
    }
    class InputLine
    class StaticText
    class Label
    class CheckBox
    class RadioButton
    class ListBox
    class ScrollBar
    class Scroller
    class TextViewer
    class Memo
    class EditorWindow
    class FileEditorWindow

    class Event {
        +what: EventType
        +key_code: u16
        +mouse: MouseEvent
        +command: CommandId
        +clear()
    }
    class Terminal {
        +put_event(Event)
        +flush()
    }
    class Rect
    class Palette

    Application *-- Desktop
    Application *-- Terminal
    Application o-- MenuBar
    Application o-- StatusLine
    Desktop *-- Group
    Window *-- Frame
    Window *-- Group : interior
    Dialog *-- Window
    Group o-- "0..*" View : children
    Scroller o-- ScrollBar
    TextViewer o-- ScrollBar
    MenuBar ..> MenuBox : opens

    View <|.. Desktop
    View <|.. Group
    View <|.. Window
    View <|.. Frame
    View <|.. Dialog
    View <|.. MenuBar
    View <|.. StatusLine
    View <|.. Button
    View <|.. InputLine
    View <|.. StaticText
    View <|.. Label
    View <|.. ScrollBar
    View <|.. Scroller
    View <|.. TextViewer
    View <|.. Memo
    Cluster <|.. CheckBox
    Cluster <|.. RadioButton
    ListViewer <|.. ListBox
    MenuViewer <|.. MenuBar
    MenuViewer <|.. MenuBox
    Editor <|.. EditorWindow
    FileEditor <|.. FileEditorWindow

    View ..> Event : handles
    View ..> Terminal : draws to
    View ..> Rect : bounds
    View ..> Palette : colours from
```

## Project Statistics

```
===============================================================================
 Language            Files        Lines         Code     Comments       Blanks
===============================================================================
 Rust                  125        37315        28029         3557         5729
 |- Markdown           102         4695          332         3604          759
 (Total)                          42010        28361         7161         6488
===============================================================================
```

Generated with [tokei](https://github.com/XAMPPRocky/tokei) - includes inline documentation

**226 unit tests** - all passing ✅

## Star History

<a href="https://www.star-history.com/#aovestdipaperino/turbo-vision-4-rust&Date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=aovestdipaperino/turbo-vision-4-rust&type=Date&theme=dark" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=aovestdipaperino/turbo-vision-4-rust&type=Date" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=aovestdipaperino/turbo-vision-4-rust&type=Date" />
 </picture>
</a>

## License

MIT License - see [LICENSE](LICENSE) file for details.

