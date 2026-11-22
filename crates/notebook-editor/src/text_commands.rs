use host_contract::{TextCommand, TextDirection, TextUnit};
use notebook_model::Formats;

use crate::actions::{CaretMovement, NamedAction, NoteEnd};

use CaretMovement::{Down, Left, LineStart, Right, Up, WordLeft, WordRight};
use NamedAction::{
    Delete, Extend, ExtendToNoteEnd, Move, MoveToNoteEnd, Redo, SelectAll, SplitBlock,
    ToggleFormat, Undo,
};

/// The action a command from the platform's input system names, or `None` for the commands that name none yet.
///
/// A line break splits the block. A move or a deletion by a character or a word, and a move by a line, name theirs,
/// where a line backward is up and forward is down; a deletion by a line backward deletes to the line start. A move
/// to either end of the document, which the platform binds to the keys for a note's ends, names the move or the
/// extension to that end of the note, selecting all names Select All, cut, copy and paste name theirs, undo and redo
/// name Undo and Redo, and bold, italic and underline name their format actions.
#[must_use]
pub const fn action_for_text_command(command: TextCommand) -> Option<NamedAction> {
    match command {
        TextCommand::InsertLineBreak => Some(SplitBlock),
        TextCommand::SelectAll => Some(SelectAll),
        TextCommand::Cut => Some(NamedAction::Cut),
        TextCommand::Copy => Some(NamedAction::Copy),
        TextCommand::Paste => Some(NamedAction::Paste),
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
            (TextUnit::Line, TextDirection::Backward) => Some(Delete(LineStart)),
            (TextUnit::Line, TextDirection::Forward)
            | (
                TextUnit::Sentence | TextUnit::Paragraph | TextUnit::Document,
                TextDirection::Backward | TextDirection::Forward,
            ) => None,
        },
        TextCommand::Move {
            direction,
            unit,
            extend,
        } => action_for_move(direction, unit, extend),
    }
}

const fn action_for_move(
    direction: TextDirection,
    unit: TextUnit,
    extend: bool,
) -> Option<NamedAction> {
    let movement = match (unit, direction) {
        (TextUnit::Character, TextDirection::Backward) => Left,
        (TextUnit::Character, TextDirection::Forward) => Right,
        (TextUnit::Word, TextDirection::Backward) => WordLeft,
        (TextUnit::Word, TextDirection::Forward) => WordRight,
        (TextUnit::Line, TextDirection::Backward) => Up,
        (TextUnit::Line, TextDirection::Forward) => Down,
        (TextUnit::Document, direction) => {
            let end = match direction {
                TextDirection::Backward => NoteEnd::Start,
                TextDirection::Forward => NoteEnd::End,
            };
            return Some(if extend {
                ExtendToNoteEnd(end)
            } else {
                MoveToNoteEnd(end)
            });
        }
        _ => return None,
    };
    Some(if extend {
        Extend(movement)
    } else {
        Move(movement)
    })
}
