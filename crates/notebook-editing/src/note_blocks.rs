use std::ops::Range;

use notebook_model::{Block, BlockId, Indent, Kind, NoteBlock, OrderKey, Selection};

use crate::edit::{LoadedRun, Patch, PlannedEdit, Refusal};

pub struct NoteBlocks<'a> {
    pub blocks: &'a [NoteBlock],
    pub index: usize,
    starts_note: bool,
    ends_note: bool,
}

impl<'a> NoteBlocks<'a> {
    pub fn around(run: LoadedRun<'a>, block: BlockId) -> Result<Self, Refusal> {
        let place = run
            .blocks
            .iter()
            .position(|note_block| note_block.block.id() == block)
            .ok_or(Refusal::BlockNotLoaded)?;
        let note = run.blocks[place].note;
        let first = run.blocks[..place]
            .iter()
            .rposition(|note_block| note_block.note != note)
            .map_or(0, |other| other + 1);
        let end = run.blocks[place..]
            .iter()
            .position(|note_block| note_block.note != note)
            .map_or(run.blocks.len(), |other| place + other);
        Ok(Self {
            blocks: &run.blocks[first..end],
            index: place - first,
            starts_note: first > 0 || run.reaches_start,
            ends_note: end < run.blocks.len() || run.reaches_end,
        })
    }

    pub const fn starts_note(&self) -> bool {
        self.starts_note
    }

    pub const fn ends_note(&self) -> bool {
        self.ends_note
    }

    pub const fn block(&self) -> &'a Block {
        &self.blocks[self.index].block
    }

    pub const fn previous(&self) -> Result<Option<&'a Block>, Refusal> {
        match self.index.checked_sub(1) {
            Some(before) => Ok(Some(&self.blocks[before].block)),
            None if self.starts_note => Ok(None),
            None => Err(Refusal::NeighbourNotLoaded),
        }
    }

    pub fn next(&self) -> Result<Option<&'a Block>, Refusal> {
        match self.blocks.get(self.index + 1) {
            Some(after) => Ok(Some(&after.block)),
            None if self.ends_note => Ok(None),
            None => Err(Refusal::NeighbourNotLoaded),
        }
    }

    pub fn key_before(&self) -> Result<Option<&'a OrderKey>, Refusal> {
        Ok(self.previous()?.map(Block::order_key))
    }

    pub fn key_after(&self) -> Result<Option<&'a OrderKey>, Refusal> {
        Ok(self.next()?.map(Block::order_key))
    }

    /// The place just after the block at `index` and its child blocks: every block after a list item in its note
    /// that is deeper than it, up to the first that is not. Any other block has none.
    pub fn child_blocks_end(&self, index: usize) -> Result<usize, Refusal> {
        let block = &self.blocks[index].block;
        if !is_list_item(block.kind()) {
            return Ok(index + 1);
        }
        match self.blocks[index + 1..]
            .iter()
            .position(|note_block| note_block.block.indent() <= block.indent())
        {
            Some(after) => Ok(index + 1 + after),
            None if self.ends_note => Ok(self.blocks.len()),
            None => Err(Refusal::NeighbourNotLoaded),
        }
    }

    pub fn keeping_list_item_rule(
        &self,
        mut edited: Vec<NoteBlock>,
    ) -> Result<Vec<NoteBlock>, Refusal> {
        let last_lowered = keep_list_item_rule(&mut edited, self.starts_note);
        if last_lowered && !self.ends_note {
            return Err(Refusal::NeighbourNotLoaded);
        }
        Ok(edited)
    }

    pub fn finish(
        &self,
        edited: Vec<NoteBlock>,
        before: Selection,
        after: Selection,
    ) -> Result<PlannedEdit, Refusal> {
        let edited = self.keeping_list_item_rule(edited)?;
        let is_in = |blocks: &[NoteBlock], id: BlockId| {
            blocks
                .iter()
                .find(|note_block| note_block.block.id() == id)
                .cloned()
        };
        let put: Vec<NoteBlock> = edited
            .iter()
            .filter(|new| is_in(self.blocks, new.block.id()).as_ref() != Some(*new))
            .cloned()
            .collect();
        let remove: Vec<BlockId> = self
            .blocks
            .iter()
            .map(|old| old.block.id())
            .filter(|old| is_in(&edited, *old).is_none())
            .collect();
        let restored: Vec<NoteBlock> = self
            .blocks
            .iter()
            .filter(|old| is_in(&edited, old.block.id()).as_ref() != Some(*old))
            .cloned()
            .collect();
        let added: Vec<BlockId> = edited
            .iter()
            .map(|new| new.block.id())
            .filter(|new| is_in(self.blocks, *new).is_none())
            .collect();
        Ok(PlannedEdit {
            patch: Patch {
                put_notes: Vec::new(),
                put,
                remove,
                remove_notes: Vec::new(),
                selection: after,
            },
            inverse: Patch {
                put_notes: Vec::new(),
                put: restored,
                remove: added,
                remove_notes: Vec::new(),
                selection: before,
            },
        })
    }
}

fn keep_list_item_rule(blocks: &mut [NoteBlock], starts_note: bool) -> bool {
    let mut last_lowered = false;
    for index in 0..blocks.len() {
        let deepest = match index.checked_sub(1) {
            Some(before) => blocks[before].block.indent().get() + 1,
            None if starts_note => 0,
            None => continue,
        };
        let block = &blocks[index].block;
        last_lowered = is_list_item(block.kind()) && block.indent().get() > deepest;
        if last_lowered {
            let indent = Indent::new(deepest).expect("an indent one deeper than another fits");
            blocks[index].block = rebuilt(block, |parts| parts.indent = indent);
        }
    }
    last_lowered
}

pub const fn is_list_item(kind: Kind) -> bool {
    matches!(kind, Kind::Bullet | Kind::Numbered | Kind::Checkbox { .. })
}

pub fn rebuilt(block: &Block, change: impl FnOnce(&mut notebook_model::BlockParts)) -> Block {
    let mut parts = block.clone().into_parts();
    change(&mut parts);
    Block::new(parts).expect("an edit keeps a block's text and spans in canonical form")
}

/// Plans an edit of every block from `first` to `last` across notes, note by note: `edit_note` gives a note's blocks
/// afterwards from its loaded blocks and the range of them the edit names, and each note keeps the list item rule.
/// The selection stays as it was.
pub fn plan_in_each_note(
    run: LoadedRun<'_>,
    (first, last): (BlockId, BlockId),
    selection: Selection,
    edit_note: impl Fn(&NoteBlocks<'_>, Range<usize>) -> Result<Vec<NoteBlock>, Refusal>,
) -> Result<PlannedEdit, Refusal> {
    let place = |block: BlockId| {
        run.blocks
            .iter()
            .position(|note_block| note_block.block.id() == block)
            .ok_or(Refusal::BlockNotLoaded)
    };
    let changed = place(first)?..=place(last)?;
    if changed.is_empty() {
        return Err(Refusal::OffTheText);
    }
    let mut planned = PlannedEdit {
        patch: unchanged(selection),
        inverse: unchanged(selection),
    };
    let mut place_in_run = *changed.start();
    while changed.contains(&place_in_run) {
        let note = NoteBlocks::around(run, run.blocks[place_in_run].block.id())?;
        let note_start = place_in_run - note.index;
        let note_end = note_start + note.blocks.len();
        let changed_in_note =
            (place_in_run - note_start)..((*changed.end() + 1).min(note_end) - note_start);
        let edited = edit_note(&note, changed_in_note)?;
        let in_note = note.finish(edited, selection, selection)?;
        planned.patch.put.extend(in_note.patch.put);
        planned.inverse.put.extend(in_note.inverse.put);
        place_in_run = note_end;
    }
    if planned.patch.put.is_empty() {
        return Err(Refusal::ChangesNothing);
    }
    Ok(planned)
}

const fn unchanged(selection: Selection) -> Patch {
    Patch {
        put_notes: Vec::new(),
        put: Vec::new(),
        remove: Vec::new(),
        remove_notes: Vec::new(),
        selection,
    }
}
