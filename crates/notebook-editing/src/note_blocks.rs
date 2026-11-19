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

    pub fn finish(
        &self,
        mut edited: Vec<NoteBlock>,
        before: Selection,
        after: Selection,
    ) -> Result<PlannedEdit, Refusal> {
        let last_lowered = keep_list_item_rule(&mut edited, self.starts_note);
        if last_lowered && !self.ends_note {
            return Err(Refusal::NeighbourNotLoaded);
        }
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
