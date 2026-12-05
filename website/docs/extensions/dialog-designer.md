# Dialog designer and JSON dialogs

Lay out a Turbo Vision dialog with the mouse, try it, and save it as JSON;
then load the JSON in an application and give it its validation rules and
actions in code. The designer is in the spirit of TV Dialog Design, with
every control of turbo-vision core plus this crate's `AutoComplete` and
`DualList`, tab pages, group boxes and an error line.

Two parts, feature `dialog`:

- **The designer**, `examples/dialog_designer`: a Turbo Vision application
  that edits a dialog spec. Select one control or several, line them up
  with the Arrange menu, and keep dialogs and groups of controls as
  templates to start from or insert again.
- **The runtime**, `tv_extensions::dialog_spec`: `DialogSpec`, the JSON
  file, and `JsonDialog`, the live dialog built from it.

The `dialog` feature is not in a release yet, so depend on `main`:

```toml
[dependencies]
tv-extensions = { git = "https://github.com/aovestdipaperino/tv-extensions", branch = "main", features = ["dialog"] }
```

## The designer

```sh
cargo run --example dialog_designer --features native,dialog -- customer.json
```

The file is opened if it exists and created on the first save if not.

```text
  File  Edit  Arrange  Insert  Dialog  View  Help
░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░╔═[■]══════ Inspector ═════[▲]═╗░░
░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░║(not saved)                   ║░░
░░░╔═[■]═════════════════ Customer ═══════════════════╗░║                             ▲║░░
░░░║                                                  ║░║input "email"                ░║░░
░░░║  Name                                            ║░║                             ░║░░
░░░║                                                  ║░║{                            ░║░░
░░░║  Email                                           ║░║  "type": "input",           ░║░░
░░░║                                                  ║░║  "name": "email",           ░║░░
░░░║  Country   Spain             ▼                   ║░║  "x": 11,                   ░║░░
░░░║                                                  ║░║  "y": 3,                    ░║░░
░░░║  Kind     (•) Retail          [ ] VIP customer   ║░║  "w": 36,                   ░║░░
░░░║           ( ) Wholesale                          ║░║  "h": 1,                    ░║░░
░░░║                                                  ║░║  "hint": "Where invoices are░║░░
░░░║                                                  ║░║  "max_len": 80              ░║░░
░░░║    Lookup   ▀              OK    ▀   Cancel   ▀  ║░║}                            ░║░░
░░░║   ▄▄▄▄▄▄▄▄▄▄▄           ▄▄▄▄▄▄▄▄▄▄  ▄▄▄▄▄▄▄▄▄▄▄  ║░║                             ░║░░
░░░║                                                  ║░║                             ░║░░
░░░╚══════════════════════════════════════════════════╝░║                             ▼║░░
░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░║◄░░░░░░░░░░░░░░░░░░░░░░░░░░░► ║░░
░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░└══════════════════════════════┘░░
 Alt-X Exit │  F2 Save │  Ins Insert │  F9 Test │  F4 JSON │  Ctrl-O Order │
```

The dialog on the desktop is drawn by its real controls, built from the
spec exactly as an application builds it, so what you see is what runs. The
selected control (here the email input) is highlighted in cyan, and its
bottom-right corner, in yellow, is its resize handle. Drag the dialog's frame (or press the arrows with the dialog selected) to
move it about the desktop; this is only where you work, not part of the
dialog. The inspector on the
right has the dialog as a tree above the selection's JSON (View >
Inspector hides it). The tree lists every control, and the pages of tabs
with the controls on each: click or arrow to a row to select that control,
Enter or a double click to edit its properties, Left and Right to collapse
and expand. Selecting on the design moves the tree too, which makes it the
way to reach a control hidden under another or on a tab page.

### Tutorial

Help > Tutorial walks through building a small contact form in eleven
lessons, Back and Next between them, in the keys of your keyboard: the
screen, the dialog's size, a first control, properties and names, captions
with hot keys, choices, buttons, tab order, containers, trying it out, and
saving it for use in code. Try each step in the designer behind the window.

### Mouse and keys

| Do | Mouse | Keys |
|----|-------|------|
| Select a control | click it | Tab / Shift+Tab, in tab order |
| Select the container | click empty space | Esc (a page's control → its tabs → the dialog) |
| Select several | Ctrl+click (or Shift or Alt) each, or drag a band over empty space (in the dialog, a group box or a tab page) | |
| Move it (or all those selected) | drag it | arrows |
| Resize it | drag its yellow corner | Shift+arrows or Ctrl+arrows |
| Resize the dialog | drag the frame's bottom-right corner | select the dialog, then Shift+arrows |
| Insert a control | right click | Ins, or the Insert menu |
| Edit its properties | double click | Enter |
| Align, size or space them | | the Arrange menu |
| Delete (all those selected) / duplicate | | Del / Ctrl+D |
| Keep them as a control template | | Edit > Save as control template... |
| Insert a control template | | Insert > Control template... |
| Earlier / later in tab order | | F7 / F8 |
| Set the whole tab order | | F5 |
| Show the tab order | | Ctrl+O |
| Show another tab page | click its tab | Ctrl+PgUp / Ctrl+PgDn |
| Undo / redo | | Ctrl+Z / Ctrl+Y |
| Test the dialog | | F9 |
| Show the JSON | | F4 |
| Save code to use it... | | Ctrl+G |
| Save / open / new | | F2 / F3 / Ctrl+N |
| Exit | | Alt+X |
| Help on the selection | | F1 |

### On a Mac

A Mac keyboard has no Insert, no Delete (its key sends Backspace), no Page
Up/Down and no easy F-keys, so on macOS the designer binds these Ctrl keys
instead, and the menus, the status line and Help ▸ Keys show them:

| Action | PC | Mac |
|---|---|---|
| Insert a control | Ins | Ctrl+A |
| Delete | Del | Backspace |
| Save / open | F2 / F3 | Ctrl+S / Ctrl+O |
| Earlier / later in tab order | F7 / F8 | Ctrl+U / Ctrl+L |
| Move to container | F6 | Ctrl+P |
| Set the tab order | F5 | Ctrl+R |
| Help on the selection | F1 | Ctrl+F |
| Test the dialog | F9 | Ctrl+E |
| Show the JSON | F4 | Ctrl+K |
| Show the tab order | Ctrl+O | Ctrl+T |
| Previous / next tab page | Ctrl+PgUp / Ctrl+PgDn | Ctrl+W / Ctrl+V |
| Exit | Alt+X | Ctrl+Q |

Everything else (Ctrl+N, Ctrl+Z, Ctrl+Y, Ctrl+D, Ctrl+G, Enter, Tab, the
arrows) is the same. The designer picks the set from the operating system;
`DIALOG_DESIGNER_KEYS=mac` or `=pc` overrides it, for a Mac with a full
keyboard or a PC terminal that sends Ctrl+letters.

Save asks for a file the first time, and File > Save as every time, in a
file dialog that lists the `.json` files and starts in the folder of the
last save. A name typed without an extension gets `.json`, and another
file already there is replaced only after asking.

A drag is one undo step. Moves and resizes keep a control inside its
container, the dialog or its tab page.

Several controls can be selected at once, to move or delete them
together: Ctrl+click adds a control to the selection or takes it out,
and a band dragged over an empty part of the dialog, a group box or a tab
page selects the controls of that container that lie wholly inside it.
(So a container is dragged by its frame or its tab strip; a click on its
empty inside selects it.) Only controls in the same container go
together; a Ctrl+click on one elsewhere selects it alone. Drag any of
them, or press the arrows, and they all move, as far as the one nearest
the edge can. A plain click on one selects it alone. Many macOS
terminals turn Ctrl+click into a right click, and keep Shift+click for
selecting text; Alt+click (Option) or the band works there.

### Arranging

The Arrange menu lines the selection up, as drawing programs do:

| Item | With several selected | With one alone |
|------|-----------------------|----------------|
| Align left / right edges | to the left or right of the box around them | to the container's left or right |
| Center horizontally | to the middle of that box, across | centred across the container |
| Align top / bottom edges | to its top or bottom | to the container's top or bottom |
| Center vertically | to its middle, down | centred down the container |
| Same width / Same height | the size of the first one selected | |
| Distribute across / down | three or more spaced evenly; the outermost two stay | one or two spread over the container, the gaps to its edges equal too |

The container is the dialog, a group box or a tab page. Each item is one
undo step, and keeps the controls inside their container.

### Inserting

A new control goes after the selected one in tab order, just below it, and
gets a name of its type (`input1`, `combo2`). To insert a whole group at
once, such as OK and Cancel, use a [control template](#control-templates). Two shortcuts follow how
dialogs are built:

- **After a label**, a control with a value goes to the label's right on the
  same row, and the label is linked to it: insert a label, then an input,
  and you have a captioned field whose Alt hot key works.
- **With a container selected**, the new control goes inside it: a group
  box, or the page being shown of a tab pane. Click a tab, or press
  Ctrl+PgUp/PgDn, to fill another page. With a control inside a container
  selected, the new one goes after it in the same container; select the
  dialog (Esc) to insert in the dialog itself. Group boxes and tabs nest
  (a group box on a tab page, tabs in a group box), but not tabs in tabs.

Buttons come as OK first (the default button), then Cancel, then actions
named `action1`, `action2`, …

A selected container is marked by its frame only, so you can still see
what is inside it. So is a line drawn as a box.

The Insert menu on the bar lists the sections of controls, and Ins opens
every control type at once, a line between the sections. On a screen too
short for all of them, Ins asks for the section first, so every entry can
be reached with the mouse.

### Moving a control to another container

Edit > Move to container... (F6) lists the places the selected control can
go: the dialog, and every group box and tab page it is not already in (a
control cannot go inside itself). In the inspector tree you can also drag
a row onto a container's row, which is the dialog, a group box or a tab
page. The control keeps its place within the new container, moved inside
it if it would hang out, and stays selected.

### Tab order

Tab walks the controls of a container in the order they are in the list
(and the order `data` and validation use). Ctrl+O (View > Tab order) numbers
every control with its place in that order, so it can be seen.

To change it, F7 / F8 (Edit > Earlier / Later in tab order) move the
selected control one place among its neighbours. For a bigger change,
Edit > Set tab order... (F5) opens the neighbours as a list, in order, with
the selected control under the cursor: **Move up** (Alt+U) and **Move down**
(Alt+D) shift the one under the cursor, OK applies the whole new order as
one undoable edit, Cancel leaves it. "Neighbours" are the controls in the
same container: the dialog's own, a group box's, or one tab page's. A new
control goes after the selected one, so it starts in a sensible place.

### Help

F1 (Help > Help on selection) explains the selected control: what it is
for, the JSON keys in its property sheet and what each does, and what value
it gives your code. With the dialog selected it explains the dialog.
Help > Contents lists the topics (getting started, keys, selecting and
moving, containers, tab order, properties, templates, testing, and one per
control type): pick one and View shows it, Close leaves. Help > Keys lists
every key for this keyboard.

### Properties

Enter opens the selected control's property sheet; with the dialog
selected, the dialog's (title, size, resizable, centred or placed). A sheet
has a **General** page for the control's own settings, a **Place** page for
its name, position, size and hover hint, and, for an input, a
**Validator** page. Lists (items, tab pages, table columns and rows) are
edited one per line. Renaming a control carries along the labels linked to
it; a sheet that would break a rule (a duplicate name, a missing action
name) says why and opens again with what you typed.

### Templates

A template is a dialog kept to start new ones from. File > Save as
template... asks for a name and saves the dialog in the templates folder;
File > New from template... opens the template manager, a list of the
templates with the dialog's title, its size and how many controls it has.
Use starts a new, unsaved dialog from the one selected (a double click or
Enter does too); Rename and Delete work on the file.

The folder is `templates` in the directory the designer runs in, or the
one named by the `DIALOG_TEMPLATES` environment variable. Templates are
ordinary dialog JSON files, so you can also copy one in, or open one with
F3 and edit it. The repository's `templates` folder has samples to start
from: `login`, `contact_form`, `find_replace`, `settings` (tabs),
`confirm`, `about`, `list_picker` (a dual list), `table_browser` (a table
with Add, Edit and Delete) and `progress`.

### Control templates

A control template is a group of controls kept to insert again: OK and
Cancel, a label with its input, a search field with its button. Select
the controls (Ctrl+click or a band), then Edit > Save as control
template... asks for a name. Insert > Control template... opens the
control template manager: Insert puts the one selected into the dialog,
below the selected control or at the top left, kept together, with names
not in use and the label links among them kept. The inserted controls
come selected together, ready to drag or arrange into place.

The designer comes with samples: OK / Cancel, OK / Cancel / Help,
Yes / No / Cancel, Label and input, Search, Sign in fields and Address
(a group box with street, city and ZIP). They are built in: they can be
inserted, not renamed or deleted, and their names cannot be reused. Your
own are files in the `controls` folder of the templates folder
(`templates/controls`), where Rename and Delete look after them.

A label linked to a control outside the selection loses its link in the
template.

### Testing

F9 runs the dialog as an application would: type, tab, press its buttons.
Its validation works (required fields, validators, the error line), and when
it closes the designer shows how it closed and the data it returned. Actions
no code has bound yet close the dialog like OK, and the report lists them,
with any custom validators the spec names.

### Using it from code

Ctrl+G asks, in a file dialog, for a folder and a name, and writes Rust
that loads the file and binds every action and custom validator it names,
with a sample field rule: add it to the application and fill in the bodies.

## The JSON

[dialog-json.md](dialog-json.md) is the complete reference to this format, written for
writing a file by hand or by an agent (with `dialog_check` to validate and
draw it). What follows is the summary.

```json
{
  "version": 1,
  "title": "Customer",
  "width": 52,
  "height": 16,
  "controls": [
    { "type": "label", "x": 2, "y": 1, "w": 8, "h": 1, "text": "~N~ame", "link": "name" },
    { "type": "input", "name": "name", "x": 11, "y": 1, "w": 36, "h": 1, "max_len": 60, "required": true },
    { "type": "radio_buttons", "name": "kind", "x": 11, "y": 7, "w": 18, "h": 2,
      "items": ["~R~etail", "~W~holesale"] },
    { "type": "error_line", "x": 2, "y": 10, "w": 46, "h": 1 },
    { "type": "button", "x": 2, "y": 11, "w": 12, "h": 2, "text": "~L~ookup", "command": "lookup" },
    { "type": "button", "x": 24, "y": 11, "w": 11, "h": 2, "text": "~O~K", "default": true },
    { "type": "button", "x": 36, "y": 11, "w": 12, "h": 2, "text": "Cancel", "command": "cancel" }
  ]
}
```

The dialog has a `title`, `width` and `height` (its outer size, frame
included), optional `x` and `y` on the desktop (centred when absent),
`resizable`, and its `controls` in tab order. Each control is one flat
object: `type`, an optional `name`, its place `x`, `y`, `w`, `h` measured
from the corner inside the frame (or inside its tab page), an optional
`hint`, then the keys of its type. A `~` in a caption marks its Alt hot key.

| `type` | Keys (`= default`) | Value in the data |
|--------|-----------------------------|-------------------|
| `label` | `text`, `link` (a control's name), `color` (a text colour: `black`, `blue`, `green`, `cyan`, `red`, `magenta`, `brown`, `light_gray`, `dark_gray`, `light_blue`, `light_green`, `light_cyan`, `light_red`, `light_magenta`, `yellow`, `white`) | — |
| `static_text` | `text`, `centered` | — |
| `button` | `text`, `command` (`"ok"`; or `"cancel"`, `"yes"`, `"no"`, or an action name), `default` | — |
| `input` | `text`, `max_len = 255`, `required`, `validator`, `history` (an id) | string |
| `memo` | `text`, `max_len`, `required`, `read_only` | string |
| `check_box` | `text`, `checked`, `required` (must be checked) | `true`/`false` |
| `check_boxes` | `items`, `checked` (indices), `on_change` (legacy, see below) | list of checked indices |
| `radio_buttons` | `items`, `selected = 0`, `on_change` (legacy, see below) | index |
| `combo_box` | `items`, `selected`, `required`, `on_change` (legacy, see below) | index or `null` |
| `list_box` | `items`, `selected`, `multi` | index or `null`; list of indices when `multi` |
| `spinner` | `min = 0`, `max`, `value`, `step = 1`, `suffix`, `wrap`, `on_change` (legacy, see below) | number |
| `slider` | `min = 0`, `max`, `value`, `step = 1`, `on_change` (legacy, see below) | number |
| `progress_bar` | `max = 100`, `value`, `show_percent = true` | number |
| `table` | `columns` (`title`, `width`, `align`), `rows`, `header = true`, `separators` | selected row or `null` |
| `group_box` | `title`, `controls` (the controls inside the frame, placed from its inner corner; group boxes and tabs can nest) | — |
| `tabs` | `pages` (each a `title` and its `controls`), `active` | — |
| `auto_complete` | `items`, `text`, `max_len`, `min_chars = 1`, `required`, `require_match` | string |
| `dual_list` | `items` (strings, or `{"key", "label"}`), `chosen` (keys), `titles`, `min`, `max` | list of chosen keys |
| `tree` | `nodes` (strings, or `{"label", "key", "children", "expanded"}`; the key is the label by default), `selected` (a key) | the key of the selected node (the first at first), or null |
| `line` | `style` (`single` by default, `double`, `heavy`, `round`, `block`): one row tall it is a horizontal rule, one column wide a vertical one, larger a rectangle with corners; `color` as for a label | — |
| `error_line` | none: validation messages show here | — |

An input's `validator` checks keystrokes as they are typed:

| Validator | Accepts |
|-----------|---------|
| `{"type": "range", "min": 1, "max": 99}` | a whole number in the range |
| `{"type": "filter", "chars": "0123456789"}` | only these characters |
| `{"type": "picture", "mask": "##/##/####"}` | a picture: `#` digit, `@` letter, `&` upper-case, `!` any; other characters are filled in |
| `{"type": "lookup", "values": ["EUR", "USD"]}` | one of the values |
| `{"type": "custom", "name": "iban"}` | whatever the validator your code registers as `iban` accepts |

Unknown types and keys are refused, so a typo in a hand-edited file is an
error rather than silently ignored ("input \"a\": unknown field `maxlen`,
expected one of `text`, `max_len`, ..."). Names are unique across the whole
dialog, tab pages included, labels link to controls that exist, and tabs do
not hold other tabs. Values left at their defaults are left out when saved,
and `version` lets a later format tell old files apart.

## Using a designed dialog

```rust
use serde_json::json;
use tv_extensions::dialog_spec::JsonDialog;

let mut dialog = JsonDialog::load("customer.json")?;
dialog.set_data(&json!({ "name": "Ada", "kind": 1 }))?;
match dialog.run(&mut app) {
    Some(answer) => save(answer.action, answer.data),
    None => {} // cancelled
}
```

`run` returns `None` when the person cancels (Cancel, Esc, the close box),
otherwise an `Answer`: `action` is `"ok"`, `"yes"`, `"no"`, or the action
that closed the dialog, and `data` is every named control's value, one flat
object in the spec's order:

```json
{ "name": "Ada", "email": "ada@example.org", "country": 0, "kind": 1, "vip": false }
```

`set_data` takes the same shape, or any part of it; it refuses names that
are not controls and values of the wrong type. `value` and `set_value` do
one control. The same `JsonDialog` can run again and again.

To embed the JSON in the program instead of reading a file:

```rust
let mut dialog = JsonDialog::from_json(include_str!("customer.json"))?;
```

`examples/dialog_from_json.rs` is a complete program around
`examples/dialog_specs/customer.json`.

## Validation

When the dialog is accepted, each named control is checked in tab order:
first the spec's own rules (`required`, an input's `validator`, a check box
that must be checked), then the rules you bind to it; once every control
passes, the rules over all the data. If anything fails the dialog stays
open: the labels of the controls at fault turn red, the error line shows the
focused control's message (or the first, "+2 more"), and the focus moves to
the first control at fault, bringing its tab page forward. The errors are
checked again as the focus moves, so they clear as they are fixed. With no
error line, the first message is shown in a message box.

### A rule for one control

```rust
dialog.rule("email", |value| match value.as_str() {
    Some(e) if !e.is_empty() && !e.contains('@') => Err("Email must contain @".into()),
    _ => Ok(()),
});
```

The rule gets the control's value as JSON (the type in the table above) and
returns the message to show. It runs only when the spec's own checks pass
for that control, so a required field left blank says "Email is required",
not your message.

### A rule across controls

```rust
dialog.validate_data(|data, errors| {
    if data["kind"] == json!(1) && data["email"] == json!("") {
        errors.add("email", "Wholesale customers need an email");
    }
    if data["start"].as_i64() > data["end"].as_i64() {
        errors.add_form("The start comes after the end");
    }
});
```

`errors.add(name, message)` blames a control (its label turns red, the
focus goes to it); `errors.add_form(message)` blames the dialog as a whole.

### A validator of your own

A validator checks the text as it is typed, like the built-in ones. Write
it against turbo-vision's `Validator` trait, refer to it by name in the
JSON (`"validator": {"type": "custom", "name": "iban"}`), and register it:

```rust
use std::{cell::RefCell, rc::Rc};
use turbo_vision::views::validator::Validator;

struct Iban;

impl Validator for Iban {
    /// The whole value, checked when the dialog is accepted.
    fn is_valid(&self, input: &str) -> bool {
        let s: String = input.chars().filter(|c| !c.is_whitespace()).collect();
        s.len() >= 15 && s[..2].chars().all(|c| c.is_ascii_uppercase()) && checksum_ok(&s)
    }
    /// Each keystroke: let partial input through, refuse impossible characters.
    fn is_valid_input(&self, input: &str, _append: bool) -> bool {
        input.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
    }
    fn error(&self) {}
}

dialog.validator("iban", Rc::new(RefCell::new(Iban)));
```

Override `is_valid_input`: by default it is `is_valid`, which would refuse
every keystroke of a value that is only valid once complete. A value the
validator refuses is reported as "IBAN is not valid", named after the
input's label.

### Checking without running

`dialog.validate()` runs every check without running the dialog and returns
the data or the errors; `dialog.show_errors(&errors)` shows errors in the
dialog. Both are handy in tests and for code that fills a dialog itself.

## Actions

A button whose `command` is not `ok`, `cancel`, `yes` or `no` names an
action. (A control's legacy `on_change` key names one too; new code reacts
to a change with `on_change(name, ..)`, below.) Bind code to an action with `on`:

```rust
use tv_extensions::dialog_spec::Flow;

dialog.on("lookup", |ctx| {
    let name = ctx.value("name").unwrap_or_default();
    match find_customer(name.as_str().unwrap_or_default()) {
        Some(c) => ctx.set_data(&json!({ "email": c.email, "kind": c.kind })).unwrap(),
        None => {
            message_box_ok(ctx.app, "No customer by that name.");
        }
    }
    Flow::Stay
});
```

The handler gets an `ActionContext`: `value`, `set_value`, `data`,
`set_data`, `view_mut` for any control by name, `action()` for the action's
name, and `app` for message boxes and other dialogs. What it returns decides
what happens next:

| `Flow` | The dialog |
|--------|------------|
| `Stay` | stays open: the action did its work |
| `Submit` | validates as OK does, and closes if everything passes |
| `Close` | closes at once, without validating ("Discard", "Skip") |

An action with no handler validates and closes like OK, and `answer.action`
says which button it was. A dialog with "Save" and "Save and new" buttons
needs no handlers at all:

```rust
if let Some(answer) = dialog.run(&mut app) {
    store(&answer.data);
    if answer.action == "save_and_new" { /* open it again, empty */ }
}
```

### Reacting to a change

```rust
// The radio buttons are named "kind" in the designer; nothing else is set.
dialog.on_change("kind", |ctx| {
    if ctx.value("kind") == Some(json!(1))
        && let Some(vip) = ctx.view_mut::<CheckBox>("vip")
    {
        vip.set_checked(false);
    }
    Flow::Stay
});
```

`on_change(name, handler)` runs the handler each time the person changes the
control called `name`, and it works the same for every control that has a
value: an input as they type, a check box as they tick it, a list, a tree, a
table, a slider. The designer needs nothing for it but the control's name.
What the code itself sets (`ctx.set_value`, `set_data`) does not count as a
change, so a handler can set any control, its own included, without looping.
The handler's `ctx.action()` is the control's name, and its [`Flow`] works as
for a button: `Stay`, `Submit`, or `Close` (as OK, without validating).

Dialog > Test runs the form but not your code, so nothing reacts there. F1
on any control and Help > Contents > Reacting to changes explain it, and
Ctrl+G's generated code has an example to adapt.
`examples/dialog_on_change.rs` is a complete program: a slider that drives a
progress bar and radio buttons that set the slider, from
`examples/dialog_specs/volume.json`.

The legacy `"on_change": "action"` key on check boxes, radio buttons, combo
boxes, spinners and sliders still works, bound with `dialog.on("action", ..)`
like a button's action. The designer keeps it when it is in a file but no
longer offers it: `on_change(name, ..)` does the same for all controls.

### Nothing left unbound

```rust
assert!(dialog.unbound().is_empty(), "{:?}", dialog.unbound());
```

`unbound` lists every action and custom validator the spec names that no
code has bound, such as `action "lookup"`. In a test, it catches a button
renamed in the designer but not in the code.

## Beyond the JSON

The built dialog is ordinary turbo-vision:

- **Any control's own API**, by name and type:
  `dialog.view_mut::<Table>("orders").unwrap().set_rows(rows)` fills a table
  from a database; `view_mut::<ListBox>`, `view_mut::<ProgressBar>` and the
  rest work the same way, for controls on tab pages too.
- **More views**: `dialog.dialog_mut()` is a plain `Dialog`; add your own.
- **Nothing hidden**: `DialogSpec` is a plain Rust value. Build or change a
  spec in code (`DialogSpec::new`, `Control::new`) and turn it into a dialog
  with `JsonDialog::new(&spec)`, or save it for the designer.

## Testing a designed dialog

Dialogs run on turbo-vision's test terminal, with the keys a person would
press queued up front:

```rust
use turbo_vision::core::event::{Event, KB_ALT_O};
use turbo_vision::views::button::set_press_animation;

set_press_animation(std::time::Duration::ZERO);
let mut app = Application::with_terminal(turbo_vision::test_util::test_terminal(80, 25));
let keys = app.terminal.event_injector();
for c in "Ada".chars() {
    keys.send(Event::text(c)).unwrap();
}
keys.send(Event::keyboard(KB_ALT_O)).unwrap();

let mut dialog = JsonDialog::load("customer.json").unwrap();
let answer = dialog.run(&mut app).unwrap();
assert_eq!(answer.data["name"], "Ada");
```

`tests/json_dialog.rs` has many more, and the designer itself is tested the
same way (`cargo test --example dialog_designer --features native,dialog`).
