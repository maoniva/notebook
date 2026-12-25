use notebook_model::{NoteBlock, Selection, SelectionEnd, TextPosition, TextSelection};

use super::applying::Applying;
use super::{HeadMove, InterfaceModel, LoadedNotebook, ReadFirst, TextInputChange};
use crate::actions::NoteEnd;

impl InterfaceModel {
    pub(super) fn move_to_note_end(
        &mut self,
        end: NoteEnd,
        head_move: HeadMove,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        let Some(note_end) = read_note_end(selection.head.text_position(), end, applying)? else {
            return Ok(false);
        };
        let mut head = note_end.text_position;
        if head == selection.head.text_position()
            && let Some(neighbour) = note_end.neighbour
            && let Some(neighbour_end) = read_note_end(neighbour, end, applying)?
        {
            head = neighbour_end.text_position;
        }
        let moved = if head_move == HeadMove::KeepsAnchor {
            Selection {
                anchor: selection.anchor,
                head: SelectionEnd::Text(head),
            }
        } else {
            Selection::caret(head)
        };
        self.set_selection(moved);
        applying.show_selection(moved.text(), TextInputChange::Selection);
        Ok(true)
    }
}

struct LoadedNoteEnd {
    text_position: TextPosition,
    neighbour: Option<TextPosition>,
}

fn read_note_end(
    in_note: TextPosition,
    end: NoteEnd,
    applying: &Applying<'_, impl LoadedNotebook>,
) -> Result<Option<LoadedNoteEnd>, ReadFirst> {
    let run = applying.run();
    let Some(note) = run.note_of(in_note.block) else {
        return Ok(None);
    };
    let place = |note_block: &NoteBlock| NoteBlock::place_in(run.blocks, note_block.block.id());
    let (Some(first), Some(last)) = (
        run.blocks_of(note).next().and_then(place),
        run.blocks_of(note).next_back().and_then(place),
    ) else {
        return Ok(None);
    };
    let (place, neighbour_place, reaches_that_end) = match end {
        NoteEnd::Start => (first, first.checked_sub(1), run.reaches_start),
        NoteEnd::End => (
            last,
            Some(last + 1).filter(|after| *after < run.blocks.len()),
            run.reaches_end,
        ),
    };
    if neighbour_place.is_none() && !reaches_that_end {
        applying.read(ReadFirst::RestOfNotes(TextSelection::caret(in_note)))?;
    }
    let block = &run.blocks[place].block;
    let text_position = match end {
        NoteEnd::Start => TextPosition::start_of(block.id()),
        NoteEnd::End => TextPosition::end_of(block),
    };
    let neighbour =
        neighbour_place.map(|neighbour| TextPosition::start_of(run.blocks[neighbour].block.id()));
    Ok(Some(LoadedNoteEnd {
        text_position,
        neighbour,
    }))
}
