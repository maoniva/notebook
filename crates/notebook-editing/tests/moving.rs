use notebook_editing::apply_patch;
use notebook_editing::{LoadedRun, Refusal, StepJoining, UndoSteps, plan_edit};
use notebook_model::{Kind, NoteBlock, Time};
use proptest::prelude::*;

use crate::patches::{
    changes_only_the_indents_it_names, dropped, generated_block, generated_edit, moved,
    notebook_blocks,
};
use crate::support::{BODY, blocks, caret, id, written};

fn shown(blocks: &[NoteBlock]) -> Vec<String> {
    blocks
        .iter()
        .map(|note_block| {
            format!(
                "{:?} {:?} {:?} {:?} {}",
                note_block.note.id().to_bytes()[5],
                note_block.block.id().id().to_bytes()[15],
                note_block.block.order_key().as_bytes(),
                note_block.block.kind(),
                note_block.block.indent().get()
            )
        })
        .collect()
}

fn order_keys_rise_in_each_note(blocks: &[NoteBlock]) -> bool {
    blocks.windows(2).all(|pair| {
        pair[0].note != pair[1].note || pair[0].block.order_key() < pair[1].block.order_key()
    })
}

proptest! {
    #[test]
    fn any_run_of_block_moves_and_drops_changes_only_the_indents_it_names_and_undoing_it_restores_the_blocks_exactly(
        notes in prop::collection::vec(prop::collection::vec(generated_block(), 1..6), 1..4),
        moves in prop::collection::vec(generated_edit(), 1..16),
    ) {
        let blocks = notebook_blocks(&notes);
        let mut edited = blocks.clone();
        let mut steps = UndoSteps::default();
        for generated in &moves {
            let (edit, selection) = if generated.which.is_multiple_of(2) {
                moved(&edited, generated)
            } else {
                dropped(&edited, generated)
            };
            let run = LoadedRun { blocks: &edited, reaches_start: true, reaches_end: true };
            if let Ok(planned) = plan_edit(&edit, run, selection) {
                let ids_before: Vec<_> = edited.iter().map(|note_block| note_block.block.id()).collect();
                let before = edited.clone();
                apply_patch(&mut edited, &planned.patch);
                prop_assert!(changes_only_the_indents_it_names(&before, &edited, &edit), "{:#?}", shown(&edited));
                prop_assert!(order_keys_rise_in_each_note(&edited), "{:#?}", shown(&edited));
                let mut ids_after: Vec<_> = edited.iter().map(|note_block| note_block.block.id()).collect();
                let mut ids_sorted = ids_before.clone();
                ids_sorted.sort();
                ids_after.sort();
                prop_assert_eq!(ids_after, ids_sorted);
                prop_assert_eq!(planned.patch.selection, selection);
                steps.record(planned, StepJoining::Alone, Time::from_unix_millis(0));
            }
        }
        while let Some(step) = steps.step_to_undo() {
            apply_patch(&mut edited, &step.inverse.clone());
            steps.undone();
        }
        prop_assert_eq!(shown(&edited), shown(&blocks));
        prop_assert_eq!(&edited, &blocks);
    }
}

fn moved_up(first: u8) -> notebook_editing::Edit {
    notebook_editing::Edit::MoveBlocks {
        first: id(first),
        last: id(first),
        direction: notebook_editing::MoveDirection::Up,
    }
}

#[test]
fn moving_a_block_up_needs_the_start_of_its_note_only_when_a_shallower_list_item_could_lie_there() {
    let flat = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x60), BODY, "b"),
        written((1, 3, 0x80), BODY, "c"),
    ]);
    let deeper_before = blocks(&[
        written((1, 1, 0x40), Kind::Bullet, "a").indented(2),
        written((1, 2, 0x60), BODY, "b").indented(1),
    ]);
    let without_start = |blocks| LoadedRun {
        blocks,
        reaches_start: false,
        reaches_end: true,
    };

    let planned = plan_edit(&moved_up(3), without_start(&flat), caret(3, "c", 0))
        .expect("a move up past a block as shallow as it");
    let refused = plan_edit(
        &moved_up(2),
        without_start(&deeper_before),
        caret(2, "b", 0),
    );

    assert_eq!(
        planned
            .patch
            .put
            .iter()
            .map(|put| (put.block.id(), put.block.order_key().as_bytes().to_vec()))
            .collect::<Vec<_>>(),
        [(id(3), vec![0x50])]
    );
    assert_eq!(refused.map(|_| ()), Err(Refusal::NeighbourNotLoaded));
}
