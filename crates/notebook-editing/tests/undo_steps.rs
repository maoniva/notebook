use notebook_editing::{Edit, PlannedEdit, StepJoining, UndoSteps, plan_edit};
use notebook_model::{Formats, NoteBlock};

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
