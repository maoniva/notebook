use std::fmt;

use host_contract::{
    Key, KeyConventions, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, TextCommand,
    TextDirection, TextUnit,
};
use notebook_model::Kind;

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
    /// Reverses the latest undo step and puts back the selection from before it, reading its blocks and bringing
    /// them into view when they are not on screen.
    Undo,
    /// Makes the latest undo step undone again, with the selection after it.
    Redo,
    /// Gives every block the selection touches a kind.
    SetKind(Kind),
    /// Makes every block the selection touches a list item of a kind, or body when every one already has that kind.
    /// Every checkbox list item counts as the kind checkbox, checked or not.
    ToggleListKind(Kind),
    /// Checks every checkbox list item the selection touches, or unchecks them when every one is checked.
    ToggleChecked,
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

/// The key of a [`KeyChord`]: a key with a name, or a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordKey {
    /// A key with a name.
    Named(NamedKey),
    /// A letter key, as a small letter. It matches whatever case the platform reports.
    Letter(char),
    /// A digit key. With Shift held it also matches the character Shift types with the digit on a US layout, such
    /// as `!` for `1`.
    Digit(char),
}

/// A key held with modifier keys that names an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// The key pressed.
    pub key: ChordKey,
    /// Exactly the modifier keys held with it.
    pub modifiers: Modifiers,
}

impl KeyChord {
    const fn plain(key: NamedKey) -> Self {
        Self {
            key: ChordKey::Named(key),
            modifiers: Modifiers::NONE,
        }
    }

    const fn letter(letter: char) -> Self {
        Self {
            key: ChordKey::Letter(letter),
            modifiers: Modifiers::NONE,
        }
    }

    const fn digit(digit: char) -> Self {
        Self {
            key: ChordKey::Digit(digit),
            modifiers: Modifiers::NONE,
        }
    }

    const fn with(self, modifier: ModifierKey) -> Self {
        Self {
            key: self.key,
            modifiers: self.modifiers.with(modifier),
        }
    }

    /// The key event a person makes by pressing the chord.
    #[must_use]
    pub fn pressed(self) -> KeyEvent {
        let key = match self.key {
            ChordKey::Named(named) => Key::Named(named),
            ChordKey::Letter(letter) | ChordKey::Digit(letter) => {
                Key::Character(letter.to_string())
            }
        };
        KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers: self.modifiers,
            text: None,
        }
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (modifier, word) in MODIFIER_WORDS {
            if self.modifiers.contains(modifier) {
                write!(f, "{word}+")?;
            }
        }
        match self.key {
            ChordKey::Named(named) => write!(f, "{named:?}"),
            ChordKey::Letter(letter) | ChordKey::Digit(letter) => {
                write!(f, "{}", letter.to_ascii_uppercase())
            }
        }
    }
}

const MODIFIER_WORDS: [(ModifierKey, &str); 4] = [
    (ModifierKey::Shift, "Shift"),
    (ModifierKey::Control, "Control"),
    (ModifierKey::Alt, "Alt"),
    (ModifierKey::Command, "Command"),
];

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
const L: KeyChord = KeyChord::letter('l');
const ZERO: KeyChord = KeyChord::digit('0');
const ONE: KeyChord = KeyChord::digit('1');
const TWO: KeyChord = KeyChord::digit('2');
const EIGHT: KeyChord = KeyChord::digit('8');
const NINE: KeyChord = KeyChord::digit('9');
const Y: KeyChord = KeyChord::letter('y');
const Z: KeyChord = KeyChord::letter('z');

const SHIFTED_DIGITS_ON_A_US_LAYOUT: [(char, char); 10] = [
    (')', '0'),
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
];

use Action::{
    Delete, Extend, Move, MoveToNotebookEnd, Redo, SelectAll, SetKind, SplitBlock, ToggleChecked,
    ToggleListKind, Undo,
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
    row(Undo, "undo", &[control(Z)], &[command(Z)]),
    row(
        Redo,
        "redo",
        &[shift(control(Z)), control(Y)],
        &[shift(command(Z))],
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
    let chord_key = match &key.key {
        Key::Named(named) => ChordKey::Named(*named),
        Key::Character(text) => {
            let mut letters = text.chars().flat_map(char::to_lowercase);
            match (letters.next(), letters.next()) {
                (Some(letter), None) => chord_key_for(letter, key.modifiers),
                _ => return None,
            }
        }
    };
    let chord = KeyChord {
        key: chord_key,
        modifiers: key.modifiers,
    };
    ACTIONS
        .iter()
        .find(|row| row.keys(conventions).contains(&chord))
        .map(|row| row.action)
}

fn chord_key_for(character: char, modifiers: Modifiers) -> ChordKey {
    let shifted_digit = SHIFTED_DIGITS_ON_A_US_LAYOUT
        .iter()
        .find(|(shifted, _)| *shifted == character)
        .map(|(_, digit)| *digit)
        .filter(|_| modifiers.contains(ModifierKey::Shift));
    match shifted_digit {
        Some(digit) => ChordKey::Digit(digit),
        None if character.is_ascii_digit() => ChordKey::Digit(character),
        None => ChordKey::Letter(character),
    }
}

/// The action a command from the platform's input system names, or `None` for the commands that name none yet.
///
/// A line break splits the block. A move or a deletion by a character or a word, and a move by a line, name theirs,
/// where a line backward is up and forward is down. A move to either end of the document names the move to that end
/// of the notebook, selecting all names Select All, and undo and redo name Undo and Redo.
#[must_use]
pub const fn action_for_text_command(command: TextCommand) -> Option<Action> {
    match command {
        TextCommand::InsertLineBreak => Some(SplitBlock),
        TextCommand::SelectAll => Some(SelectAll),
        TextCommand::Undo => Some(Undo),
        TextCommand::Redo => Some(Redo),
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
        _ => None,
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
