// (C) 2025 - Enzo Lombardi
//! A label lights while the view it is linked to has the focus, as Borland's
//! `TLabel` does, and goes dark again when the focus moves on.

use std::time::Duration;

use turbo_vision::app::Application;
use turbo_vision::core::event::{Event, KB_TAB};
use turbo_vision::core::geometry::Rect;
use turbo_vision::core::palette::Attr;
use turbo_vision::test_util::test_terminal;
use turbo_vision::views::GroupLike;
use turbo_vision::views::dialog::Dialog;
use turbo_vision::views::input_line::InputLine;
use turbo_vision::views::label::Label;

/// The attribute of the "a" in the label "Name" and its column.
fn name_cell(app: &Application) -> (i16, Attr) {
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
    let mut app = Application::with_terminal(test_terminal(60, 24));
    let mut dialog = Dialog::new(Rect::new(2, 2, 50, 10), "Form");
    let mut label = Label::new(Rect::new(1, 1, 10, 2), "~N~ame");
    let name = dialog.add_typed(InputLine::new(Rect::new(12, 1, 40, 2), 30));
    dialog.add_typed(InputLine::new(Rect::new(12, 3, 40, 4), 30));
    label.set_link(name.id());
    dialog.add(Box::new(label));
    app.desktop.add(Box::new(dialog));
    app.draw();

    let (_, lit) = name_cell(&app);

    let injector = app.terminal.event_injector();
    let tab = |app: &mut Application| {
        injector.send(Event::keyboard(KB_TAB)).unwrap();
        let event = app
            .terminal
            .poll_event(Duration::from_millis(10))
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
