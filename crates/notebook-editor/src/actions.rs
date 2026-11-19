use host_contract::{
    KeyConventions, KeyEvent, KeyState, ModifierKey, NamedKey, TextCommand, TextDirection, TextUnit,
};
use notebook_editing::MoveDirection;
use notebook_model::{Formats, Kind};

use crate::key_chords::KeyChord;

/// Something a person can ask the app to do by name. Keys, the toolbar, the platform's text commands and scripts
/// all name actions from [`ACTIONS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Moves the caret, making the selection a caret wherever it was.
    Move(CaretMovement),
    /// Moves the selection head, keeping the selection anchor where it is.
    Extend(CaretMovement),
    /// Moves the caret to the start or the end of the notebook, reading its blocks there when they are not loaded.
    MoveToNotebookEnd(NotebookEnd),
    /// Selects the note the caret is in, from the start of its first block to the end of its last.
    SelectAll,
    /// Splits the block at the caret, as Return does, after deleting the selection if there is one.
    SplitBlock,
    /// Deletes the selection, or the text from the caret to where the movement would take it: a character or a
    /// word, to the left or the right. At a block's start or end it joins the block to its neighbour in the note.
    Delete(CaretMovement),
    /// Writes the selection to the clipboard as a fragment, with its plain text beside it, and deletes it.
    Cut,
    /// Writes the selection to the clipboard as a fragment, with its plain text beside it.
    Copy,
    /// Reads the clipboard and puts the fragment it holds in place of the selection, in the note at the caret.
    Paste,
    /// Reverses the latest undo step and puts back the selection from before it, reading its blocks and bringing
    /// them into view when they are not on screen.
    Undo,
    /// Makes the latest undo step undone again, with the selection after it.
    Redo,
    /// Sets one format over the selection, or clears it there when every character of the selection already has
    /// it. At a caret it changes the typing format instead, until the caret moves.
    ToggleFormat(Formats),
    /// Gives every block the selection touches a kind.
    SetKind(Kind),
    /// Makes every block the selection touches a list item of a kind, or body when every one already has that kind.
    /// Every checkbox list item counts as the kind checkbox, checked or not.
    ToggleListKind(Kind),
    /// Checks every checkbox list item the selection touches, or unchecks them when every one is checked.
    ToggleChecked,
    /// Makes every block the selection touches one deeper, a list item with its child blocks.
    Indent,
    /// Makes every block the selection touches one shallower, a list item with its child blocks.
    Outdent,
    /// Moves every block the selection touches one place up or down in its note, a list item with its child blocks,
    /// keeping the selection on the text moved.
    MoveBlocks(MoveDirection),
    /// Adds a note at the end of the notebook and goes to it, or goes to the newest note when it is blank.
    NewNote,
    /// Steps the text size, keeping the caret's block where it is on screen when the caret is in view, and the
    /// viewport anchor otherwise.
    ChangeTextSize(TextSizeChange),
}

/// Which way a change of the text size steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSizeChange {
    /// To the next larger size.
    Larger,
    /// To the next smaller size.
    Smaller,
    /// To the size the app starts at.
    Default,
}

/// The start or the end of the notebook.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotebookEnd {
    /// The start of the first block of the first note.
    Start,
    /// The end of the last block of the last note.
    End,
}

/// Where a move of the caret or of the selection head goes, in left to right text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaretMovement {
    /// One character towards the start.
    Left,
    /// One character towards the end.
    Right,
    /// To the start of the word before.
    WordLeft,
    /// To the end of the word after.
    WordRight,
    /// One line up, keeping the caret goal.
    Up,
    /// One line down, keeping the caret goal.
    Down,
    /// To the start of the line as laid out.
    LineStart,
    /// To the end of the line as laid out.
    LineEnd,
}

/// One row of the action table: an action, its name and the keys that name it under each [`KeyConventions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRow {
    /// The action.
    pub action: Action,
    /// Its name, in plain words, which scripts use.
    pub name: &'static str,
    /// The keys that name it under [`KeyConventions::ControlKey`].
    pub control_key: &'static [KeyChord],
    /// The keys that name it under [`KeyConventions::CommandKey`].
    pub command_key: &'static [KeyChord],
}

impl ActionRow {
    /// The keys that name the action under `conventions`.
    #[must_use]
    pub const fn keys(&self, conventions: KeyConventions) -> &'static [KeyChord] {
        match conventions {
            KeyConventions::ControlKey => self.control_key,
            KeyConventions::CommandKey => self.command_key,
        }
    }
}

const fn row(
    action: Action,
    name: &'static str,
    control_key: &'static [KeyChord],
    command_key: &'static [KeyChord],
) -> ActionRow {
    ActionRow {
        action,
        name,
        control_key,
        command_key,
    }
}

const LEFT: KeyChord = KeyChord::plain(NamedKey::ArrowLeft);
const RIGHT: KeyChord = KeyChord::plain(NamedKey::ArrowRight);
const UP: KeyChord = KeyChord::plain(NamedKey::ArrowUp);
const DOWN: KeyChord = KeyChord::plain(NamedKey::ArrowDown);
const HOME: KeyChord = KeyChord::plain(NamedKey::Home);
const END: KeyChord = KeyChord::plain(NamedKey::End);
const ENTER: KeyChord = KeyChord::plain(NamedKey::Enter);
const BACKSPACE: KeyChord = KeyChord::plain(NamedKey::Backspace);
const DELETE: KeyChord = KeyChord::plain(NamedKey::Delete);
const TAB: KeyChord = KeyChord::plain(NamedKey::Tab);

const fn shift(chord: KeyChord) -> KeyChord {
    chord.with(ModifierKey::Shift)
}

const fn control(chord: KeyChord) -> KeyChord {
    chord.with(ModifierKey::Control)
}

const fn alt(chord: KeyChord) -> KeyChord {
    chord.with(ModifierKey::Alt)
}

const fn command(chord: KeyChord) -> KeyChord {
    chord.with(ModifierKey::Command)
}

const A: KeyChord = KeyChord::letter('a');
const B: KeyChord = KeyChord::letter('b');
const C: KeyChord = KeyChord::letter('c');
const V: KeyChord = KeyChord::letter('v');
const H: KeyChord = KeyChord::letter('h');
const I: KeyChord = KeyChord::letter('i');
const N: KeyChord = KeyChord::letter('n');
const U: KeyChord = KeyChord::letter('u');
const X: KeyChord = KeyChord::letter('x');
const L: KeyChord = KeyChord::letter('l');
const ZERO: KeyChord = KeyChord::digit('0');
const ONE: KeyChord = KeyChord::digit('1');
const TWO: KeyChord = KeyChord::digit('2');
const EIGHT: KeyChord = KeyChord::digit('8');
const NINE: KeyChord = KeyChord::digit('9');
const Y: KeyChord = KeyChord::letter('y');
const Z: KeyChord = KeyChord::letter('z');
const CLOSING_BRACKET: KeyChord = KeyChord::letter(']');
const OPENING_BRACKET: KeyChord = KeyChord::letter('[');
const EQUALS: KeyChord = KeyChord::letter('=');
const PLUS: KeyChord = KeyChord::letter('+');
const MINUS: KeyChord = KeyChord::letter('-');
const UNDERSCORE: KeyChord = KeyChord::letter('_');

use Action::{
    ChangeTextSize, Delete, Extend, Indent, Move, MoveBlocks, MoveToNotebookEnd, NewNote, Outdent,
    Redo, SelectAll, SetKind, SplitBlock, ToggleChecked, ToggleFormat, ToggleListKind, Undo,
};
use CaretMovement::{Down, Left, LineEnd, LineStart, Right, Up, WordLeft, WordRight};

/// The action table: every action, its name, and the keys that name it under each [`KeyConventions`].
pub const ACTIONS: &[ActionRow] = &[
    row(Move(Left), "move left", &[LEFT], &[LEFT]),
    row(Move(Right), "move right", &[RIGHT], &[RIGHT]),
    row(
        Move(WordLeft),
        "move word left",
        &[control(LEFT)],
        &[alt(LEFT)],
    ),
    row(
        Move(WordRight),
        "move word right",
        &[control(RIGHT)],
        &[alt(RIGHT)],
    ),
    row(Move(Up), "move up", &[UP], &[UP]),
    row(Move(Down), "move down", &[DOWN], &[DOWN]),
    row(
        Move(LineStart),
        "move to line start",
        &[HOME],
        &[command(LEFT)],
    ),
    row(Move(LineEnd), "move to line end", &[END], &[command(RIGHT)]),
    row(
        Extend(Left),
        "extend selection left",
        &[shift(LEFT)],
        &[shift(LEFT)],
    ),
    row(
        Extend(Right),
        "extend selection right",
        &[shift(RIGHT)],
        &[shift(RIGHT)],
    ),
    row(
        Extend(WordLeft),
        "extend selection word left",
        &[shift(control(LEFT))],
        &[shift(alt(LEFT))],
    ),
    row(
        Extend(WordRight),
        "extend selection word right",
        &[shift(control(RIGHT))],
        &[shift(alt(RIGHT))],
    ),
    row(
        Extend(Up),
        "extend selection up",
        &[shift(UP)],
        &[shift(UP)],
    ),
    row(
        Extend(Down),
        "extend selection down",
        &[shift(DOWN)],
        &[shift(DOWN)],
    ),
    row(
        Extend(LineStart),
        "extend selection to line start",
        &[shift(HOME)],
        &[shift(command(LEFT))],
    ),
    row(
        Extend(LineEnd),
        "extend selection to line end",
        &[shift(END)],
        &[shift(command(RIGHT))],
    ),
    row(
        MoveToNotebookEnd(NotebookEnd::Start),
        "move to notebook start",
        &[control(HOME)],
        &[command(UP), command(HOME)],
    ),
    row(
        MoveToNotebookEnd(NotebookEnd::End),
        "move to notebook end",
        &[control(END)],
        &[command(DOWN), command(END)],
    ),
    row(SelectAll, "select all", &[control(A)], &[command(A)]),
    row(SplitBlock, "split block", &[ENTER], &[ENTER]),
    row(Delete(Left), "delete backward", &[BACKSPACE], &[BACKSPACE]),
    row(Delete(Right), "delete forward", &[DELETE], &[DELETE]),
    row(
        Delete(WordLeft),
        "delete word backward",
        &[control(BACKSPACE)],
        &[alt(BACKSPACE)],
    ),
    row(
        Delete(WordRight),
        "delete word forward",
        &[control(DELETE)],
        &[alt(DELETE)],
    ),
    row(Action::Cut, "cut", &[control(X)], &[command(X)]),
    row(Action::Copy, "copy", &[control(C)], &[command(C)]),
    row(Action::Paste, "paste", &[control(V)], &[command(V)]),
    row(Undo, "undo", &[control(Z)], &[command(Z)]),
    row(
        Redo,
        "redo",
        &[shift(control(Z)), control(Y)],
        &[shift(command(Z))],
    ),
    row(
        ToggleFormat(Formats::BOLD),
        "bold",
        &[control(B)],
        &[command(B)],
    ),
    row(
        ToggleFormat(Formats::ITALIC),
        "italic",
        &[control(I)],
        &[command(I)],
    ),
    row(
        ToggleFormat(Formats::UNDERLINE),
        "underline",
        &[control(U)],
        &[command(U)],
    ),
    row(
        ToggleFormat(Formats::STRIKETHROUGH),
        "strikethrough",
        &[shift(control(X))],
        &[shift(command(X))],
    ),
    row(
        ToggleFormat(Formats::HIGHLIGHT),
        "highlight",
        &[shift(control(H))],
        &[shift(command(H))],
    ),
    row(
        SetKind(Kind::LargeHeading),
        "large heading",
        &[shift(control(ONE))],
        &[shift(command(ONE))],
    ),
    row(
        SetKind(Kind::SmallHeading),
        "small heading",
        &[shift(control(TWO))],
        &[shift(command(TWO))],
    ),
    row(
        SetKind(Kind::Body),
        "body",
        &[shift(control(ZERO))],
        &[shift(command(ZERO))],
    ),
    row(
        ToggleListKind(Kind::Bullet),
        "bullet",
        &[shift(control(EIGHT))],
        &[shift(command(EIGHT))],
    ),
    row(
        ToggleListKind(Kind::Numbered),
        "numbered",
        &[shift(control(NINE))],
        &[shift(command(NINE))],
    ),
    row(
        ToggleListKind(Kind::Checkbox { checked: false }),
        "checkbox",
        &[shift(control(L))],
        &[shift(command(L))],
    ),
    row(
        ToggleChecked,
        "check or uncheck",
        &[control(ENTER)],
        &[command(ENTER)],
    ),
    row(
        Indent,
        "indent",
        &[TAB, control(CLOSING_BRACKET)],
        &[TAB, command(CLOSING_BRACKET)],
    ),
    row(
        Outdent,
        "outdent",
        &[shift(TAB), control(OPENING_BRACKET)],
        &[shift(TAB), command(OPENING_BRACKET)],
    ),
    row(
        MoveBlocks(MoveDirection::Up),
        "move blocks up",
        &[alt(control(UP))],
        &[alt(command(UP))],
    ),
    row(
        MoveBlocks(MoveDirection::Down),
        "move blocks down",
        &[alt(control(DOWN))],
        &[alt(command(DOWN))],
    ),
    row(NewNote, "new note", &[control(N)], &[command(N)]),
    row(
        ChangeTextSize(TextSizeChange::Larger),
        "larger text size",
        &[control(EQUALS), shift(control(PLUS)), control(PLUS)],
        &[command(EQUALS), shift(command(PLUS)), command(PLUS)],
    ),
    row(
        ChangeTextSize(TextSizeChange::Smaller),
        "smaller text size",
        &[control(MINUS), shift(control(UNDERSCORE))],
        &[command(MINUS), shift(command(UNDERSCORE))],
    ),
    row(
        ChangeTextSize(TextSizeChange::Default),
        "default text size",
        &[control(ZERO)],
        &[command(ZERO)],
    ),
];

/// The row of the action named `name`, or `None` when the table has none by that name.
#[must_use]
pub fn action_named(name: &str) -> Option<&'static ActionRow> {
    ACTIONS.iter().find(|row| row.name == name)
}

/// The action a pressed key names under `conventions`: the one whose chord is its key with exactly its modifiers
/// held. A released key names none.
#[must_use]
pub fn action_for_key(key: &KeyEvent, conventions: KeyConventions) -> Option<Action> {
    if key.state != KeyState::Pressed {
        return None;
    }
    let chord = KeyChord::of(key)?;
    ACTIONS
        .iter()
        .find(|row| row.keys(conventions).contains(&chord))
        .map(|row| row.action)
}

/// The action a command from the platform's input system names, or `None` for the commands that name none yet.
///
/// A line break splits the block. A move or a deletion by a character or a word, and a move by a line, name theirs,
/// where a line backward is up and forward is down. A move to either end of the document names the move to that end
/// of the notebook, selecting all names Select All, cut, copy and paste name theirs, undo and redo name Undo and Redo, and bold, italic and underline
/// name their format actions.
#[must_use]
pub const fn action_for_text_command(command: TextCommand) -> Option<Action> {
    match command {
        TextCommand::InsertLineBreak => Some(SplitBlock),
        TextCommand::SelectAll => Some(SelectAll),
        TextCommand::Cut => Some(Action::Cut),
        TextCommand::Copy => Some(Action::Copy),
        TextCommand::Paste => Some(Action::Paste),
        TextCommand::Undo => Some(Undo),
        TextCommand::Redo => Some(Redo),
        TextCommand::ToggleBold => Some(ToggleFormat(Formats::BOLD)),
        TextCommand::ToggleItalic => Some(ToggleFormat(Formats::ITALIC)),
        TextCommand::ToggleUnderline => Some(ToggleFormat(Formats::UNDERLINE)),
        TextCommand::Delete { direction, unit } => match (unit, direction) {
            (TextUnit::Character, TextDirection::Backward) => Some(Delete(Left)),
            (TextUnit::Character, TextDirection::Forward) => Some(Delete(Right)),
            (TextUnit::Word, TextDirection::Backward) => Some(Delete(WordLeft)),
            (TextUnit::Word, TextDirection::Forward) => Some(Delete(WordRight)),
            _ => None,
        },
        TextCommand::Move {
            direction,
            unit,
            extend,
        } => action_for_move(direction, unit, extend),
    }
}

const fn action_for_move(direction: TextDirection, unit: TextUnit, extend: bool) -> Option<Action> {
    let movement = match (unit, direction) {
        (TextUnit::Character, TextDirection::Backward) => Left,
        (TextUnit::Character, TextDirection::Forward) => Right,
        (TextUnit::Word, TextDirection::Backward) => WordLeft,
        (TextUnit::Word, TextDirection::Forward) => WordRight,
        (TextUnit::Line, TextDirection::Backward) => Up,
        (TextUnit::Line, TextDirection::Forward) => Down,
        (TextUnit::Document, TextDirection::Backward) if !extend => {
            return Some(MoveToNotebookEnd(NotebookEnd::Start));
        }
        (TextUnit::Document, TextDirection::Forward) if !extend => {
            return Some(MoveToNotebookEnd(NotebookEnd::End));
        }
        _ => return None,
    };
    Some(if extend {
        Extend(movement)
    } else {
        Move(movement)
    })
}
