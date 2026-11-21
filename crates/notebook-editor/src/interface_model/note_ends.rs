use notebook_editing::LoadedRun;
use notebook_model::{NoteId, Selection, TextPosition};

use super::applying::Applying;
use super::{InterfaceModel, LoadedNotebook, ReadFirst};
use crate::actions::NoteEnd;

impl InterfaceModel {
    pub(super) fn move_to_note_end(
        &mut self,
        end: NoteEnd,
        extend: bool,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        let Some(note_end) = read_note_end(selection.head, end, applying)? else {
            return Ok(false);
        };
        let mut head = note_end.position;
        if head == selection.head
            && let Some(neighbour) = note_end.neighbour
            && let Some(neighbour_end) = read_note_end(neighbour, end, applying)?
        {
            head = neighbour_end.position;
        }
        let moved = if extend {
            Selection {
                anchor: selection.anchor,
                head,
            }
        } else {
            Selection::caret(head)
        };
        self.set_selection(moved);
        applying.show_selection(moved, false);
        Ok(true)
    }
}

struct LoadedNoteEnd {
    position: TextPosition,
    neighbour: Option<TextPosition>,
}

fn note_of(run: LoadedRun<'_>, position: TextPosition) -> Option<NoteId> {
    run.blocks
        .iter()
        .find(|note_block| note_block.block.id() == position.block)
        .map(|note_block| note_block.note)
}

fn read_note_end(
    in_note: TextPosition,
    end: NoteEnd,
    applying: &Applying<'_, impl LoadedNotebook>,
) -> Result<Option<LoadedNoteEnd>, ReadFirst> {
    let run = applying.run();
    let Some(note) = note_of(run, in_note) else {
        return Ok(None);
    };
    let in_note_places = || {
        run.blocks
            .iter()
            .enumerate()
            .filter(|(_, note_block)| note_block.note == note)
            .map(|(place, _)| place)
    };
    let (Some(first), Some(last)) = (in_note_places().next(), in_note_places().next_back()) else {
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
        applying.read(ReadFirst::RestOfNotes(Selection::caret(in_note)))?;
    }
    let block = &run.blocks[place].block;
    let position = match end {
        NoteEnd::Start => TextPosition::start_of(block.id()),
        NoteEnd::End => TextPosition::end_of(block),
    };
    let neighbour =
        neighbour_place.map(|neighbour| TextPosition::start_of(run.blocks[neighbour].block.id()));
    Ok(Some(LoadedNoteEnd {
        position,
        neighbour,
    }))
}
