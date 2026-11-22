use host_contract::{ModifierKey, Modifiers, NamedKey, TextCommand, TextDirection, TextUnit};

use TextDirection::{Backward, Forward};
use TextUnit::{Character, Document, Line, Word};

const fn moving(direction: TextDirection, unit: TextUnit, extend: bool) -> TextCommand {
    TextCommand::Move {
        direction,
        unit,
        extend,
    }
}

const fn deleting(direction: TextDirection, unit: TextUnit) -> TextCommand {
    TextCommand::Delete { direction, unit }
}

const COMMANDS: [(&str, TextCommand); 41] = [
    ("insertNewline:", TextCommand::InsertLineBreak),
    ("insertLineBreak:", TextCommand::InsertLineBreak),
    ("insertParagraphSeparator:", TextCommand::InsertLineBreak),
    (
        "insertNewlineIgnoringFieldEditor:",
        TextCommand::InsertLineBreak,
    ),
    ("deleteBackward:", deleting(Backward, Character)),
    (
        "deleteBackwardByDecomposingPreviousCharacter:",
        deleting(Backward, Character),
    ),
    ("deleteForward:", deleting(Forward, Character)),
    ("deleteWordBackward:", deleting(Backward, Word)),
    ("deleteWordForward:", deleting(Forward, Word)),
    ("deleteToBeginningOfLine:", deleting(Backward, Line)),
    ("moveLeft:", moving(Backward, Character, false)),
    ("moveBackward:", moving(Backward, Character, false)),
    ("moveRight:", moving(Forward, Character, false)),
    ("moveForward:", moving(Forward, Character, false)),
    ("moveUp:", moving(Backward, Line, false)),
    ("moveDown:", moving(Forward, Line, false)),
    ("moveWordLeft:", moving(Backward, Word, false)),
    ("moveWordBackward:", moving(Backward, Word, false)),
    ("moveWordRight:", moving(Forward, Word, false)),
    ("moveWordForward:", moving(Forward, Word, false)),
    (
        "moveLeftAndModifySelection:",
        moving(Backward, Character, true),
    ),
    (
        "moveBackwardAndModifySelection:",
        moving(Backward, Character, true),
    ),
    (
        "moveRightAndModifySelection:",
        moving(Forward, Character, true),
    ),
    (
        "moveForwardAndModifySelection:",
        moving(Forward, Character, true),
    ),
    ("moveUpAndModifySelection:", moving(Backward, Line, true)),
    ("moveDownAndModifySelection:", moving(Forward, Line, true)),
    (
        "moveWordLeftAndModifySelection:",
        moving(Backward, Word, true),
    ),
    (
        "moveWordBackwardAndModifySelection:",
        moving(Backward, Word, true),
    ),
    (
        "moveWordRightAndModifySelection:",
        moving(Forward, Word, true),
    ),
    (
        "moveWordForwardAndModifySelection:",
        moving(Forward, Word, true),
    ),
    (
        "moveToBeginningOfDocument:",
        moving(Backward, Document, false),
    ),
    ("moveToEndOfDocument:", moving(Forward, Document, false)),
    (
        "moveToBeginningOfDocumentAndModifySelection:",
        moving(Backward, Document, true),
    ),
    (
        "moveToEndOfDocumentAndModifySelection:",
        moving(Forward, Document, true),
    ),
    ("selectAll:", TextCommand::SelectAll),
    ("cut:", TextCommand::Cut),
    ("copy:", TextCommand::Copy),
    ("paste:", TextCommand::Paste),
    ("undo:", TextCommand::Undo),
    ("redo:", TextCommand::Redo),
    ("toggleBoldface:", TextCommand::ToggleBold),
];

/// The command an `AppKit` selector names, as `doCommandBySelector:` or a menu sends it.
///
/// It is `None` for a selector the contract cannot say, such as `moveToBeginningOfLine:` (`docs/not-yet.md`),
/// `insertTab:` or `cancelOperation:`.
#[must_use]
pub fn text_command_for_selector(selector: &str) -> Option<TextCommand> {
    match selector {
        "italic:" => Some(TextCommand::ToggleItalic),
        "underline:" => Some(TextCommand::ToggleUnderline),
        _ => COMMANDS
            .into_iter()
            .find(|(name, _)| *name == selector)
            .map(|(_, command)| command),
    }
}

/// The selector `AppKit`'s standard key bindings give a named key with `modifiers` held.
///
/// It is what `interpretKeyEvents:` sends to `doCommandBySelector:` with a keyboard layout that composes nothing.
#[must_use]
pub const fn standard_selector(named: NamedKey, modifiers: Modifiers) -> Option<&'static str> {
    let option = modifiers.contains(ModifierKey::Alt);
    let shift = modifiers.contains(ModifierKey::Shift);
    let command = modifiers.contains(ModifierKey::Command);
    if command && !option && matches!(named, NamedKey::Backspace) {
        return Some("deleteToBeginningOfLine:");
    }
    let selector = match (named, option, shift) {
        (NamedKey::Enter, _, _) => "insertNewline:",
        (NamedKey::Tab, _, false) => "insertTab:",
        (NamedKey::Tab, _, true) => "insertBacktab:",
        (NamedKey::Escape, _, _) => "cancelOperation:",
        (NamedKey::Backspace, false, _) => "deleteBackward:",
        (NamedKey::Backspace, true, _) => "deleteWordBackward:",
        (NamedKey::Delete, false, _) => "deleteForward:",
        (NamedKey::Delete, true, _) => "deleteWordForward:",
        (NamedKey::ArrowLeft, false, false) => "moveLeft:",
        (NamedKey::ArrowLeft, false, true) => "moveLeftAndModifySelection:",
        (NamedKey::ArrowLeft, true, false) => "moveWordLeft:",
        (NamedKey::ArrowLeft, true, true) => "moveWordLeftAndModifySelection:",
        (NamedKey::ArrowRight, false, false) => "moveRight:",
        (NamedKey::ArrowRight, false, true) => "moveRightAndModifySelection:",
        (NamedKey::ArrowRight, true, false) => "moveWordRight:",
        (NamedKey::ArrowRight, true, true) => "moveWordRightAndModifySelection:",
        (NamedKey::ArrowUp, _, false) => "moveUp:",
        (NamedKey::ArrowUp, _, true) => "moveUpAndModifySelection:",
        (NamedKey::ArrowDown, _, false) => "moveDown:",
        (NamedKey::ArrowDown, _, true) => "moveDownAndModifySelection:",
        (NamedKey::Home, _, _) => "scrollToBeginningOfDocument:",
        (NamedKey::End, _, _) => "scrollToEndOfDocument:",
        (NamedKey::PageUp, _, _) => "scrollPageUp:",
        (NamedKey::PageDown, _, _) => "scrollPageDown:",
        (NamedKey::Unidentified, _, _) => return None,
    };
    Some(selector)
}
