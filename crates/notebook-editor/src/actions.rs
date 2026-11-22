use host_contract::{KeyConventions, KeyEvent, KeyState, ModifierKey, NamedKey};
use notebook_editing::MoveDirection;
use notebook_model::{Formats, Kind};

pub use crate::caret_movement::CaretMovement;
use crate::key_chords::KeyChord;
pub use crate::notebook_and_note_ends::{NoteEnd, NotebookEnd};
pub use crate::sidebar::Sidebar;
pub use crate::text_size::TextSizeChange;

/// Something a person can ask the app to do by name. Keys, the toolbar, the platform's text commands and scripts
/// all name actions from [`ACTIONS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedAction {
    /// Moves the caret, making the selection a caret wherever it was.
    Move(CaretMovement),
    /// Moves the selection head, keeping the selection anchor where it is.
    Extend(CaretMovement),
    /// Moves the caret to the start or the end of the notebook, reading its blocks there when they are not loaded.
    MoveToNotebookEnd(NotebookEnd),
    /// Moves the caret to the start or the end of the note the selection head is in, or of the note before or after
    /// when the head is already there, reading the rest of the note when that end is not loaded.
    MoveToNoteEnd(NoteEnd),
    /// Moves the selection head as [`Self::MoveToNoteEnd`] moves the caret, keeping the selection anchor where it is.
    ExtendToNoteEnd(NoteEnd),
    /// Selects the note the caret is in, from the start of its first block to the end of its last.
    SelectAll,
    /// Splits the block at the caret, as Return does, after deleting the selection if there is one.
    SplitBlock,
    /// Deletes the selection, or the text from the caret to where the movement would take it: a character or a
    /// word, to the left or the right, or back to the start of the line as laid out. At a block's start or end,
    /// deleting by a character or a word joins the block to its neighbour in the note; deleting to the line start
    /// deletes nothing at a line's start, as `NSTextView`'s `deleteToBeginningOfLine:` does, and still takes the key,
    /// so that the platform does not delete by a rule of its own.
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
    /// Stops what the pointer is doing, as Escape does: a dragged list item goes back to its place.
    Cancel,
    /// Steps the text size, keeping the caret's block where it is on screen when the caret is in view, and the
    /// viewport anchor otherwise.
    ChangeTextSize(TextSizeChange),
    /// Hides the toolbar and shows the platform's edit menu, as the toolbar's more control does.
    ShowEditMenu,
    /// Opens the sidebar, or closes it when it is open.
    ToggleSidebar(Sidebar),
    /// Switches the info sidebar's dates between relative, as "3 days ago", and full.
    ToggleRelativeDates,
}

impl NamedAction {
    /// Whether the action moves the caret or the selection to another place, as moving, extending, selecting all,
    /// splitting a block, deleting and making a new note do.
    #[must_use]
    pub const fn moves_caret(self) -> bool {
        matches!(
            self,
            Self::Move(_)
                | Self::Extend(_)
                | Self::MoveToNotebookEnd(_)
                | Self::MoveToNoteEnd(_)
                | Self::ExtendToNoteEnd(_)
                | Self::SelectAll
                | Self::SplitBlock
                | Self::Delete(_)
                | Self::NewNote
        )
    }

    /// Whether the action acts on the selection, so that the blocks the selection is in are read back first when they
    /// were let go of. Moving to the notebook's ends, new note, undo, redo, the text size, cancel and showing the edit
    /// menu do not.
    #[must_use]
    pub const fn acts_on_selection(self) -> bool {
        !matches!(
            self,
            Self::ShowEditMenu
                | Self::ToggleSidebar(_)
                | Self::ToggleRelativeDates
                | Self::MoveToNotebookEnd(_)
                | Self::NewNote
                | Self::Undo
                | Self::Redo
                | Self::ChangeTextSize(_)
                | Self::Cancel
        )
    }
}

/// One row of the action table: an action, its name and the keys that name it under each [`KeyConventions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRow {
    /// The action.
    pub action: NamedAction,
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
    action: NamedAction,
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
const ESCAPE: KeyChord = KeyChord::plain(NamedKey::Escape);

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

use CaretMovement::{Down, Left, LineEnd, LineStart, Right, Up, WordLeft, WordRight};
use NamedAction::{
    Cancel, ChangeTextSize, Delete, Extend, ExtendToNoteEnd, Indent, Move, MoveBlocks,
    MoveToNoteEnd, MoveToNotebookEnd, NewNote, Outdent, Redo, SelectAll, SetKind, SplitBlock,
    ToggleChecked, ToggleFormat, ToggleListKind, Undo,
};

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
        &[command(HOME)],
    ),
    row(
        MoveToNotebookEnd(NotebookEnd::End),
        "move to notebook end",
        &[control(END)],
        &[command(END)],
    ),
    row(
        MoveToNoteEnd(NoteEnd::Start),
        "move to note start",
        &[control(UP)],
        &[command(UP)],
    ),
    row(
        MoveToNoteEnd(NoteEnd::End),
        "move to note end",
        &[control(DOWN)],
        &[command(DOWN)],
    ),
    row(
        ExtendToNoteEnd(NoteEnd::Start),
        "extend selection to note start",
        &[shift(control(UP))],
        &[shift(command(UP))],
    ),
    row(
        ExtendToNoteEnd(NoteEnd::End),
        "extend selection to note end",
        &[shift(control(DOWN))],
        &[shift(command(DOWN))],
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
    row(
        Delete(LineStart),
        "delete to line start",
        &[shift(control(BACKSPACE))],
        &[command(BACKSPACE)],
    ),
    row(NamedAction::Cut, "cut", &[control(X)], &[command(X)]),
    row(NamedAction::Copy, "copy", &[control(C)], &[command(C)]),
    row(NamedAction::Paste, "paste", &[control(V)], &[command(V)]),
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
        &[shift(alt(UP))],
        &[alt(command(UP))],
    ),
    row(
        MoveBlocks(MoveDirection::Down),
        "move blocks down",
        &[shift(alt(DOWN))],
        &[alt(command(DOWN))],
    ),
    row(NewNote, "new note", &[control(N)], &[command(N)]),
    row(Cancel, "cancel", &[ESCAPE], &[ESCAPE]),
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
    row(NamedAction::ShowEditMenu, "show edit menu", &[], &[]),
    row(
        NamedAction::ToggleSidebar(Sidebar::Notes),
        "show or hide notes sidebar",
        &[control(ONE)],
        &[command(ONE)],
    ),
    row(
        NamedAction::ToggleSidebar(Sidebar::Info),
        "show or hide info sidebar",
        &[control(TWO)],
        &[command(TWO)],
    ),
    row(
        NamedAction::ToggleRelativeDates,
        "relative or full dates",
        &[],
        &[],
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
pub fn action_for_key(key: &KeyEvent, conventions: KeyConventions) -> Option<NamedAction> {
    if key.state != KeyState::Pressed {
        return None;
    }
    let chord = KeyChord::of(key)?;
    ACTIONS
        .iter()
        .find(|row| row.keys(conventions).contains(&chord))
        .map(|row| row.action)
}
