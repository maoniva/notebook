use std::collections::HashMap;

use notebook_model::{
    Block, BlockId, BlockParts, Formats, Fragment, FragmentBlock, FragmentError, ListNumbering,
    NoteBlock, OrderKey, Span, TextPosition, TextSelection,
};

use crate::across::{Across, plan_replace_across};
use crate::applying::apply_patch;
use crate::copied_note_dates::{CopiedNoteDate, lines_under_note_dates};
use crate::edit::{FragmentPut, LoadedRun, Patch, PlannedEdit, Refusal};
use crate::markdown::{MarkdownBlock, markdown_of};
use crate::markdown_text::markdown_text;
use crate::note_blocks::{NoteBlocks, rebuilt};
use crate::plain_text::plain_text_lines;
use crate::plan::caret_in;
use crate::spans::{spans_after, spans_before, spans_joined};

/// The fragment `selection` covers in the loaded blocks of `run`.
///
/// It holds the selected part of the first and the last block the selection touches and every block between, each
/// with its kind, indent and formats, whatever note it is in.
///
/// # Errors
///
/// Returns [`Refusal::NothingSelected`] for a caret, [`Refusal::BlockNotLoaded`] when an end of the selection is not
/// in a loaded block, and [`Refusal::OffTheText`] when an end is not on its block's text.
pub fn lift_fragment(run: LoadedRun<'_>, selection: TextSelection) -> Result<Fragment, Refusal> {
    lift_from_place(run, selection).map(|(_, fragment)| fragment)
}

/// The fragment `selection` covers in the loaded blocks of `run`, as [`lift_fragment`] gives it, and the plain text
/// written beside it for other apps.
///
/// The plain text of part of one block is its text alone, so copying part of a block gives just that text. More blocks
/// are one line for each block, with a line break between each two: a tab for each step of the block's indent, then for
/// a list item its head, `• ` for a bullet, `- ` for a dash, its number and `. ` for a numbered item, and `[ ] ` or
/// `[x] ` for a checkbox list item, unchecked or checked, then its text. Headings and body text have no head, and
/// formats are not written.
///
/// Each of `note_dates` is a line of its own above the first line of its note.
///
/// A numbered item's number is the one drawn beside it, counted on from `numbering_before_run`, the list numbering in
/// force before the first block of `run`.
///
/// # Errors
///
/// Returns what [`lift_fragment`] does for the same selection.
pub fn lift_fragment_with_plain_text(
    run: LoadedRun<'_>,
    selection: TextSelection,
    note_dates: &[CopiedNoteDate],
    numbering_before_run: ListNumbering,
) -> Result<(Fragment, String), Refusal> {
    let (first_place, fragment) = lift_from_place(run, selection)?;
    let list_numbers = numbering_before_run
        .numbers_of(run.blocks)
        .skip(first_place);
    let lines = plain_text_lines(&fragment, list_numbers);
    let plain_text =
        lines_under_note_dates(lines, &run.blocks[first_place..], note_dates).join("\n");
    Ok((fragment, plain_text))
}

/// What `selection` covers in the loaded blocks of `run`, written as Markdown.
///
/// A large heading starts with `#` and a small one with `##`. A bullet and a dash start with `-`, a numbered item with
/// its number and `.`, and a checkbox list item with `- [ ]` or `- [x]`. A section break is `***`, and `---` stands
/// between two notes. List items follow each other line by line, and a blank line stands before and after every other
/// block, and before an empty list item right under its parent block, which would otherwise underline that block's
/// text as a heading. A block right under an empty list item follows it with no blank line, which would put it outside
/// the list. A block under a list item starts where that item's text does, which is what nests it. Spaces at a block's
/// ends and blank body blocks, which Markdown does not read, are left out, and so is a note with nothing else
/// selected.
///
/// Bold is `**`, italic `*`, strikethrough `~~`, highlight `==` and underline `<u>`. A format leaves out the spaces at
/// its ends, and formats that overlap are closed and opened again so that each lies inside the other. Where a Markdown
/// reader would not read a mark, as in the middle of a word beside punctuation, the format is written with the tag
/// `<b>`, `<i>`, `<s>` or `<mark>` instead. Characters of the text that Markdown would read as marks have a `\` before
/// them.
///
/// Each of `note_dates` is a paragraph of its own above its note's first block.
///
/// Part of one block is its text and formats alone, without what its kind starts with. A numbered item's number is the
/// one drawn beside it, as in [`lift_fragment_with_plain_text`].
///
/// # Errors
///
/// Returns what [`lift_fragment`] does for the same selection.
pub fn lift_markdown(
    run: LoadedRun<'_>,
    selection: TextSelection,
    note_dates: &[CopiedNoteDate],
    numbering_before_run: ListNumbering,
) -> Result<String, Refusal> {
    let (first_place, fragment) = lift_from_place(run, selection)?;
    if let [only] = fragment.blocks()
        && only.text() != run.blocks[first_place].block.text()
    {
        let above = note_dates.iter().map(CopiedNoteDate::markdown);
        return Ok(above
            .chain([markdown_text(only)])
            .collect::<Vec<_>>()
            .join("\n\n"));
    }
    let list_numbers = numbering_before_run.numbers_of(run.blocks);
    let lifted = run.blocks.iter().zip(list_numbers).skip(first_place);
    let blocks = fragment
        .blocks()
        .iter()
        .zip(lifted)
        .map(|(block, (note_block, list_number))| MarkdownBlock {
            note: note_block.note,
            list_number,
            block,
            is_section_break: note_block.block.is_section_break()
                && block.text() == note_block.block.text(),
        });
    Ok(markdown_of(blocks, note_dates))
}

fn lift_from_place(
    run: LoadedRun<'_>,
    selection: TextSelection,
) -> Result<(usize, Fragment), Refusal> {
    if selection.is_caret() {
        return Err(Refusal::NothingSelected);
    }
    let (start, end) = in_notebook_order(run.blocks, selection)?;
    let covered = &run.blocks[start.0..=end.0];
    let last = covered.len() - 1;
    let lifted = covered
        .iter()
        .enumerate()
        .map(|(number, note_block)| {
            let block = &note_block.block;
            let from = if number == 0 {
                start.1.text_offset.get()
            } else {
                0
            };
            let to = if number == last {
                end.1.text_offset.get()
            } else {
                block.text().len()
            };
            part_of(block, from, to)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Fragment::new(lifted)
        .map(|fragment| (start.0, fragment))
        .map_err(|FragmentError::NoBlocks| Refusal::NothingSelected)
}

/// The ends of `selection` in notebook order: the one that comes first in the loaded blocks of `run`, then the
/// other.
///
/// # Errors
///
/// Returns [`Refusal::BlockNotLoaded`] when an end of the selection is not in a loaded block.
pub fn selection_in_order(
    run: LoadedRun<'_>,
    selection: TextSelection,
) -> Result<(TextPosition, TextPosition), Refusal> {
    let (start, end) = in_notebook_order(run.blocks, selection)?;
    Ok((start.1, end.1))
}

type Place = (usize, TextPosition);

fn in_notebook_order(
    blocks: &[NoteBlock],
    selection: TextSelection,
) -> Result<(Place, Place), Refusal> {
    let place = |position: TextPosition| {
        NoteBlock::place_in(blocks, position.block)
            .map(|place| (place, position))
            .ok_or(Refusal::BlockNotLoaded)
    };
    let (anchor, head) = (place(selection.anchor)?, place(selection.head)?);
    let order = |(place, position): Place| (place, position.text_offset);
    Ok(if order(anchor) <= order(head) {
        (anchor, head)
    } else {
        (head, anchor)
    })
}

fn part_of(block: &Block, from: usize, to: usize) -> Result<FragmentBlock, Refusal> {
    let text = block.text();
    if from > to || !text.is_char_boundary(from) || !text.is_char_boundary(to) {
        return Err(Refusal::OffTheText);
    }
    let after_from = spans_after(block.spans(), from, &text[from..]);
    let part = &text[from..to];
    let spans = spans_before(&after_from, to - from, part);
    Ok(
        FragmentBlock::new(block.kind(), block.indent(), part.to_owned(), spans)
            .expect("part of a block keeps its text and spans in canonical form"),
    )
}

pub fn plan_put_fragment(
    run: LoadedRun<'_>,
    putting: &FragmentPut,
    selection: TextSelection,
) -> Result<PlannedEdit, Refusal> {
    if putting.new_blocks.len() + 1 != putting.fragment.blocks().len() {
        return Err(Refusal::NewIdsMissing);
    }
    let deletion = if putting.start == putting.end {
        None
    } else {
        let across = Across {
            start: putting.start,
            end: putting.end,
            text: "",
            formats: Formats::NONE,
        };
        Some(plan_replace_across(run, &across, selection)?)
    };
    let (deleted, caret) = deletion.as_ref().map_or_else(
        || (run.blocks.to_vec(), putting.start),
        |deletion| {
            let mut deleted = run.blocks.to_vec();
            apply_patch(&mut deleted, &deletion.patch);
            (deleted, deletion.patch.selection.head)
        },
    );
    let deleted_run = LoadedRun {
        blocks: &deleted,
        ..run
    };
    let (after, caret_after) = put_at_caret(deleted_run, caret, putting)?;
    let mut planned = differences(run.blocks, &after, selection, caret_after);
    if planned.patch.put.is_empty() && planned.patch.remove.is_empty() {
        return Err(Refusal::ChangesNothing);
    }
    if let Some(deletion) = deletion {
        planned.patch.remove_notes = deletion.patch.remove_notes;
        planned.inverse.put_notes = deletion.inverse.put_notes;
    }
    Ok(planned)
}

fn put_at_caret(
    run: LoadedRun<'_>,
    caret: TextPosition,
    putting: &FragmentPut,
) -> Result<(Vec<NoteBlock>, TextSelection), Refusal> {
    let note = NoteBlocks::around(run, caret.block)?;
    let block = note.block();
    let at = caret.text_offset.get();
    if !block.text().is_char_boundary(at) {
        return Err(Refusal::OffTheText);
    }
    let pieces = putting.fragment.blocks();
    let mut edited = note.blocks.to_vec();
    let caret_after = if let [only] = pieces {
        let (text, spans) = around(block, at, only.text(), only.spans());
        let caret_after = caret_in(block.id(), &text, at + only.text().len());
        edited[note.index].block = rebuilt(block, |parts| {
            parts.text = text;
            parts.spans = spans;
        });
        caret_after
    } else {
        let made = split_around(&note, at, pieces, &putting.new_blocks)?;
        edited.splice(note.index..=note.index, made.blocks);
        made.caret
    };
    let note_start = NoteBlock::place_in(run.blocks, note.blocks[0].block.id())
        .expect("a note's blocks are in the run");
    let mut after = run.blocks.to_vec();
    after.splice(note_start..note_start + note.blocks.len(), edited);
    Ok((after, caret_after))
}

fn around(
    block: &Block,
    at: usize,
    inserted: &str,
    inserted_spans: &[Span],
) -> (String, Vec<Span>) {
    let text = block.text();
    let (head, tail) = text.split_at(at);
    let joined_head = [head, inserted].concat();
    let head_spans = spans_joined(
        &spans_before(block.spans(), at, head),
        head.len(),
        inserted_spans,
        &joined_head,
    );
    let joined = [joined_head.as_str(), tail].concat();
    let spans = spans_joined(
        &head_spans,
        joined_head.len(),
        &spans_after(block.spans(), at, tail),
        &joined,
    );
    (joined, spans)
}

struct Made {
    blocks: Vec<NoteBlock>,
    caret: TextSelection,
}

fn split_around(
    note: &NoteBlocks<'_>,
    at: usize,
    pieces: &[FragmentBlock],
    new_blocks: &[BlockId],
) -> Result<Made, Refusal> {
    let block = note.block();
    let note_id = note.blocks[note.index].note;
    let (head, tail) = block.text().split_at(at);
    let first = &pieces[0];
    let last = &pieces[pieces.len() - 1];
    let first_text = [head, first.text()].concat();
    let first_spans = spans_joined(
        &spans_before(block.spans(), at, head),
        head.len(),
        first.spans(),
        &first_text,
    );
    let takes_first_kind = head.is_empty();
    let mut made = vec![NoteBlock {
        note: note_id,
        block: rebuilt(block, |parts| {
            parts.text = first_text;
            parts.spans = first_spans;
            if takes_first_kind {
                parts.kind = first.kind();
                parts.indent = first.indent();
            }
        }),
    }];
    let keys = keys_between(Some(block.order_key()), note.key_after()?, new_blocks.len());
    let later = &pieces[1..];
    let last_number = later.len() - 1;
    for (number, ((piece, id), order_key)) in later.iter().zip(new_blocks).zip(keys).enumerate() {
        let (text, spans) = if number == last_number {
            let text = [piece.text(), tail].concat();
            let tail_spans = spans_after(block.spans(), at, tail);
            let spans = spans_joined(piece.spans(), piece.text().len(), &tail_spans, &text);
            (text, spans)
        } else {
            (piece.text().to_owned(), piece.spans().to_vec())
        };
        let parts = BlockParts {
            id: *id,
            order_key,
            kind: piece.kind(),
            indent: piece.indent(),
            text,
            spans,
            sources: Vec::new(),
            annotations: Vec::new(),
        };
        made.push(NoteBlock {
            note: note_id,
            block: Block::new(parts)
                .expect("a fragment block with text after it is in canonical form"),
        });
    }
    let last_id = new_blocks[new_blocks.len() - 1];
    let last_text = &made[made.len() - 1].block;
    Ok(Made {
        caret: caret_in(last_id, last_text.text(), last.text().len()),
        blocks: made,
    })
}

fn keys_between(low: Option<&OrderKey>, high: Option<&OrderKey>, count: usize) -> Vec<OrderKey> {
    if count == 0 {
        return Vec::new();
    }
    let before_middle = count / 2;
    let middle = OrderKey::between(low, high);
    let mut keys = keys_between(low, Some(&middle), before_middle);
    let after = keys_between(Some(&middle), high, count - before_middle - 1);
    keys.push(middle);
    keys.extend(after);
    keys
}

fn differences(
    before: &[NoteBlock],
    after: &[NoteBlock],
    selection: TextSelection,
    selection_after: TextSelection,
) -> PlannedEdit {
    let by_id = |blocks: &[NoteBlock]| -> HashMap<BlockId, NoteBlock> {
        blocks
            .iter()
            .map(|note_block| (note_block.block.id(), note_block.clone()))
            .collect()
    };
    let (before_by_id, after_by_id) = (by_id(before), by_id(after));
    let changed = |blocks: &[NoteBlock], other: &HashMap<BlockId, NoteBlock>| -> Vec<NoteBlock> {
        blocks
            .iter()
            .filter(|note_block| other.get(&note_block.block.id()) != Some(*note_block))
            .cloned()
            .collect()
    };
    let gone = |blocks: &[NoteBlock], other: &HashMap<BlockId, NoteBlock>| -> Vec<BlockId> {
        blocks
            .iter()
            .map(|note_block| note_block.block.id())
            .filter(|id| !other.contains_key(id))
            .collect()
    };
    PlannedEdit {
        patch: Patch {
            put_notes: Vec::new(),
            put: changed(after, &before_by_id),
            remove: gone(before, &after_by_id),
            remove_notes: Vec::new(),
            selection: selection_after,
        },
        inverse: Patch {
            put_notes: Vec::new(),
            put: changed(before, &after_by_id),
            remove: gone(after, &before_by_id),
            remove_notes: Vec::new(),
            selection,
        },
    }
}
