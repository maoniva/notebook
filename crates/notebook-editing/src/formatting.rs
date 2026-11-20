use notebook_model::{Formats, Selection, TextPosition};

use crate::edit::{LoadedRun, Patch, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, rebuilt};
use crate::spans::{FormatChange, spans_with_format};

pub struct Formatting {
    pub start: TextPosition,
    pub end: TextPosition,
    pub format: Formats,
    pub on: bool,
}

impl Formatting {
    pub const fn new(start: TextPosition, end: TextPosition, format: Formats, on: bool) -> Self {
        Self {
            start,
            end,
            format,
            on,
        }
    }
}

pub fn plan_set_format(
    run: LoadedRun<'_>,
    formatting: &Formatting,
    selection: Selection,
) -> Result<PlannedEdit, Refusal> {
    let place = |position: TextPosition| {
        let place = run
            .blocks
            .iter()
            .position(|note_block| note_block.block.id() == position.block)
            .ok_or(Refusal::BlockNotLoaded)?;
        let text = run.blocks[place].block.text();
        if text.is_char_boundary(position.text_offset.get()) {
            Ok((place, position.text_offset.get()))
        } else {
            Err(Refusal::OffTheText)
        }
    };
    let (start, end) = {
        let (one, other) = (place(formatting.start)?, place(formatting.end)?);
        (one.min(other), one.max(other))
    };
    let notes: Vec<NoteBlocks<'_>> = run.blocks[start.0..=end.0]
        .chunk_by(|one, other| one.note == other.note)
        .map(|group| NoteBlocks::around(run, group[0].block.id()))
        .collect::<Result<_, _>>()?;
    let mut planned = PlannedEdit {
        patch: empty_patch(selection),
        inverse: empty_patch(selection),
    };
    for note in &notes {
        let mut edited = note.blocks.to_vec();
        for note_block in &mut edited {
            let Some(place) = run
                .blocks
                .iter()
                .position(|loaded| loaded.block.id() == note_block.block.id())
                .filter(|place| (start.0..=end.0).contains(place))
            else {
                continue;
            };
            let block = &note_block.block;
            let change = FormatChange {
                start: if place == start.0 { start.1 } else { 0 },
                end: if place == end.0 {
                    end.1
                } else {
                    block.text().len()
                },
                format: formatting.format,
                on: formatting.on,
            };
            let spans = spans_with_format(block.spans(), &change, block.text());
            note_block.block = rebuilt(block, |parts| parts.spans = spans);
        }
        let part = note.finish(edited, selection, selection)?;
        planned.patch.put.extend(part.patch.put);
        planned.inverse.put.extend(part.inverse.put);
    }
    Ok(planned)
}

const fn empty_patch(selection: Selection) -> Patch {
    Patch {
        put_notes: Vec::new(),
        put: Vec::new(),
        remove: Vec::new(),
        remove_notes: Vec::new(),
        selection,
    }
}
