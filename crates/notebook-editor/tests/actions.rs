use host_contract::{
    Key, KeyConventions, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, TextCommand,
    TextDirection, TextUnit,
};
use notebook_editor::{
    ACTIONS, CaretMovement, NamedAction, NoteEnd, action_for_key, action_for_text_command,
};
use notebook_model::{Formats, Kind};

fn keys_written(conventions: KeyConventions) -> Vec<(&'static str, Vec<String>)> {
    ACTIONS
        .iter()
        .map(|row| {
            (
                row.name,
                row.keys(conventions)
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            )
        })
        .collect()
}

fn written(rows: &[(&'static str, &[&str])]) -> Vec<(&'static str, Vec<String>)> {
    rows.iter()
        .map(|(name, keys)| (*name, keys.iter().map(|key| (*key).to_owned()).collect()))
        .collect()
}

const KEYS_UNDER_THE_CONTROL_KEY: &[(&str, &[&str])] = &[
    ("move left", &["ArrowLeft"]),
    ("move right", &["ArrowRight"]),
    ("move word left", &["Control+ArrowLeft"]),
    ("move word right", &["Control+ArrowRight"]),
    ("move up", &["ArrowUp"]),
    ("move down", &["ArrowDown"]),
    ("move to line start", &["Home"]),
    ("move to line end", &["End"]),
    ("extend selection left", &["Shift+ArrowLeft"]),
    ("extend selection right", &["Shift+ArrowRight"]),
    ("extend selection word left", &["Shift+Control+ArrowLeft"]),
    ("extend selection word right", &["Shift+Control+ArrowRight"]),
    ("extend selection up", &["Shift+ArrowUp"]),
    ("extend selection down", &["Shift+ArrowDown"]),
    ("extend selection to line start", &["Shift+Home"]),
    ("extend selection to line end", &["Shift+End"]),
    ("move to notebook start", &["Control+Home"]),
    ("move to notebook end", &["Control+End"]),
    ("move to note start", &["Control+ArrowUp"]),
    ("move to note end", &["Control+ArrowDown"]),
    ("extend selection to note start", &["Shift+Control+ArrowUp"]),
    ("extend selection to note end", &["Shift+Control+ArrowDown"]),
    ("select all", &["Control+A"]),
    ("split block", &["Enter"]),
    ("delete backward", &["Backspace"]),
    ("delete forward", &["Delete"]),
    ("delete word backward", &["Control+Backspace"]),
    ("delete word forward", &["Control+Delete"]),
    ("delete to line start", &["Shift+Control+Backspace"]),
    ("cut", &["Control+X"]),
    ("copy", &["Control+C"]),
    ("copy as markdown", &["Control+Alt+C"]),
    ("paste", &["Control+V"]),
    ("paste and match style", &["Shift+Control+V"]),
    ("undo", &["Control+Z"]),
    ("redo", &["Shift+Control+Z", "Control+Y"]),
    ("bold", &["Control+B"]),
    ("italic", &["Control+I"]),
    ("underline", &["Control+U"]),
    ("strikethrough", &["Shift+Control+X"]),
    ("highlight", &["Shift+Control+H"]),
    ("large heading", &["Shift+Control+1"]),
    ("small heading", &["Shift+Control+2"]),
    ("body", &["Shift+Control+0"]),
    ("bullet", &["Shift+Control+8"]),
    ("dash", &["Shift+Control+7"]),
    ("numbered", &["Shift+Control+9"]),
    ("checkbox", &["Shift+Control+L"]),
    ("check or uncheck", &["Control+Enter"]),
    ("indent", &["Tab", "Control+]"]),
    ("outdent", &["Shift+Tab", "Control+["]),
    ("move blocks up", &["Shift+Alt+ArrowUp"]),
    ("move blocks down", &["Shift+Alt+ArrowDown"]),
    ("new note", &["Control+N"]),
    ("cancel", &["Escape"]),
    (
        "larger text size",
        &["Control+=", "Shift+Control++", "Control++"],
    ),
    ("smaller text size", &["Control+-", "Shift+Control+_"]),
    ("default text size", &["Control+0"]),
    ("show edit menu", &[]),
    ("show or hide notes sidebar", &["Control+1"]),
    ("show or hide info sidebar", &["Control+2"]),
    ("relative or full dates", &[]),
    ("search", &["Control+F"]),
    ("order notes by written", &[]),
    ("order notes by created", &[]),
    ("order notes by edited", &[]),
    ("show recently deleted", &[]),
    ("show notes", &[]),
    ("appearance", &["Control+,"]),
    ("check spelling", &[]),
    ("correct spelling", &[]),
    ("capitalize sentences", &[]),
];

#[test]
fn the_table_names_every_action_with_its_keys_under_the_control_key() {
    assert_eq!(
        keys_written(KeyConventions::ControlKey),
        written(KEYS_UNDER_THE_CONTROL_KEY)
    );
}

const KEYS_UNDER_THE_COMMAND_KEY: &[(&str, &[&str])] = &[
    ("move left", &["ArrowLeft"]),
    ("move right", &["ArrowRight"]),
    ("move word left", &["Alt+ArrowLeft"]),
    ("move word right", &["Alt+ArrowRight"]),
    ("move up", &["ArrowUp"]),
    ("move down", &["ArrowDown"]),
    ("move to line start", &["Command+ArrowLeft"]),
    ("move to line end", &["Command+ArrowRight"]),
    ("extend selection left", &["Shift+ArrowLeft"]),
    ("extend selection right", &["Shift+ArrowRight"]),
    ("extend selection word left", &["Shift+Alt+ArrowLeft"]),
    ("extend selection word right", &["Shift+Alt+ArrowRight"]),
    ("extend selection up", &["Shift+ArrowUp"]),
    ("extend selection down", &["Shift+ArrowDown"]),
    (
        "extend selection to line start",
        &["Shift+Command+ArrowLeft"],
    ),
    (
        "extend selection to line end",
        &["Shift+Command+ArrowRight"],
    ),
    ("move to notebook start", &["Command+Home"]),
    ("move to notebook end", &["Command+End"]),
    ("move to note start", &["Command+ArrowUp"]),
    ("move to note end", &["Command+ArrowDown"]),
    ("extend selection to note start", &["Shift+Command+ArrowUp"]),
    ("extend selection to note end", &["Shift+Command+ArrowDown"]),
    ("select all", &["Command+A"]),
    ("split block", &["Enter"]),
    ("delete backward", &["Backspace"]),
    ("delete forward", &["Delete"]),
    ("delete word backward", &["Alt+Backspace"]),
    ("delete word forward", &["Alt+Delete"]),
    ("delete to line start", &["Command+Backspace"]),
    ("cut", &["Command+X"]),
    ("copy", &["Command+C"]),
    ("copy as markdown", &["Alt+Command+C"]),
    ("paste", &["Command+V"]),
    ("paste and match style", &["Shift+Alt+Command+V"]),
    ("undo", &["Command+Z"]),
    ("redo", &["Shift+Command+Z"]),
    ("bold", &["Command+B"]),
    ("italic", &["Command+I"]),
    ("underline", &["Command+U"]),
    ("strikethrough", &["Shift+Command+X"]),
    ("highlight", &["Shift+Command+H"]),
    ("large heading", &["Shift+Command+1"]),
    ("small heading", &["Shift+Command+2"]),
    ("body", &["Shift+Command+0"]),
    ("bullet", &["Shift+Command+8"]),
    ("dash", &["Shift+Command+7"]),
    ("numbered", &["Shift+Command+9"]),
    ("checkbox", &["Shift+Command+L"]),
    ("check or uncheck", &["Command+Enter"]),
    ("indent", &["Tab", "Command+]"]),
    ("outdent", &["Shift+Tab", "Command+["]),
    ("move blocks up", &["Alt+Command+ArrowUp"]),
    ("move blocks down", &["Alt+Command+ArrowDown"]),
    ("new note", &["Command+N"]),
    ("cancel", &["Escape"]),
    (
        "larger text size",
        &["Command+=", "Shift+Command++", "Command++"],
    ),
    ("smaller text size", &["Command+-", "Shift+Command+_"]),
    ("default text size", &["Command+0"]),
    ("show edit menu", &[]),
    ("show or hide notes sidebar", &["Command+1"]),
    ("show or hide info sidebar", &["Command+2"]),
    ("relative or full dates", &[]),
    ("search", &["Command+F"]),
    ("order notes by written", &[]),
    ("order notes by created", &[]),
    ("order notes by edited", &[]),
    ("show recently deleted", &[]),
    ("show notes", &[]),
    ("appearance", &["Command+,"]),
    ("check spelling", &[]),
    ("correct spelling", &[]),
    ("capitalize sentences", &[]),
];

#[test]
fn the_table_names_every_action_with_its_keys_under_the_command_key() {
    assert_eq!(
        keys_written(KeyConventions::CommandKey),
        written(KEYS_UNDER_THE_COMMAND_KEY)
    );
}

fn pressed(key: NamedKey, held: &[ModifierKey]) -> KeyEvent {
    KeyEvent {
        key: Key::Named(key),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: held
            .iter()
            .fold(Modifiers::NONE, |modifiers, key| modifiers.with(*key)),
        text: None,
    }
}

#[test]
fn a_key_names_the_action_its_chord_names_under_the_key_conventions() {
    use ModifierKey::{Alt, Command, Control, Shift};
    use NamedKey::{ArrowLeft, ArrowRight, End};
    let word_left = Some(NamedAction::Move(CaretMovement::WordLeft));
    assert_eq!(
        [
            action_for_key(&pressed(ArrowLeft, &[Control]), KeyConventions::ControlKey),
            action_for_key(&pressed(ArrowLeft, &[Alt]), KeyConventions::CommandKey),
            action_for_key(&pressed(End, &[Shift]), KeyConventions::ControlKey),
            action_for_key(&pressed(ArrowRight, &[Command]), KeyConventions::CommandKey),
        ],
        [
            word_left,
            word_left,
            Some(NamedAction::Extend(CaretMovement::LineEnd)),
            Some(NamedAction::Move(CaretMovement::LineEnd)),
        ]
    );
}

#[test]
fn the_other_conventions_modifier_cancels_the_chord() {
    use ModifierKey::{Alt, Command, Control};
    use NamedKey::ArrowLeft;
    assert_eq!(
        [
            action_for_key(&pressed(ArrowLeft, &[Command]), KeyConventions::ControlKey),
            action_for_key(&pressed(ArrowLeft, &[Control]), KeyConventions::CommandKey),
            action_for_key(&pressed(ArrowLeft, &[Alt]), KeyConventions::ControlKey),
            action_for_key(
                &pressed(ArrowLeft, &[Control, Command]),
                KeyConventions::ControlKey
            ),
        ],
        [None, None, None, None]
    );
}

#[test]
fn control_with_alt_and_an_arrow_away_from_macos_runs_nothing_as_alt_gr_or_gnome_may_mean_it() {
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
    let actions = [ArrowLeft, ArrowRight, ArrowUp, ArrowDown].map(|arrow| {
        action_for_key(
            &pressed(arrow, &[ModifierKey::Control, ModifierKey::Alt]),
            KeyConventions::ControlKey,
        )
    });
    assert_eq!(actions, [None, None, None, None]);
}

#[test]
fn a_letter_names_its_action_in_either_case_and_only_with_its_modifier_keys() {
    let letter = |text: &str, held: &[ModifierKey]| KeyEvent {
        key: Key::Character(text.to_owned()),
        ..pressed(NamedKey::Enter, held)
    };
    assert_eq!(
        [
            action_for_key(
                &letter("a", &[ModifierKey::Control]),
                KeyConventions::ControlKey
            ),
            action_for_key(
                &letter("A", &[ModifierKey::Command]),
                KeyConventions::CommandKey
            ),
            action_for_key(&letter("a", &[]), KeyConventions::ControlKey),
            action_for_key(
                &letter("ab", &[ModifierKey::Control]),
                KeyConventions::ControlKey
            ),
        ],
        [
            Some(NamedAction::SelectAll),
            Some(NamedAction::SelectAll),
            None,
            None
        ]
    );
}

#[test]
fn a_digit_names_its_action_as_the_digit_or_as_what_shift_types_with_it_on_a_us_layout() {
    use ModifierKey::{Command, Control, Shift};
    use notebook_editor::Sidebar;
    let character = |text: &str, held: &[ModifierKey]| KeyEvent {
        key: Key::Character(text.to_owned()),
        ..pressed(NamedKey::Enter, held)
    };
    let control = KeyConventions::ControlKey;
    assert_eq!(
        [
            action_for_key(&character("1", &[Shift, Control]), control),
            action_for_key(&character("!", &[Shift, Control]), control),
            action_for_key(&character("@", &[Shift, Control]), control),
            action_for_key(&character(")", &[Shift, Control]), control),
            action_for_key(&character("*", &[Shift, Control]), control),
            action_for_key(&character("&", &[Shift, Control]), control),
            action_for_key(
                &character("(", &[Shift, Command]),
                KeyConventions::CommandKey
            ),
            action_for_key(&character("1", &[Control]), control),
            action_for_key(&character("!", &[Control]), control),
            action_for_key(&character("L", &[Shift, Control]), control),
        ],
        [
            Some(NamedAction::SetKind(Kind::LargeHeading)),
            Some(NamedAction::SetKind(Kind::LargeHeading)),
            Some(NamedAction::SetKind(Kind::SmallHeading)),
            Some(NamedAction::SetKind(Kind::Body)),
            Some(NamedAction::ToggleListKind(Kind::Bullet)),
            Some(NamedAction::ToggleListKind(Kind::Dash)),
            Some(NamedAction::ToggleListKind(Kind::Numbered)),
            Some(NamedAction::ToggleSidebar(Sidebar::Notes)),
            None,
            Some(NamedAction::ToggleListKind(Kind::Checkbox {
                checked: false
            })),
        ]
    );
}

#[test]
fn mod_enter_checks_or_unchecks_and_enter_alone_splits() {
    assert_eq!(
        [
            action_for_key(
                &pressed(NamedKey::Enter, &[ModifierKey::Control]),
                KeyConventions::ControlKey
            ),
            action_for_key(
                &pressed(NamedKey::Enter, &[ModifierKey::Command]),
                KeyConventions::CommandKey
            ),
            action_for_key(&pressed(NamedKey::Enter, &[]), KeyConventions::CommandKey),
        ],
        [
            Some(NamedAction::ToggleChecked),
            Some(NamedAction::ToggleChecked),
            Some(NamedAction::SplitBlock),
        ]
    );
}

#[test]
fn tab_and_shift_tab_indent_and_outdent_as_do_the_bracket_chords_but_not_control_tab() {
    use ModifierKey::{Command, Control, Shift};
    let character = |text: &str, held: &[ModifierKey]| KeyEvent {
        key: Key::Character(text.to_owned()),
        ..pressed(NamedKey::Enter, held)
    };
    let (control, command) = (KeyConventions::ControlKey, KeyConventions::CommandKey);
    assert_eq!(
        [
            action_for_key(&pressed(NamedKey::Tab, &[]), command),
            action_for_key(&pressed(NamedKey::Tab, &[Shift]), command),
            action_for_key(&character("]", &[Control]), control),
            action_for_key(&character("[", &[Command]), command),
            action_for_key(&pressed(NamedKey::Tab, &[Control]), control),
            action_for_key(&character("]", &[]), control),
            action_for_key(&character("]", &[Control]), command),
        ],
        [
            Some(NamedAction::Indent),
            Some(NamedAction::Outdent),
            Some(NamedAction::Indent),
            Some(NamedAction::Outdent),
            None,
            None,
            None,
        ]
    );
}

#[test]
fn a_released_key_names_no_action() {
    let released = KeyEvent {
        state: KeyState::Released,
        ..pressed(NamedKey::ArrowLeft, &[])
    };
    assert_eq!(action_for_key(&released, KeyConventions::ControlKey), None);
}

#[test]
fn a_move_from_the_platform_names_the_same_actions() {
    use TextDirection::{Backward, Forward};
    let command = |direction, unit, extend| TextCommand::Move {
        direction,
        unit,
        extend,
    };
    assert_eq!(
        [
            action_for_text_command(command(Backward, TextUnit::Character, false)),
            action_for_text_command(command(Forward, TextUnit::Word, true)),
            action_for_text_command(command(Backward, TextUnit::Line, false)),
            action_for_text_command(command(Forward, TextUnit::Line, true)),
            action_for_text_command(command(Backward, TextUnit::Document, false)),
            action_for_text_command(command(Forward, TextUnit::Document, false)),
            action_for_text_command(command(Backward, TextUnit::Document, true)),
            action_for_text_command(command(Forward, TextUnit::Document, true)),
            action_for_text_command(TextCommand::SelectAll),
            action_for_text_command(TextCommand::Cut),
            action_for_text_command(TextCommand::Copy),
            action_for_text_command(TextCommand::Paste),
        ],
        [
            Some(NamedAction::Move(CaretMovement::Left)),
            Some(NamedAction::Extend(CaretMovement::WordRight)),
            Some(NamedAction::Move(CaretMovement::Up)),
            Some(NamedAction::Extend(CaretMovement::Down)),
            Some(NamedAction::MoveToNoteEnd(NoteEnd::Start)),
            Some(NamedAction::MoveToNoteEnd(NoteEnd::End)),
            Some(NamedAction::ExtendToNoteEnd(NoteEnd::Start)),
            Some(NamedAction::ExtendToNoteEnd(NoteEnd::End)),
            Some(NamedAction::SelectAll),
            Some(NamedAction::Cut),
            Some(NamedAction::Copy),
            Some(NamedAction::Paste),
        ]
    );
}

#[test]
fn a_line_break_and_a_deletion_from_the_platform_name_the_typing_actions() {
    use TextDirection::{Backward, Forward};
    let delete = |direction, unit| TextCommand::Delete { direction, unit };
    assert_eq!(
        [
            action_for_text_command(TextCommand::InsertLineBreak),
            action_for_text_command(delete(Backward, TextUnit::Character)),
            action_for_text_command(delete(Forward, TextUnit::Character)),
            action_for_text_command(delete(Backward, TextUnit::Word)),
            action_for_text_command(delete(Forward, TextUnit::Word)),
            action_for_text_command(delete(Backward, TextUnit::Line)),
            action_for_text_command(delete(Forward, TextUnit::Paragraph)),
        ],
        [
            Some(NamedAction::SplitBlock),
            Some(NamedAction::Delete(CaretMovement::Left)),
            Some(NamedAction::Delete(CaretMovement::Right)),
            Some(NamedAction::Delete(CaretMovement::WordLeft)),
            Some(NamedAction::Delete(CaretMovement::WordRight)),
            Some(NamedAction::Delete(CaretMovement::LineStart)),
            None,
        ]
    );
}

#[test]
fn undo_and_redo_from_the_platform_name_undo_and_redo() {
    assert_eq!(
        [
            action_for_text_command(TextCommand::Undo),
            action_for_text_command(TextCommand::Redo),
        ],
        [Some(NamedAction::Undo), Some(NamedAction::Redo)]
    );
}

#[test]
fn bold_italic_and_underline_from_the_platform_name_the_format_actions() {
    assert_eq!(
        [
            action_for_text_command(TextCommand::ToggleBold),
            action_for_text_command(TextCommand::ToggleItalic),
            action_for_text_command(TextCommand::ToggleUnderline),
        ],
        [
            Some(NamedAction::ToggleFormat(Formats::BOLD)),
            Some(NamedAction::ToggleFormat(Formats::ITALIC)),
            Some(NamedAction::ToggleFormat(Formats::UNDERLINE)),
        ]
    );
}

#[test]
fn a_shifted_letter_names_its_format_action_as_the_platform_reports_it_in_capitals() {
    let letter = KeyEvent {
        key: Key::Character("X".to_owned()),
        ..pressed(NamedKey::Enter, &[ModifierKey::Shift, ModifierKey::Control])
    };
    assert_eq!(
        action_for_key(&letter, KeyConventions::ControlKey),
        Some(NamedAction::ToggleFormat(Formats::STRIKETHROUGH))
    );
}
