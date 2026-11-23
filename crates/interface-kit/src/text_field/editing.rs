use std::ops::Range;

use host_contract::{
    InputOffset, InputRange, InputSelection, Key, KeyConventions, KeyEvent, KeyState, ModifierKey,
    Modifiers, NamedKey, TextCommand, TextDirection, TextUnit,
};

use super::FieldEnd;

/// What a key or a text command does in a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEdit {
    Move {
        direction: TextDirection,
        unit: FieldUnit,
        extend: bool,
    },
    Delete {
        direction: TextDirection,
        unit: FieldUnit,
    },
    SelectAll,
    Cut,
    Copy,
    Paste,
    Finish(FieldEnd),
    Nothing,
}

/// How far a move or a delete in a text field goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldUnit {
    Character,
    Word,
    Line,
}

const fn modifiers(keys: &[ModifierKey]) -> Modifiers {
    let mut held = Modifiers::NONE;
    let mut index = 0;
    while index < keys.len() {
        held = held.with(keys[index]);
        index += 1;
    }
    held
}

/// The edit a pressed key names in a text field under `conventions`, or `None` for a key the field does not take,
/// such as Tab or a key with text, which the host types through the document.
pub fn edit_for_key(key: &KeyEvent, conventions: KeyConventions) -> Option<FieldEdit> {
    if key.state != KeyState::Pressed {
        return None;
    }
    let held = key.modifiers;
    let shift = held.contains(ModifierKey::Shift);
    let without_shift = [ModifierKey::Control, ModifierKey::Alt, ModifierKey::Command]
        .into_iter()
        .filter(|modifier| held.contains(*modifier))
        .fold(Modifiers::NONE, Modifiers::with);
    let (word, line) = match conventions {
        KeyConventions::ControlKey => (modifiers(&[ModifierKey::Control]), None),
        KeyConventions::CommandKey => (
            modifiers(&[ModifierKey::Alt]),
            Some(modifiers(&[ModifierKey::Command])),
        ),
    };
    let shortcut = match conventions {
        KeyConventions::ControlKey => ModifierKey::Control,
        KeyConventions::CommandKey => ModifierKey::Command,
    };
    let unit_for = |modifiers: Modifiers| {
        if modifiers == Modifiers::NONE {
            Some(FieldUnit::Character)
        } else if modifiers == word {
            Some(FieldUnit::Word)
        } else if Some(modifiers) == line {
            Some(FieldUnit::Line)
        } else {
            None
        }
    };
    match &key.key {
        Key::Named(named) => named_key_edit(*named, (shift, without_shift), unit_for),
        Key::Character(text) if without_shift == modifiers(&[shortcut]) => {
            shortcut_edit(text, shift)
        }
        Key::Character(_) => None,
    }
}

fn named_key_edit(
    named: NamedKey,
    (shift, without_shift): (bool, Modifiers),
    unit_for: impl Fn(Modifiers) -> Option<FieldUnit>,
) -> Option<FieldEdit> {
    let to_end = |direction| FieldEdit::Move {
        direction,
        unit: FieldUnit::Line,
        extend: shift,
    };
    match named {
        NamedKey::Enter if without_shift == Modifiers::NONE => {
            Some(FieldEdit::Finish(FieldEnd::Submitted))
        }
        NamedKey::Escape if without_shift == Modifiers::NONE => {
            Some(FieldEdit::Finish(FieldEnd::Cancelled))
        }
        NamedKey::ArrowLeft | NamedKey::ArrowRight => {
            let direction = if named == NamedKey::ArrowLeft {
                TextDirection::Backward
            } else {
                TextDirection::Forward
            };
            unit_for(without_shift).map(|unit| FieldEdit::Move {
                direction,
                unit,
                extend: shift,
            })
        }
        NamedKey::Home | NamedKey::ArrowUp => Some(to_end(TextDirection::Backward)),
        NamedKey::End | NamedKey::ArrowDown => Some(to_end(TextDirection::Forward)),
        NamedKey::Backspace | NamedKey::Delete => {
            let direction = if named == NamedKey::Backspace {
                TextDirection::Backward
            } else {
                TextDirection::Forward
            };
            let unit = if shift {
                Some(FieldUnit::Line)
            } else {
                unit_for(without_shift)
            };
            unit.map(|unit| FieldEdit::Delete { direction, unit })
        }
        _ => None,
    }
}

fn shortcut_edit(text: &str, shift: bool) -> Option<FieldEdit> {
    match (text.to_lowercase().as_str(), shift) {
        ("a", false) => Some(FieldEdit::SelectAll),
        ("x", false) => Some(FieldEdit::Cut),
        ("c", false) => Some(FieldEdit::Copy),
        ("v", false) => Some(FieldEdit::Paste),
        ("z" | "y", _) => Some(FieldEdit::Nothing),
        _ => None,
    }
}

/// The edit a text command of the platform's names in a text field. A field keeps no undo steps, so undo and redo
/// do nothing, and it holds no format.
pub const fn edit_for_command(command: TextCommand) -> FieldEdit {
    match command {
        TextCommand::InsertLineBreak => FieldEdit::Finish(FieldEnd::Submitted),
        TextCommand::Delete { direction, unit } => FieldEdit::Delete {
            direction,
            unit: field_unit(unit),
        },
        TextCommand::Move {
            direction,
            unit,
            extend,
        } => FieldEdit::Move {
            direction,
            unit: field_unit(unit),
            extend,
        },
        TextCommand::SelectAll => FieldEdit::SelectAll,
        TextCommand::Cut => FieldEdit::Cut,
        TextCommand::Copy => FieldEdit::Copy,
        TextCommand::Paste => FieldEdit::Paste,
        TextCommand::Undo
        | TextCommand::Redo
        | TextCommand::ToggleBold
        | TextCommand::ToggleItalic
        | TextCommand::ToggleUnderline => FieldEdit::Nothing,
    }
}

const fn field_unit(unit: TextUnit) -> FieldUnit {
    match unit {
        TextUnit::Character => FieldUnit::Character,
        TextUnit::Word => FieldUnit::Word,
        TextUnit::Sentence | TextUnit::Line | TextUnit::Paragraph | TextUnit::Document => {
            FieldUnit::Line
        }
    }
}

/// Where a move by `unit` from `offset` lands in `text`, or `None` at the text's end that way.
pub fn boundary(
    text: &str,
    offset: usize,
    unit: FieldUnit,
    direction: TextDirection,
) -> Option<usize> {
    let offset = offset.min(text.len());
    match (unit, direction) {
        (FieldUnit::Character, TextDirection::Forward) => text[offset..]
            .chars()
            .next()
            .map(|character| offset + character.len_utf8()),
        (FieldUnit::Character, TextDirection::Backward) => text[..offset]
            .chars()
            .next_back()
            .map(|character| offset - character.len_utf8()),
        (FieldUnit::Word, TextDirection::Forward) => {
            let rest = &text[offset..];
            let start = rest.find(char::is_alphanumeric)?;
            let end = rest[start..]
                .find(|character: char| !character.is_alphanumeric())
                .map_or(rest.len(), |end| start + end);
            Some(offset + end)
        }
        (FieldUnit::Word, TextDirection::Backward) => {
            let before = &text[..offset];
            let end = before.rfind(char::is_alphanumeric)?;
            let start = before[..end]
                .rfind(|character: char| !character.is_alphanumeric())
                .map_or(0, |space| {
                    space + before[space..].chars().next().map_or(1, char::len_utf8)
                });
            Some(start)
        }
        (FieldUnit::Line, TextDirection::Forward) => (offset < text.len()).then_some(text.len()),
        (FieldUnit::Line, TextDirection::Backward) => (offset > 0).then_some(0),
    }
}

/// The selection after a move by `unit`. A move by a character that is not extending collapses a selection to its
/// end that way.
pub fn moved(
    text: &str,
    selection: InputSelection,
    (direction, unit): (TextDirection, FieldUnit),
    extend: bool,
) -> InputSelection {
    let range = selection.range();
    if !extend && range.start != range.end && unit == FieldUnit::Character {
        let caret = match direction {
            TextDirection::Forward => range.end,
            TextDirection::Backward => range.start,
        };
        return InputSelection {
            anchor: caret,
            head: caret,
        };
    }
    let head = boundary(text, selection.head.0, unit, direction).unwrap_or(match direction {
        TextDirection::Forward => text.len(),
        TextDirection::Backward => 0,
    });
    let head = InputOffset(head);
    InputSelection {
        anchor: if extend { selection.anchor } else { head },
        head,
    }
}

/// The text a delete by `unit` takes: the selection when it is not a caret.
pub fn deleted_range(
    text: &str,
    selection: InputSelection,
    direction: TextDirection,
    unit: FieldUnit,
) -> InputRange {
    let range = selection.range();
    if range.start != range.end {
        return range;
    }
    let caret = selection.head.0;
    let other = boundary(text, caret, unit, direction).unwrap_or(caret);
    InputRange {
        start: InputOffset(caret.min(other)),
        end: InputOffset(caret.max(other)),
    }
}

/// The word around `offset`, or the stretch between words there, for a double click.
pub fn word_around(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let is_word = |character: char| character.is_alphanumeric();
    let on_word = text[offset..].chars().next().is_some_and(is_word)
        || text[..offset].chars().next_back().is_some_and(is_word);
    let same = |character: char| is_word(character) == on_word;
    let start = text[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, character)| same(*character))
        .last()
        .map_or(offset, |(start, _)| start);
    let end = text[offset..]
        .char_indices()
        .take_while(|(_, character)| same(*character))
        .last()
        .map_or(offset, |(start, character)| {
            offset + start + character.len_utf8()
        });
    start..end
}
