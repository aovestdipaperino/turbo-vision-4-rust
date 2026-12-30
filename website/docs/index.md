---
hide:
  - navigation
---

# Turbo Vision for Rust

<div class="tv-hero" markdown>

<div class="tv-hero__text" markdown>

<p class="tv-tagline">The Borland text-mode UI framework, rebuilt in Rust. Menus, windows, dialogs,
validators, editors and palettes, drawn in a terminal, on a desktop that still looks like 1991.</p>

[Get started](getting-started.md){ .md-button .md-button--primary }
[What's new](whats-new.md){ .md-button }
[Browse the user guide](guide/index.md){ .md-button }

</div>

<div class="tv-hero__box">
<img class="tv-box" src="assets/box-4-2.jpg"
     srcset="assets/box-4-2.jpg 900w, assets/box-4-2@2x.jpg 1122w"
     sizes="(max-width: 76em) 20rem, 24rem"
     width="740" height="925" loading="eager" decoding="async"
     alt="A shrink-wrapped 1990s software box reading Turbo Vision, Text-Mode UI Framework, version 4.2, with 42 examples, MIT licensed, on crates.io, a screenshot of a Calendar, a Puzzle, a Calculator and an ASCII table with an About dialog on top, and a yellow starburst sticker reading Now For Rust">
</div>

</div>

## What it gives you

The crate is a full port of Borland's class library, not a lookalike. The class tree
`TView` &rarr; `TGroup` &rarr; `TWindow` &rarr; `TDialog` survives as a stack of Rust traits, the
event model is the same three-phase dispatch, the palettes are the original Borland colour tables,
and the commands still start at `cmQuit`. If you wrote Turbo Vision in Pascal or C++ you already
know most of this library.

<div class="grid cards" markdown>

-   :material-application-outline: **An application shell**

    A menu bar, a status line, a desktop with draggable, resizable, shadowed windows, and
    a modal loop that behaves like `TProgram::run`.

-   :material-form-textbox: **Real controls**

    Input lines, buttons, check boxes, radio buttons, list boxes, combo boxes, scroll bars,
    trees, tables, split panes, progress bars, sliders, tooltips and history dropdowns. Tables
    and list boxes can also read their rows from a lazy source instead of holding them all in
    memory, and tables can freeze their first rows and columns like a spreadsheet.

-   :material-check-decagram: **Validators**

    Filter, range and picture validators, wired into input lines the way Borland wired them,
    so a dialog refuses to close on bad data.

-   :material-file-document-edit: **An editor**

    A text editor view with selection, clipboard, undo and syntax highlighting, plus the
    file-open and change-directory dialogs that go with it.

-   :material-palette: **The Borland palettes**

    The palette chain is pushed down the view tree at draw time, so a control picks up its
    colour from the window that owns it, exactly as the original did.

-   :material-translate: **Translations**

    Every string the library shows is a Project Fluent message, shipped in English, Spanish,
    Catalan and German. Your application adds its own messages and languages, switches language while it
    runs, and tests its translation files. Dialogs size themselves to the translated text.
    See [Chapter 19](guide/chapter-19.md). Contributed by [Antoni Aloy](https://github.com/aaloy).

-   :material-console-network: **A terminal layer**

    A `Backend` trait with a crossterm implementation and a mock terminal your tests can draw
    into and read cells back from. An SSH server, remote input over TCP, Kitty/ANSI graphics and
    a log window live in the companion [tv-extensions](extensions/index.md)
    crate.

</div>

## Thirty seconds of code

```rust
use turbo_vision::core::status_data::StatusItemBuilder;
use turbo_vision::prelude::*;
use turbo_vision::views::status_line::StatusLine;

fn main() -> turbo_vision::core::error::Result<()> {
    let mut app = Application::new()?;

    let (w, h) = app.terminal.size();
    app.set_status_line(StatusLine::new(
        Rect::new(0, h as i16 - 1, w as i16, h as i16),
        vec![
            StatusItemBuilder::new()
                .text("~Alt-X~ Exit")
                .key("Alt+X")
                .command(CM_QUIT)
                .build(),
        ],
    ));

    app.run();
    Ok(())
}
```

## Where to go next

| If you want to | Read |
|---|---|
| Build your first application | [Getting started](getting-started.md) then [Chapter 1](guide/chapter-01.md) |
| Follow a complete worked project | [The biorhythm calculator tutorial](tutorials/biorhythm.md) |
| Understand the trait layering | [Views and groups](guide/chapter-08.md), [the class diagram](reference/class-diagram.md) and [the design document](reference/design.md) |
| Port a C++ Turbo Vision program | [The application model, side by side](compare/app-model.md) |
| Translate your application | [Chapter 19, Localization](guide/chapter-19.md) |
| See what changed recently | [What's new](whats-new.md) |
| Move an existing project onto 4.0.0 | [The 4.0 upgrade guide](reference/upgrading-4.0.md) |
| Move an existing project onto 3.0.0 | [The 3.0 upgrade guide](reference/upgrading.md) |

## It looks like this

<div class="grid" markdown>

![A Pascal source file open in the editor, with syntax highlighting and a breakpoint gutter](assets/captures/pascal_ide.png)

![A dialog of validated input fields: digits only, numeric ranges and picture masks](assets/captures/validator.png)

![Tabbed pages of new controls, with combo boxes, a spinner and a progress bar](assets/captures/new_controls.png)

![A biorhythm chart drawn in coloured text cells](assets/captures/biorhythm.png)

![A dark theme in true colors: a dialog of controls and a window in the corner of the desktop](assets/captures/true_color_night.png)

![The same program in a light theme, with a menu of checked options open](assets/captures/true_color_paper.png)

</div>

## Credits

Built by Enzo Lombardi, from Borland's original Turbo Vision 2.0 and the
[kloczek C++ port](https://github.com/kloczek/tvision). MIT licensed.

Translations, in 4.2, are the work of [Antoni Aloy](https://github.com/aaloy), who also gave `Table` cell formats and fixed
a long run of bugs with accented text and message boxes. Thank you.

True-color themes, German and most of the fixes in 4.4 are the work of
[Thomas Tanner](https://github.com/ttanner). Thank you.
