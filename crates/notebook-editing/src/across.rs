use notebook_model::{Block, Formats, NoteBlock, NoteId, Selection, TextPosition};

use crate::edit::{LoadedRun, NotePlace, PlannedEdit, PutNote, Refusal};
use crate::note_blocks::{NoteBlocks, rebuilt};
use crate::plan::{Replacing, caret_in, plan_replace_text};
use crate::spans::{Replacement, spans_after, spans_after_replacing, spans_before, spans_joined};

pub struct Across<'a> {
    pub start: TextPosition,
    pub end: TextPosition,
    pub text: &'a str,
    pub formats: Formats,
}

pub fn plan_replace_across(
    run: LoadedRun<'_>,
    across: &Across<'_>,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let Across {
        start,
        end,
        text: inserted,
        formats,
    } = *across;
    if start.block == end.block {
        let replacing = Replacing {
            block: start.block,
            start: start.text_offset.get(),
            end: end.text_offset.get(),
            text: inserted,
            formats,
        };
        return plan_replace_text(run, &replacing, selection);
    }
    let place = |position: TextPosition| {
        run.blocks
            .iter()
            .position(|note_block| note_block.block.id() == position.block)
            .ok_or(Refusal::BlockNotLoaded)
    };
    let (start_place, end_place) = (place(start)?, place(end)?);
    let on_text = |position: TextPosition, place: usize| {
        run.blocks[place]
            .block
            .text()
            .is_char_boundary(position.text_offset.get())
    };
    if start_place > end_place || !on_text(start, start_place) || !on_text(end, end_place) {
        return Err(Refusal::OffTheText);
    }
    if inserted.contains(['\n', '\r', '\0']) {
        return Err(Refusal::TextNotAllowed);
    }
    let notes: Vec<NoteBlocks<'_>> = run.blocks[start_place..=end_place]
        .chunk_by(|one, other| one.note == other.note)
        .map(|group| NoteBlocks::around(run, group[0].block.id()))
        .collect::<Result<_, _>>()?;
    let at_end = NoteBlocks::around(run, end.block)?;
    let range = Range {
        start,
        end,
        inserted,
        formats,
    };
    if notes.len() == 1 {
        return within_note(&notes[0], at_end.index, &range, selection);
    }
    across_notes(&notes, &at_end, &range, selection)
}

struct Range<'a> {
    start: TextPosition,
    end: TextPosition,
    inserted: &'a str,
    formats: Formats,
}

fn within_note(
    note: &NoteBlocks<'_>,
    end_index: usize,
    range: &Range<'_>,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let start_block = note.block();
    let end_block = &note.blocks[end_index].block;
    let (kept, caret) = joined(
        start_block,
        (start_block, range.start.text_offset.get()),
        range,
        (end_block, range.end.text_offset.get()),
    );
    let mut edited = note.blocks.to_vec();
    edited[note.index].block = kept;
    edited.drain(note.index + 1..=end_index);
    note.finish(edited, selection, caret)
}

fn across_notes(
    notes: &[NoteBlocks<'_>],
    at_end: &NoteBlocks<'_>,
    range: &Range<'_>,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let (first, last) = (&notes[0], &notes[notes.len() - 1]);
    let end_index = at_end.index;
    let end_block = at_end.block();
    let start_whole = range.start.text_offset.get() == 0 && first.previous()?.is_none();
    let end_whole =
        range.end.text_offset.get() == end_block.text().len() && at_end.next()?.is_none();
    let caret_in_end_note = start_whole && !end_whole;
    let note_of = |note: &NoteBlocks<'_>| note.blocks[0].note;
    let mut caret = selection;
    let mut planned = Vec::with_capacity(notes.len());
    let mut removed = Vec::new();
    for (number, note) in notes.iter().enumerate() {
        let is_first = number == 0;
        let is_last = number == notes.len() - 1;
        let edited = if is_first && !caret_in_end_note {
            let (edited, after) = start_note_kept(note, range);
            caret = after;
            Some(edited)
        } else if is_last && (caret_in_end_note || !end_whole) {
            let (edited, after) = end_note_kept(note, end_index, range, caret_in_end_note);
            if caret_in_end_note {
                caret = after;
            }
            Some(edited)
        } else {
            None
        };
        if edited.is_none() {
            removed.push(note_of(note));
        }
        planned.push(note.finish(edited.unwrap_or_default(), selection, selection)?);
    }
    let put_notes = removed
        .iter()
        .map(|note| PutNote {
            note: *note,
            place: if caret_in_end_note {
                NotePlace::Before(note_of(last))
            } else {
                NotePlace::After(note_before(notes, *note))
            },
        })
        .collect();
    Ok(merged(planned, removed, put_notes, caret))
}

fn start_note_kept(note: &NoteBlocks<'_>, range: &Range<'_>) -> (Vec<NoteBlock>, Selection) {
    let start_block = note.block();
    let text_end = start_block.text().len();
    let (kept, caret) = joined(
        start_block,
        (start_block, range.start.text_offset.get()),
        range,
        (start_block, text_end),
    );
    let mut edited = note.blocks[..=note.index].to_vec();
    edited[note.index].block = kept;
    (edited, caret)
}

fn end_note_kept(
    note: &NoteBlocks<'_>,
    end_index: usize,
    range: &Range<'_>,
    takes_typed_text: bool,
) -> (Vec<NoteBlock>, Selection) {
    let end_block = &note.blocks[end_index].block;
    let untyped = Range {
        inserted: "",
        ..*range
    };
    let typed = if takes_typed_text { range } else { &untyped };
    let (kept, caret) = joined(
        end_block,
        (end_block, 0),
        typed,
        (end_block, range.end.text_offset.get()),
    );
    let mut edited = note.blocks[end_index..].to_vec();
    edited[0].block = kept;
    (edited, caret)
}

fn note_before(notes: &[NoteBlocks<'_>], note: NoteId) -> NoteId {
    let place = notes
        .iter()
        .position(|other| other.blocks[0].note == note)
        .expect("a removed note is among the notes the range crosses");
    notes[place - 1].blocks[0].note
}

fn merged(
    planned: Vec<PlannedEdit>,
    removed: Vec<NoteId>,
    put_notes: Vec<PutNote>,
    caret: Selection,
) -> PlannedEdit {
    let mut planned = planned.into_iter();
    let mut all = planned
        .next()
        .expect("a range across notes crosses at least two");
    for part in planned {
        all.patch.put.extend(part.patch.put);
        all.patch.remove.extend(part.patch.remove);
        all.inverse.put.extend(part.inverse.put);
        all.inverse.remove.extend(part.inverse.remove);
    }
    all.patch.remove_notes = removed;
    all.patch.selection = caret;
    all.inverse.put_notes = put_notes;
    all
}

fn joined(
    kept: &Block,
    (head_block, head_end): (&Block, usize),
    range: &Range<'_>,
    (tail_block, tail_start): (&Block, usize),
) -> (Block, Selection) {
    let head = &head_block.text()[..head_end];
    let tail = &tail_block.text()[tail_start..];
    let around = [head, tail].concat();
    let spans_around = spans_joined(
        &spans_before(head_block.spans(), head_end, head),
        head.len(),
        &spans_after(tail_block.spans(), tail_start, tail),
        &around,
    );
    let text = [head, range.inserted, tail].concat();
    let spans = spans_after_replacing(
        &spans_around,
        &Replacement {
            start: head.len(),
            end: head.len(),
            inserted_len: range.inserted.len(),
            formats: range.formats,
        },
        &text,
    );
    let caret = caret_in(kept.id(), &text, head.len() + range.inserted.len());
    let block = rebuilt(kept, |parts| {
        parts.text.clone_from(&text);
        parts.spans = spans;
    });
    (block, caret)
}
