use notebook_editing::{Edit, PlannedEdit, StepJoining, UndoSteps, plan_edit};
use notebook_model::{BlockId, Formats, NoteBlock};

use crate::support::{BODY, blocks, caret, id, note, texts, whole_run, written};

fn typed_at_end(blocks_now: &[NoteBlock], typed: &str) -> PlannedEdit {
    let text = blocks_now[0].block.text();
    let end = caret(1, text, text.len());
    let edit = Edit::ReplaceText {
        block: id(1),
        start: end.head.text_offset,
        end: end.head.text_offset,
        text: typed.to_owned(),
        formats: Formats::NONE,
    };
    plan_edit(&edit, whole_run(blocks_now), end).expect("typing at the end of the block")
}

#[test]
fn the_latest_500_undo_steps_are_kept() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "")]);
    for _ in 0..501 {
        let planned = typed_at_end(&blocks_now, "x");
        blocks_now.clone_from(&planned.patch.put);
        steps.record(planned, StepJoining::Alone);
    }

    let mut undone = 0;
    let mut restored = Vec::new();
    while let Some(step) = steps.step_to_undo() {
        restored.clone_from(&step.inverse.put);
        steps.undone();
        undone += 1;
    }

    assert_eq!(undone, 500);
    assert_eq!(texts(&restored), [(id(1), "x")]);
}

#[test]
fn typing_joins_the_open_step_until_it_is_ended() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "ab")]);
    for (typed, ends_step) in [("c", false), ("d", true), ("e", false)] {
        let planned = typed_at_end(&blocks_now, typed);
        blocks_now.clone_from(&planned.patch.put);
        steps.record(planned, StepJoining::Typing);
        if ends_step {
            steps.end_step();
        }
    }

    let latest = steps.step_to_undo().expect("a step").clone();
    steps.undone();
    let earlier = steps.step_to_undo().expect("a step").clone();

    assert_eq!(texts(&latest.inverse.put), [(id(1), "abcd")]);
    assert_eq!(latest.inverse.selection, caret(1, "abcd", 4));
    assert_eq!(texts(&earlier.patch.put), [(id(1), "abcd")]);
    assert_eq!(earlier.patch.selection, caret(1, "abcd", 4));
    assert_eq!(texts(&earlier.inverse.put), [(id(1), "ab")]);
    assert_eq!(earlier.inverse.selection, caret(1, "ab", 2));
}

#[test]
fn a_remote_change_that_takes_a_note_away_cuts_the_steps_that_change_it() {
    let mut steps = UndoSteps::default();
    let blocks_now = blocks(&[written((1, 1, 0x10), BODY, "ab")]);
    steps.record(typed_at_end(&blocks_now, "c"), StepJoining::Alone);

    steps.cut_at_remote_change(&[id(2)], &[note(2)]);
    let kept = steps.step_to_undo().is_some();
    steps.cut_at_remote_change(&[], &[note(1)]);

    assert!(kept);
    assert_eq!(steps.step_to_undo(), None);
}

fn three_blocks() -> Vec<NoteBlock> {
    blocks(&[
        written((1, 1, 0x10), BODY, "a"),
        written((1, 2, 0x20), BODY, "b"),
        written((1, 3, 0x30), BODY, "c"),
    ])
}

fn typed_in(blocks_now: &mut [NoteBlock], block: u8, typed: &str) -> PlannedEdit {
    let place = blocks_now
        .iter()
        .position(|note_block| note_block.block.id() == id(block))
        .expect("the block is there");
    let text = blocks_now[place].block.text().to_owned();
    let end = caret(block, &text, text.len());
    let edit = Edit::ReplaceText {
        block: id(block),
        start: end.head.text_offset,
        end: end.head.text_offset,
        text: typed.to_owned(),
        formats: Formats::NONE,
    };
    let planned =
        plan_edit(&edit, whole_run(blocks_now), end).expect("typing at the end of a block");
    blocks_now[place] = planned.patch.put[0].clone();
    planned
}

fn steps_to_undo(steps: &mut UndoSteps) -> Vec<Vec<(BlockId, String)>> {
    let mut found = Vec::new();
    while let Some(step) = steps.step_to_undo() {
        found.push(owned_texts(&step.patch.put));
        steps.undone();
    }
    found
}

fn steps_to_redo(steps: &mut UndoSteps) -> Vec<Vec<(BlockId, String)>> {
    let mut found = Vec::new();
    while let Some(step) = steps.step_to_redo() {
        found.push(owned_texts(&step.patch.put));
        steps.redone();
    }
    found
}

fn owned_texts(put: &[NoteBlock]) -> Vec<(BlockId, String)> {
    texts(put)
        .into_iter()
        .map(|(block, text)| (block, text.to_owned()))
        .collect()
}

#[test]
fn a_remote_change_cuts_the_undo_step_that_names_its_block_and_every_older_one() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = three_blocks();
    for (block, typed) in [(1, "x"), (2, "y"), (3, "z")] {
        steps.record(typed_in(&mut blocks_now, block, typed), StepJoining::Alone);
    }

    steps.cut_at_remote_change(&[id(2)], &[]);

    assert_eq!(steps_to_undo(&mut steps), [[(id(3), "cz".to_owned())]]);
}

#[test]
fn a_remote_change_cuts_the_redo_step_that_names_its_block_and_every_later_one() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = three_blocks();
    for (block, typed) in [(1, "x"), (2, "y"), (3, "z")] {
        steps.record(typed_in(&mut blocks_now, block, typed), StepJoining::Alone);
    }
    for _ in 0..3 {
        steps.undone();
    }

    steps.cut_at_remote_change(&[id(2)], &[]);

    assert_eq!(steps_to_redo(&mut steps), [[(id(1), "ax".to_owned())]]);
}

#[test]
fn typing_after_a_remote_change_s_cut_starts_a_new_undo_step() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = three_blocks();
    steps.record(typed_in(&mut blocks_now, 2, "y"), StepJoining::Alone);
    steps.record(typed_in(&mut blocks_now, 1, "x"), StepJoining::Typing);

    steps.cut_at_remote_change(&[id(2)], &[]);
    steps.record(typed_in(&mut blocks_now, 1, "w"), StepJoining::Typing);

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), "axw".to_owned())], [(id(1), "ax".to_owned())]]
    );
}
