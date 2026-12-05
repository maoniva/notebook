use notebook_model::{
    Block, BlockId, BlockParts, Formats, Kind, NoteBlock, OrderKey, Selection, TextOffset,
    TextPosition,
};

use crate::across::{Across, plan_replace_across};
use crate::adding_notes::plan_note_edit;
use crate::edit::{Edit, LoadedRun, PlannedEdit, Refusal};
use crate::formatting::{Formatting, plan_set_format};
use crate::fragments::plan_put_fragment;
use crate::indents::plan_indents;
use crate::kinds::{checked_given, kind_given, plan_kinds};
use crate::list_items::plan_list_item_move;
use crate::moving::plan_block_moves;
use crate::note_blocks::{NoteBlocks, rebuilt};
use crate::spans::{Replacement, spans_after, spans_after_replacing, spans_before, spans_joined};

/// Plans `edit` on the loaded blocks of `run`, with `selection` the selection before it, into the patch that makes
/// it and the patch that reverses it.
///
/// # Errors
///
/// Returns why the edit cannot be planned: a block it names or needs is not loaded, it joins the first block of a
/// note, a text offset is not on its block's text, the text it puts in holds a line break or a NUL character, or it
/// changes nothing.
pub fn plan_edit(
    edit: &Edit,
    run: LoadedRun<'_>,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    match edit {
        Edit::ReplaceText {
            block,
            start,
            end,
            text,
            formats,
        } => {
            let replacing = Replacing {
                block: *block,
                start: start.get(),
                end: end.get(),
                text,
                formats: *formats,
            };
            plan_replace_text(run, &replacing, selection)
        }
        Edit::ReplaceAcross {
            start,
            end,
            text,
            formats,
        } => plan_replace_across(
            run,
            &Across {
                start: *start,
                end: *end,
                text,
                formats: *formats,
            },
            selection,
        ),
        Edit::SetFormat {
            start,
            end,
            format,
            on,
        } => plan_set_format(run, &Formatting::new(*start, *end, *format, *on), selection),
        Edit::SplitBlock { at, new_block } => plan_split(run, *at, *new_block, selection),
        Edit::JoinBlock { block } => plan_join(run, *block, selection),
        Edit::SetKind { first, last, kind } => {
            plan_kinds(run, (*first, *last), selection, kind_given(*kind))
        }
        Edit::SetChecked {
            first,
            last,
            checked,
        } => plan_kinds(run, (*first, *last), selection, checked_given(*checked)),
        Edit::ChangeIndent { first, last, step } => {
            plan_indents(run, (*first, *last), selection, *step)
        }
        Edit::PutFragment(putting) => plan_put_fragment(run, putting, selection),
        Edit::MoveBlocks {
            first,
            last,
            direction,
        } => plan_block_moves(run, (*first, *last), selection, *direction),
        Edit::MoveListItem { .. } => plan_list_item_move(run, edit, selection),
        Edit::AddNote { .. } | Edit::RemoveNote { .. } => plan_note_edit(run, edit, selection),
    }
}

pub struct Replacing<'a> {
    pub block: BlockId,
    pub start: usize,
    pub end: usize,
    pub text: &'a str,
    pub formats: Formats,
}

pub fn plan_replace_text(
    run: LoadedRun<'_>,
    replacing: &Replacing<'_>,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let Replacing {
        block,
        text: inserted,
        formats,
        ..
    } = *replacing;
    let note = NoteBlocks::around(run, block)?;
    let changed = block_with_text_replaced(
        note.block(),
        replacing.start..replacing.end,
        inserted,
        formats,
    )?;
    let caret = caret_in(block, changed.text(), replacing.start + inserted.len());
    let planned = note.finish(&replaced(&note, changed), selection, caret);
    if planned.patch.put.is_empty() && caret == selection {
        return Err(Refusal::ChangesNothing);
    }
    Ok(planned)
}

/// `block` with `replaced` of its text replaced by `inserted` in `formats`, as [`Edit::ReplaceText`] leaves it.
///
/// # Errors
///
/// Returns why it cannot: the range is not on the block's text, or `inserted` holds a line break or a NUL character.
pub fn block_with_text_replaced(
    block: &Block,
    replaced: std::ops::Range<usize>,
    inserted: &str,
    formats: Formats,
) -> Result<Block, Refusal> {
    let text = block.text();
    let on_text = |byte: usize| text.is_char_boundary(byte);
    if replaced.start > replaced.end || !on_text(replaced.start) || !on_text(replaced.end) {
        return Err(Refusal::OffTheText);
    }
    if Block::text_problem(inserted).is_some() {
        return Err(Refusal::TextNotAllowed);
    }
    let new_text = [&text[..replaced.start], inserted, &text[replaced.end..]].concat();
    let spans = spans_after_replacing(
        block.spans(),
        &Replacement {
            start: replaced.start,
            end: replaced.end,
            inserted_len: inserted.len(),
            formats,
        },
        &new_text,
    );
    Ok(rebuilt(block, |parts| {
        parts.text = new_text;
        parts.spans = spans;
    }))
}

fn plan_split(
    run: LoadedRun<'_>,
    at: TextPosition,
    new_block: BlockId,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let note = NoteBlocks::around(run, at.block)?;
    let old = note.block();
    let text = old.text();
    let split_at = at.text_offset.get();
    if !text.is_char_boundary(split_at) {
        return Err(Refusal::OffTheText);
    }
    if text.is_empty() && old.kind().is_list_item() {
        let body = rebuilt(old, |parts| parts.kind = Kind::Body);
        return Ok(note.finish(&replaced(&note, body), selection, Selection::caret(at)));
    }
    let new_kind = kind_after_split(old.kind());
    let mut edited = note.blocks.to_vec();
    let new_parts = |order_key: OrderKey, text: &str, spans| BlockParts {
        id: new_block,
        order_key,
        kind: new_kind,
        indent: old.indent(),
        text: text.to_owned(),
        spans,
    };
    if split_at == 0 && !text.is_empty() {
        let order_key = OrderKey::between(note.key_before()?, Some(old.order_key()));
        let empty = built(new_parts(order_key, "", Vec::new()));
        edited.insert(
            note.index,
            NoteBlock {
                note: note.blocks[note.index].note,
                block: empty,
            },
        );
        return Ok(note.finish(&edited, selection, Selection::caret(at)));
    }
    let order_key = OrderKey::between(Some(old.order_key()), note.key_after()?);
    let (head_text, tail_text) = text.split_at(split_at);
    let head = rebuilt(old, |parts| {
        head_text.clone_into(&mut parts.text);
        parts.spans = spans_before(old.spans(), split_at, head_text);
    });
    let tail = built(new_parts(
        order_key,
        tail_text,
        spans_after(old.spans(), split_at, tail_text),
    ));
    edited[note.index].block = head;
    edited.insert(
        note.index + 1,
        NoteBlock {
            note: note.blocks[note.index].note,
            block: tail,
        },
    );
    Ok(note.finish(&edited, selection, caret_in(new_block, "", 0)))
}

fn plan_join(
    run: LoadedRun<'_>,
    block: BlockId,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let note = NoteBlocks::around(run, block)?;
    let joined = note.block();
    let before = note.previous()?.ok_or(Refusal::FirstBlockOfNote)?;
    let mut edited = note.blocks.to_vec();
    if before.text().is_empty() {
        edited.remove(note.index - 1);
        return Ok(note.finish(&edited, selection, caret_in(block, "", 0)));
    }
    let text = [before.text(), joined.text()].concat();
    let spans = spans_joined(before.spans(), before.text().len(), joined.spans(), &text);
    let caret = caret_in(before.id(), &text, before.text().len());
    edited[note.index - 1].block = rebuilt(before, |parts| {
        parts.text.clone_from(&text);
        parts.spans = spans;
    });
    edited.remove(note.index);
    Ok(note.finish(&edited, selection, caret))
}

const fn kind_after_split(kind: Kind) -> Kind {
    match kind {
        Kind::Checkbox { .. } => Kind::Checkbox { checked: false },
        Kind::Bullet | Kind::Numbered => kind,
        Kind::Body | Kind::LargeHeading | Kind::SmallHeading => Kind::Body,
    }
}

fn replaced(note: &NoteBlocks<'_>, changed: Block) -> Vec<NoteBlock> {
    let mut edited = note.blocks.to_vec();
    edited[note.index].block = changed;
    edited
}

fn built(parts: BlockParts) -> Block {
    Block::new(parts).expect("a split keeps a block's text and spans in canonical form")
}

pub fn caret_in(block: BlockId, text: &str, byte: usize) -> Selection {
    let offset = if byte == 0 {
        TextOffset::START
    } else {
        TextOffset::new(text, byte).expect("an edit puts the caret on a character boundary")
    };
    Selection::caret(TextPosition::new(block, offset))
}
