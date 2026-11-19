use notebook_model::{Block, Fragment, FragmentBlock, NoteBlock, Selection, TextPosition};

use crate::edit::{LoadedRun, Refusal};
use crate::spans::{spans_after, spans_before};

/// The fragment `selection` covers in the loaded blocks of `run`: the selected part of the first and the last
/// block it touches and every block between, each with its kind, indent and formats, whatever note it is in.
///
/// # Errors
///
/// Returns [`Refusal::NothingSelected`] for a caret, [`Refusal::BlockNotLoaded`] when an end of the selection is not
/// in a loaded block, and [`Refusal::OffTheText`] when an end is not on its block's text.
pub fn lift_fragment(run: LoadedRun<'_>, selection: Selection) -> Result<Fragment, Refusal> {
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
            let from = if number == 0 { start.1.offset.get() } else { 0 };
            let to = if number == last {
                end.1.offset.get()
            } else {
                block.text().len()
            };
            part_of(block, from, to)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Fragment::new(lifted).map_err(|_| Refusal::NothingSelected)
}

type Place = (usize, TextPosition);

pub fn in_notebook_order(
    blocks: &[NoteBlock],
    selection: Selection,
) -> Result<(Place, Place), Refusal> {
    let place = |position: TextPosition| {
        blocks
            .iter()
            .position(|note_block| note_block.block.id() == position.block)
            .map(|place| (place, position))
            .ok_or(Refusal::BlockNotLoaded)
    };
    let (anchor, head) = (place(selection.anchor)?, place(selection.head)?);
    let order = |(place, position): Place| (place, position.offset);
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
    Ok(FragmentBlock::new(block.kind(), block.indent(), part.to_owned(), spans)
        .expect("part of a block keeps its text and spans in canonical form"))
}
