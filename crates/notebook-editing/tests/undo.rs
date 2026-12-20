use notebook_editing::apply_patch;
use notebook_editing::{LoadedRun, StepJoining, UndoSteps, plan_edit};
use notebook_model::Time;
use proptest::prelude::*;

use crate::patches::{
    GeneratedBlock, GeneratedEdit, edit_on, generated_block, generated_edit, notebook_blocks,
};

const fn joining(alone: bool) -> StepJoining {
    if alone {
        StepJoining::Alone
    } else {
        StepJoining::Typing
    }
}

proptest! {
    #[test]
    fn undoing_a_run_of_edits_restores_the_blocks_exactly_and_redoing_it_makes_it_again(
        notes in prop::collection::vec(prop::collection::vec(generated_block(), 1..5), 1..4),
        edits in prop::collection::vec((generated_edit(), any::<bool>(), any::<bool>()), 1..12),
    ) {
        undoing_a_run_restores_the_blocks_and_redoing_it_makes_it_again(&notes, &edits)?;
    }
}

fn undoing_a_run_restores_the_blocks_and_redoing_it_makes_it_again(
    notes: &[Vec<GeneratedBlock>],
    edits: &[(GeneratedEdit, bool, bool)],
) -> Result<(), TestCaseError> {
    let blocks = notebook_blocks(notes);
    let mut edited = blocks.clone();
    let mut steps = UndoSteps::default();
    for (number, (generated, alone, ends_step)) in edits.iter().enumerate() {
        let (edit, selection) = edit_on(&edited, generated, number);
        let run = LoadedRun {
            blocks: &edited,
            reaches_start: true,
            reaches_end: true,
        };
        if let Ok(planned) = plan_edit(&edit, run, selection) {
            apply_patch(&mut edited, &planned.patch);
            steps.record(planned, joining(*alone), Time::from_unix_millis(0));
            if *ends_step {
                steps.end_step();
            }
        }
    }
    let after_run = edited.clone();
    while let Some(step) = steps.step_to_undo() {
        apply_patch(&mut edited, &step.inverse.clone());
        steps.undone();
    }
    prop_assert_eq!(&edited, &blocks);
    while let Some(step) = steps.step_to_redo() {
        apply_patch(&mut edited, &step.patch.clone());
        steps.redone();
    }
    prop_assert_eq!(&edited, &after_run);
    Ok(())
}

#[test]
fn undoing_a_join_of_the_first_block_then_a_split_past_the_text_restores_the_blocks()
-> Result<(), TestCaseError> {
    let block = GeneratedBlock::with_characters;
    let join = (GeneratedEdit::at(2, 10, 0), false, false);
    let split = (GeneratedEdit::at(1, 2, 12), false, false);
    undoing_a_run_restores_the_blocks_and_redoing_it_makes_it_again(
        &[vec![
            block(vec![(3, 0), (0, 0)]),
            block(vec![(0, 0)]),
            block(Vec::new()),
        ]],
        &[join, split],
    )
}
