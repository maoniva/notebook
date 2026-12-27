use host_contract::{ModifierKey, NamedKey};
use notebook_editing::MoveDirection;
use notebook_model::{Formats, Kind, NoteOrder};

use crate::actions::{
    ActionRow, CaretMovement, NamedAction, NoteEnd, NotebookEnd, Sidebar, TextSizeChange,
};
use crate::key_chords::KeyChord;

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
const F: KeyChord = KeyChord::letter('f');
const N: KeyChord = KeyChord::letter('n');
const U: KeyChord = KeyChord::letter('u');
const X: KeyChord = KeyChord::letter('x');
const L: KeyChord = KeyChord::letter('l');
const ZERO: KeyChord = KeyChord::digit('0');
const ONE: KeyChord = KeyChord::digit('1');
const TWO: KeyChord = KeyChord::digit('2');
const SEVEN: KeyChord = KeyChord::digit('7');
const EIGHT: KeyChord = KeyChord::digit('8');
const NINE: KeyChord = KeyChord::digit('9');
const Y: KeyChord = KeyChord::letter('y');
const Z: KeyChord = KeyChord::letter('z');
const CLOSING_BRACKET: KeyChord = KeyChord::letter(']');
const OPENING_BRACKET: KeyChord = KeyChord::letter('[');
const EQUALS: KeyChord = KeyChord::letter('=');
const PLUS: KeyChord = KeyChord::letter('+');
const MINUS: KeyChord = KeyChord::letter('-');
const COMMA: KeyChord = KeyChord::letter(',');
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
    row(
        NamedAction::CopyAsMarkdown,
        "copy as markdown",
        &[control(alt(C))],
        &[alt(command(C))],
    ),
    row(NamedAction::Paste, "paste", &[control(V)], &[command(V)]),
    row(
        NamedAction::PasteAndMatchStyle,
        "paste and match style",
        &[shift(control(V))],
        &[shift(alt(command(V)))],
    ),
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
        ToggleListKind(Kind::Dash),
        "dash",
        &[shift(control(SEVEN))],
        &[shift(command(SEVEN))],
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
    row(
        NamedAction::StartSearch,
        "search",
        &[control(F)],
        &[command(F)],
    ),
    row(
        NamedAction::SetNoteOrder(NoteOrder::Written),
        "order notes by written",
        &[],
        &[],
    ),
    row(
        NamedAction::SetNoteOrder(NoteOrder::Created),
        "order notes by created",
        &[],
        &[],
    ),
    row(
        NamedAction::SetNoteOrder(NoteOrder::Modified),
        "order notes by edited",
        &[],
        &[],
    ),
    row(
        NamedAction::ShowRecentlyDeleted,
        "show recently deleted",
        &[],
        &[],
    ),
    row(NamedAction::ShowNotes, "show notes", &[], &[]),
    row(
        NamedAction::ToggleSettingsPane,
        "appearance",
        &[control(COMMA)],
        &[command(COMMA)],
    ),
    row(NamedAction::ToggleCheckSpelling, "check spelling", &[], &[]),
    row(
        NamedAction::ToggleCorrectSpelling,
        "correct spelling",
        &[],
        &[],
    ),
    row(
        NamedAction::ToggleCapitalizeSentences,
        "capitalize sentences",
        &[],
        &[],
    ),
];
