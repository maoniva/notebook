use notebook_model::{Block, BlockId, BlockParts, Indent, Kind, NoteBlock, NoteId, OrderKey};

use crate::block_text::{FormattedText, TextMerge, merge_text};
use crate::plain_fields::merge_plain;

/// What merging a block gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockMerge {
    /// One block, under the block's id.
    Merged(NoteBlock),
    /// The text was edited on both sides where the edits overlap, so both versions are kept: the server's text in
    /// the block, and this device's in a new block that [`block_kept_beside`] places right after it.
    KeptBoth {
        /// The block: the server's text and spans, with the merged place, kind, checked and indent.
        server: NoteBlock,
        /// This device's version, in the merged note: its text, spans, kind, checked and indent.
        local: NoteBlock,
    },
}

/// Merges `local`, this device's copy of a block, and `remote`, the server's, three ways against `base`, the copy last
/// agreed.
///
/// The place, the note and the order key together, is a plain field, as are the kind, checked and indent. The text
/// merges as one edit from each side, the longest common start and end against the base, and keeps both versions
/// when the edits overlap, or when the places a smallest character diff of each side's change could lie overlap
/// (`docs/design/sync.md`, "A block's text"); the formats merge for each character and each format.
#[must_use]
pub fn merge_block(base: Option<&NoteBlock>, local: &NoteBlock, remote: &NoteBlock) -> BlockMerge {
    let place = merge_plain(
        base.map(place_of).as_ref(),
        &place_of(local),
        &place_of(remote),
    );
    let kind = merge_kind(
        base.map(|base| base.block.kind()),
        local.block.kind(),
        remote.block.kind(),
    );
    let indent = merge_plain(
        base.map(|base| base.block.indent()).as_ref(),
        &local.block.indent(),
        &remote.block.indent(),
    );
    let base_text = base.map_or_else(FormattedText::empty, formatted_text);
    let fields = Fields {
        id: remote.block.id(),
        place,
        kind,
        indent,
    };
    match merge_text(&base_text, &formatted_text(local), &formatted_text(remote)) {
        TextMerge::Merged(text) => BlockMerge::Merged(fields.block(&text)),
        TextMerge::Overlapping => BlockMerge::KeptBoth {
            local: NoteBlock {
                note: fields.place.0,
                block: local.block.clone(),
            },
            server: fields.block(&formatted_text(remote)),
        },
    }
}

/// The block that keeps this device's version beside the block, a [`BlockMerge::KeptBoth`]'s `local`, under the new
/// id `id`, right after the order key `after` and before `next`, the next key in the note.
#[must_use]
pub fn block_kept_beside(
    local: &NoteBlock,
    id: BlockId,
    after: &OrderKey,
    next: Option<&OrderKey>,
) -> NoteBlock {
    NoteBlock {
        note: local.note,
        block: with_order_key(&local.block, OrderKey::between(Some(after), next)).with_id(id),
    }
}

pub fn with_order_key(block: &Block, order_key: OrderKey) -> Block {
    let parts = BlockParts {
        order_key,
        ..block.clone().into_parts()
    };
    Block::new(parts).unwrap_or_else(|_| block.clone())
}

struct Fields {
    id: BlockId,
    place: (NoteId, OrderKey),
    kind: Kind,
    indent: Indent,
}

impl Fields {
    fn block(&self, text: &FormattedText) -> NoteBlock {
        let parts = BlockParts {
            id: self.id,
            order_key: self.place.1.clone(),
            kind: self.kind,
            indent: self.indent,
            text: text.text(),
            spans: text.spans(),
        };
        NoteBlock {
            note: self.place.0,
            block: Block::new(parts).unwrap_or_else(|problem| {
                unreachable!("merged text keeps every rule of a block's text: {problem}")
            }),
        }
    }
}

fn place_of(note_block: &NoteBlock) -> (NoteId, OrderKey) {
    (note_block.note, note_block.block.order_key().clone())
}

fn formatted_text(note_block: &NoteBlock) -> FormattedText {
    FormattedText::new(note_block.block.text(), note_block.block.spans())
}

const fn checked(kind: Kind) -> bool {
    matches!(kind, Kind::Checkbox { checked: true })
}

fn merge_kind(base: Option<Kind>, local: Kind, remote: Kind) -> Kind {
    let kind = merge_plain(
        base.map(Kind::unchecked).as_ref(),
        &local.unchecked(),
        &remote.unchecked(),
    );
    let checked = merge_plain(
        base.map(checked).as_ref(),
        &checked(local),
        &checked(remote),
    );
    match kind {
        Kind::Checkbox { .. } => Kind::Checkbox { checked },
        other => other,
    }
}
