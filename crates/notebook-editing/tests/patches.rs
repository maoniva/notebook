use std::collections::HashSet;

use notebook_editing::apply_patch;
use notebook_editing::{
    Edit, FragmentPut, IndentStep, Landing, LoadedRun, MoveDirection, lift_fragment, plan_edit,
};
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Fragment, FragmentBlock, Id, Indent, Kind, NoteBlock,
    NoteId, OrderKey, Span, TextOffset, TextPosition, TextSelection, Time,
};
use proptest::prelude::*;

const KINDS: [Kind; 7] = [
    Kind::Body,
    Kind::LargeHeading,
    Kind::SmallHeading,
    Kind::Bullet,
    Kind::Numbered,
    Kind::Checkbox { checked: false },
    Kind::Checkbox { checked: true },
];

const CHARACTERS: [&str; 6] = ["a", "b", " ", "é", "😀", "x"];

const FORMATS: [Formats; 4] = [
    Formats::NONE,
    Formats::BOLD,
    Formats::ITALIC,
    Formats::HIGHLIGHT,
];

fn id(time: i64, number: usize) -> Id {
    let byte = u8::try_from(number).expect("fewer than 256 generated things");
    Id::new(Time::from_unix_millis(time), [byte; 10])
}

#[derive(Clone, Debug)]
pub struct GeneratedBlock {
    kind: usize,
    depth: u8,
    characters: Vec<(usize, usize)>,
}

impl GeneratedBlock {
    /// A body block at no indent holding these characters, each an index into the generated characters with its
    /// formats, as a recorded failure names it.
    pub const fn with_characters(characters: Vec<(usize, usize)>) -> Self {
        Self {
            kind: 0,
            depth: 0,
            characters,
        }
    }
}

pub fn generated_block() -> impl Strategy<Value = GeneratedBlock> {
    (
        0..KINDS.len(),
        0..=Indent::DEEPEST,
        prop::collection::vec((0..CHARACTERS.len(), 0..FORMATS.len()), 0..6),
    )
        .prop_map(|(kind, depth, characters)| GeneratedBlock {
            kind,
            depth,
            characters,
        })
}

fn built_block(generated: &GeneratedBlock, number: usize) -> Block {
    let kind = KINDS[generated.kind];
    let depth = generated.depth;
    let mut text = String::new();
    let mut runs: Vec<(usize, usize, Formats)> = Vec::new();
    for &(character, formats) in &generated.characters {
        let start = text.len();
        text.push_str(CHARACTERS[character]);
        match runs.last_mut() {
            Some(run) if run.2 == FORMATS[formats] => run.1 = text.len(),
            _ => runs.push((start, text.len(), FORMATS[formats])),
        }
    }
    let spans = runs
        .into_iter()
        .filter(|run| !run.2.is_none())
        .map(|(start, end, formats)| Span {
            start: TextOffset::new(&text, start).expect("a character boundary"),
            end: TextOffset::new(&text, end).expect("a character boundary"),
            formats,
        })
        .collect();
    let key_byte = u8::try_from(0x10 * (number % 15 + 1)).expect("a byte");
    Block::new(BlockParts {
        id: BlockId::new(id(1_700_000_000_000, number)),
        order_key: OrderKey::from_bytes(vec![key_byte]).expect("an order key"),
        kind,
        indent: Indent::new(depth).expect("an indent"),
        text,
        spans,
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("a generated block in canonical form")
}

pub fn notebook_blocks(notes: &[Vec<GeneratedBlock>]) -> Vec<NoteBlock> {
    let mut blocks = Vec::new();
    for (note_number, note_blocks) in notes.iter().enumerate() {
        let note = NoteId::new(id(1_600_000_000_000, note_number));
        for generated in note_blocks {
            let block = built_block(generated, blocks.len());
            blocks.push(NoteBlock { note, block });
        }
    }
    blocks
}

#[derive(Clone, Debug)]
pub struct GeneratedEdit {
    pub which: usize,
    block: usize,
    end_block: usize,
    end: usize,
    start: usize,
    length: usize,
    text: Vec<usize>,
    formats: usize,
    kind: usize,
}

impl GeneratedEdit {
    /// The edit `which` at `block` and `start`, with every other number 0, as a recorded failure from before the
    /// edits reached a second block names it.
    pub const fn at(which: usize, block: usize, start: usize) -> Self {
        Self {
            which,
            block,
            end_block: 0,
            end: 0,
            start,
            length: 0,
            text: Vec::new(),
            formats: 0,
            kind: 0,
        }
    }
}

pub fn generated_edit() -> impl Strategy<Value = GeneratedEdit> {
    (
        (0..12_usize, 0..20_usize, 0..20_usize, 0..30_usize),
        0..30_usize,
        0..30_usize,
        prop::collection::vec(0..=CHARACTERS.len(), 0..4),
        0..FORMATS.len(),
        0..KINDS.len(),
    )
        .prop_map(
            |((which, block, end_block, end), start, length, text, formats, kind)| GeneratedEdit {
                which,
                block,
                end_block,
                end,
                start,
                length,
                text,
                formats,
                kind,
            },
        )
}

fn boundary_at_or_before(text: &str, byte: usize) -> TextOffset {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    TextOffset::new(text, byte).expect("a character boundary")
}

pub fn edit_on(
    blocks: &[NoteBlock],
    generated: &GeneratedEdit,
    new_block: usize,
) -> (Edit, TextSelection) {
    if blocks.is_empty() || generated.which == 10 {
        return note_added(blocks, new_block);
    }
    if generated.which == 11 {
        return note_removed(blocks, generated);
    }
    if generated.which == 4 {
        return replaced_across(blocks, generated);
    }
    if generated.which == 5 {
        return formatted_across(blocks, generated);
    }
    if generated.which == 6 {
        return indented(blocks, generated);
    }
    if generated.which == 7 {
        return moved(blocks, generated);
    }
    if generated.which == 8 {
        return fragment_put(blocks, generated, new_block);
    }
    if generated.which == 9 {
        return dropped(blocks, generated);
    }
    let block = &blocks[generated.block % blocks.len()].block;
    let text = block.text();
    let start = boundary_at_or_before(text, generated.start % (text.len() + 1));
    let end = boundary_at_or_before(text, start.get() + generated.length % 4);
    let selection = TextSelection::caret(TextPosition::new(block.id(), start));
    let edit = match generated.which {
        0 => Edit::ReplaceText {
            block: block.id(),
            start,
            end,
            text: generated
                .text
                .iter()
                .map(|&character| CHARACTERS.get(character).copied().unwrap_or("\n"))
                .collect(),
            formats: FORMATS[generated.formats],
        },
        1 => Edit::SplitBlock {
            at: selection.head,
            new_block: BlockId::new(id(1_800_000_000_000, new_block)),
        },
        2 => Edit::JoinBlock { block: block.id() },
        3 => Edit::SetKind {
            first: block.id(),
            last: last_block(blocks, generated),
            kind: KINDS[generated.kind],
        },
        _ => Edit::SetChecked {
            first: block.id(),
            last: last_block(blocks, generated),
            checked: generated.kind.is_multiple_of(2),
        },
    };
    (edit, selection)
}

fn note_added(blocks: &[NoteBlock], new_block: usize) -> (Edit, TextSelection) {
    let edit = Edit::AddNote {
        note: NoteId::new(id(1_650_000_000_000, new_block)),
        block: BlockId::new(id(1_800_000_000_000, new_block)),
    };
    let selected = blocks.first().map_or_else(
        || BlockId::new(id(1_700_000_000_000, 0)),
        |note_block| note_block.block.id(),
    );
    (edit, TextSelection::caret(split_position(selected)))
}

fn note_removed(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let note = blocks[generated.block % blocks.len()].note;
    let selected = blocks
        .iter()
        .find(|note_block| note_block.note != note)
        .unwrap_or(&blocks[0]);
    let edit = Edit::RemoveNote { note };
    (
        edit,
        TextSelection::caret(split_position(selected.block.id())),
    )
}

const fn last_block(blocks: &[NoteBlock], generated: &GeneratedEdit) -> BlockId {
    let first = generated.block % blocks.len();
    blocks[first + generated.end_block % (blocks.len() - first)]
        .block
        .id()
}

fn indented(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let (_, selection) = replaced_across(blocks, generated);
    let edit = Edit::ChangeIndent {
        first: selection.head.block,
        last: selection.anchor.block,
        step: if generated.length.is_multiple_of(2) {
            IndentStep::Deeper
        } else {
            IndentStep::Shallower
        },
    };
    (edit, selection)
}

/// A move of the blocks from one block to another, up or down, with the selection over them.
pub fn moved(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let (_, selection) = replaced_across(blocks, generated);
    let edit = Edit::MoveBlocks {
        first: selection.head.block,
        last: selection.anchor.block,
        direction: if generated.length.is_multiple_of(2) {
            MoveDirection::Up
        } else {
            MoveDirection::Down
        },
    };
    (edit, selection)
}

/// A move of a block with its child blocks to land before, after or at another block, at an indent, with the caret
/// in it.
pub fn dropped(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let item_block = &blocks[generated.block % blocks.len()].block;
    let item = item_block.id();
    let other = blocks[generated.end_block % blocks.len()].block.id();
    let landing = match generated.kind % 3 {
        0 => Landing::Before(other),
        1 => Landing::After(other),
        _ => Landing::InPlace,
    };
    let indent = u8::try_from(generated.length % 10).expect("a small number");
    let edit = Edit::MoveListItem {
        item,
        landing,
        indent: Indent::new(indent.min(Indent::DEEPEST)).expect("an indent"),
    };
    let selection = TextSelection::caret(TextPosition::new(
        item,
        TextOffset::new(item_block.text(), 0).expect("the start of a text"),
    ));
    (edit, selection)
}

fn typed_text(generated: &GeneratedEdit) -> String {
    generated
        .text
        .iter()
        .map(|&character| CHARACTERS.get(character).copied().unwrap_or("\n"))
        .collect()
}

fn replaced_across(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let first = generated.block % blocks.len();
    let last = first + generated.end_block % (blocks.len() - first);
    let position = |place: usize, byte: usize| {
        let block = &blocks[place].block;
        TextPosition::new(
            block.id(),
            boundary_at_or_before(block.text(), byte % (block.text().len() + 1)),
        )
    };
    let (start, end) = (
        position(first, generated.start),
        position(last, generated.end),
    );
    let edit = Edit::ReplaceAcross {
        start,
        end,
        text: typed_text(generated).replace('\n', ""),
        formats: FORMATS[generated.formats],
    };
    (
        edit,
        TextSelection {
            anchor: end,
            head: start,
        },
    )
}

fn fragment_put(
    blocks: &[NoteBlock],
    generated: &GeneratedEdit,
    new_block: usize,
) -> (Edit, TextSelection) {
    let (_, selection) = replaced_across(blocks, generated);
    let first = generated.kind % blocks.len();
    let last = first + generated.length % (blocks.len() - first);
    let lifted_selection = TextSelection {
        anchor: TextPosition::new(
            blocks[first].block.id(),
            boundary_at_or_before(blocks[first].block.text(), generated.end),
        ),
        head: TextPosition::new(
            blocks[last].block.id(),
            TextOffset::end_of(blocks[last].block.text()),
        ),
    };
    let run = LoadedRun {
        blocks,
        reaches_start: true,
        reaches_end: true,
    };
    let fragment = lift_fragment(run, lifted_selection).unwrap_or_else(|_| {
        let typed = typed_text(generated).replace('\n', "");
        Fragment::new(vec![
            FragmentBlock::new(
                Kind::Body,
                Indent::new(0).expect("an indent"),
                typed,
                Vec::new(),
            )
            .expect("typed text without a line break"),
        ])
        .expect("one block")
    });
    let new_blocks = (1..fragment.blocks().len())
        .map(|number| BlockId::new(id(1_900_000_000_000 + time_step(new_block), number)))
        .collect();
    let edit = Edit::PutFragment(FragmentPut {
        start: selection.head,
        end: selection.anchor,
        fragment,
        new_blocks,
    });
    (edit, selection)
}

fn time_step(new_block: usize) -> i64 {
    i64::try_from(new_block).expect("fewer generated edits than an i64 holds")
}

fn formatted_across(blocks: &[NoteBlock], generated: &GeneratedEdit) -> (Edit, TextSelection) {
    let (_, selection) = replaced_across(blocks, generated);
    let format = [
        Formats::BOLD,
        Formats::ITALIC,
        Formats::UNDERLINE,
        Formats::STRIKETHROUGH,
        Formats::HIGHLIGHT,
    ][generated.kind % 5];
    let edit = Edit::SetFormat {
        start: selection.anchor,
        end: selection.head,
        format,
        on: generated.length.is_multiple_of(2),
    };
    (edit, selection)
}

fn notes_holding_blocks(blocks: &[NoteBlock]) -> Vec<NoteId> {
    let mut notes: Vec<NoteId> = blocks.iter().map(|note_block| note_block.note).collect();
    notes.dedup();
    notes
}

fn blocks_whose_indent_may_change(blocks: &[NoteBlock], edit: &Edit) -> HashSet<BlockId> {
    let place = |block: BlockId| NoteBlock::place_in(blocks, block);
    let named = match *edit {
        Edit::ChangeIndent { first, last, .. } => place(first).zip(place(last)),
        Edit::MoveListItem { item, .. } => place(item).map(|item| (item, item)),
        _ => None,
    };
    let mut may_change = HashSet::new();
    if let Edit::PutFragment(ref putting) = *edit {
        may_change.extend([putting.start.block, putting.end.block]);
    }
    let Some((first, last)) = named else {
        return may_change;
    };
    for index in first..=last {
        may_change.insert(blocks[index].block.id());
        if blocks[index].block.kind().is_list_item() {
            let item = &blocks[index];
            may_change.extend(
                blocks[index + 1..]
                    .iter()
                    .take_while(|after| {
                        after.note == item.note && after.block.indent() > item.block.indent()
                    })
                    .map(|child| child.block.id()),
            );
        }
    }
    may_change
}

/// Whether `edit`, planned on `before` and applied to give `after`, changed the indent of no block but those it
/// names and the child blocks of each list item it moves.
pub fn changes_only_the_indents_it_names(
    before: &[NoteBlock],
    after: &[NoteBlock],
    edit: &Edit,
) -> bool {
    let may_change = blocks_whose_indent_may_change(before, edit);
    after.iter().all(|now| {
        may_change.contains(&now.block.id())
            || before.iter().all(|was| {
                was.block.id() != now.block.id() || was.block.indent() == now.block.indent()
            })
    })
}

proptest! {
    #[test]
    fn any_planned_edit_changes_only_the_indents_it_names_and_its_inverse_restores_the_blocks_exactly(
        notes in prop::collection::vec(prop::collection::vec(generated_block(), 1..5), 1..4),
        generated in generated_edit(),
    ) {
        planned_edit_changes_only_the_indents_it_names_and_its_inverse_restores_the_blocks(&notes, &generated)?;
    }
}

fn planned_edit_changes_only_the_indents_it_names_and_its_inverse_restores_the_blocks(
    notes: &[Vec<GeneratedBlock>],
    generated: &GeneratedEdit,
) -> Result<(), TestCaseError> {
    let blocks = notebook_blocks(notes);
    let (edit, selection) = edit_on(&blocks, generated, 0);
    let run = LoadedRun {
        blocks: &blocks,
        reaches_start: true,
        reaches_end: true,
    };
    if let Ok(planned) = plan_edit(&edit, run, selection) {
        let mut edited = blocks.clone();
        apply_patch(&mut edited, &planned.patch);
        prop_assert!(
            changes_only_the_indents_it_names(&blocks, &edited, &edit),
            "{edit:#?} {edited:#?}"
        );
        let kept_notes: Vec<NoteId> = notes_holding_blocks(&blocks)
            .into_iter()
            .filter(|note| !planned.patch.remove_notes.contains(note))
            .chain(planned.patch.put_notes.iter().map(|put_note| put_note.note))
            .collect();
        prop_assert_eq!(notes_holding_blocks(&edited), kept_notes);
        let selected = planned.patch.selection.head.block;
        let removes_the_selected_note = matches!(
            edit,
            Edit::RemoveNote { note } if planned.patch.remove_notes == [note]
        ) && planned.patch.remove.contains(&selected);
        prop_assert!(
            edited
                .iter()
                .any(|note_block| note_block.block.id() == selected)
                || removes_the_selected_note
        );
        apply_patch(&mut edited, &planned.inverse);
        prop_assert_eq!(&edited, &blocks);
        prop_assert_eq!(planned.inverse.selection, selection);
    }
    Ok(())
}

#[test]
fn a_split_at_the_start_of_the_only_block_and_its_inverse_restore_the_note()
-> Result<(), TestCaseError> {
    planned_edit_changes_only_the_indents_it_names_and_its_inverse_restores_the_blocks(
        &[vec![GeneratedBlock::with_characters(Vec::new())]],
        &GeneratedEdit::at(1, 0, 0),
    )
}

#[test]
fn a_join_of_the_first_block_of_a_note_and_its_inverse_restore_the_notes()
-> Result<(), TestCaseError> {
    let with_a = || GeneratedBlock::with_characters(vec![(0, 0)]);
    let empty = || GeneratedBlock::with_characters(Vec::new());
    planned_edit_changes_only_the_indents_it_names_and_its_inverse_restores_the_blocks(
        &[vec![empty()], vec![with_a(), with_a(), empty(), empty()]],
        &GeneratedEdit::at(2, 12, 0),
    )
}

#[test]
fn a_block_put_by_a_split_goes_after_the_split_block_in_its_note() {
    let notes = vec![
        vec![GeneratedBlock {
            kind: 0,
            depth: 0,
            characters: vec![(0, 0), (1, 0)],
        }],
        vec![GeneratedBlock {
            kind: 0,
            depth: 0,
            characters: vec![(5, 0)],
        }],
    ];
    let blocks = notebook_blocks(&notes);
    let first = blocks[0].block.id();
    let split = Edit::SplitBlock {
        at: TextPosition::new(
            first,
            TextOffset::new("ab", 1).expect("a character boundary"),
        ),
        new_block: BlockId::new(id(1_800_000_000_000, 0)),
    };
    let run = LoadedRun {
        blocks: &blocks,
        reaches_start: true,
        reaches_end: true,
    };
    let planned =
        plan_edit(&split, run, TextSelection::caret(split_position(first))).expect("a split");

    let mut edited = blocks.clone();
    apply_patch(&mut edited, &planned.patch);

    let texts: Vec<&str> = edited
        .iter()
        .map(|note_block| note_block.block.text())
        .collect();
    assert_eq!(texts, ["a", "b", "x"]);
    assert_eq!(edited[1].note, blocks[0].note);
}

const fn split_position(block: BlockId) -> TextPosition {
    TextPosition::new(block, TextOffset::START)
}

#[test]
fn a_patch_that_replaces_every_block_of_a_note_puts_the_new_blocks_in_that_note() {
    let note = NoteId::new(id(1_600_000_000_000, 1));
    let block = |number: usize, text: &str, key_byte: u8| NoteBlock {
        note,
        block: Block::new(BlockParts {
            id: BlockId::new(id(1_700_000_000_000, number)),
            order_key: OrderKey::from_bytes(vec![key_byte]).expect("an order key"),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
    };
    let (old, first, second) = (block(1, "", 0x08), block(2, "a", 0x10), block(3, "", 0x20));
    let mut blocks = vec![old.clone()];
    let caret = TextSelection::caret(TextPosition::new(first.block.id(), TextOffset::START));

    apply_patch(
        &mut blocks,
        &notebook_editing::Patch {
            put_notes: Vec::new(),
            put: vec![first.clone(), second.clone()],
            remove: vec![old.block.id()],
            remove_notes: Vec::new(),
            selection: caret,
        },
    );

    assert_eq!(blocks, [first, second]);
}
