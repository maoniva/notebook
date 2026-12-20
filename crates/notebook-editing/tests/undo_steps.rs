use notebook_editing::{Edit, PlannedEdit, StepJoining, UndoSteps, plan_edit};
use notebook_model::{BlockId, Formats, NoteBlock, Time};

use crate::support::{BODY, blocks, caret, id, note, texts, whole_run, written};

const fn at(millis: i64) -> Time {
    Time::from_unix_millis(millis)
}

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
        steps.record(planned, StepJoining::Alone, at(0));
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
        steps.record(planned, StepJoining::Typing, at(0));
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
    steps.record(typed_at_end(&blocks_now, "c"), StepJoining::Alone, at(0));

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
        steps.record(
            typed_in(&mut blocks_now, block, typed),
            StepJoining::Alone,
            at(0),
        );
    }

    steps.cut_at_remote_change(&[id(2)], &[]);

    assert_eq!(steps_to_undo(&mut steps), [[(id(3), "cz".to_owned())]]);
}

#[test]
fn a_remote_change_cuts_the_redo_step_that_names_its_block_and_every_later_one() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = three_blocks();
    for (block, typed) in [(1, "x"), (2, "y"), (3, "z")] {
        steps.record(
            typed_in(&mut blocks_now, block, typed),
            StepJoining::Alone,
            at(0),
        );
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
    steps.record(typed_in(&mut blocks_now, 2, "y"), StepJoining::Alone, at(0));
    steps.record(
        typed_in(&mut blocks_now, 1, "x"),
        StepJoining::Typing,
        at(0),
    );

    steps.cut_at_remote_change(&[id(2)], &[]);
    steps.record(
        typed_in(&mut blocks_now, 1, "w"),
        StepJoining::Typing,
        at(0),
    );

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), "axw".to_owned())], [(id(1), "ax".to_owned())]]
    );
}

fn texts_before_each_step(edits: &[(&str, StepJoining, i64)]) -> Vec<String> {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "")]);
    for &(typed, joining, millis) in edits {
        let planned = typed_at_end(&blocks_now, typed);
        blocks_now.clone_from(&planned.patch.put);
        steps.record(planned, joining, at(millis));
    }
    let mut before_steps = Vec::new();
    while let Some(step) = steps.step_to_undo() {
        before_steps.push(step.inverse.put[0].block.text().to_owned());
        steps.undone();
    }
    before_steps
}

#[test]
fn a_pause_of_499_ms_joins_the_open_step_and_one_of_500_ms_does_not() {
    let before_steps = texts_before_each_step(&[
        ("a", StepJoining::Typing, 1000),
        ("b", StepJoining::Typing, 1499),
        ("c", StepJoining::Typing, 1998),
        ("d", StepJoining::Typing, 2498),
    ]);

    assert_eq!(before_steps, ["abc", ""]);
}

#[test]
fn typing_for_ten_seconds_ends_the_step_before_the_next_word() {
    let mut edits = vec![("a", StepJoining::TypingNewWord, 0)];
    edits.extend((1..=24).map(|typed| ("b", StepJoining::Typing, typed * 400)));
    edits.extend([
        (" ", StepJoining::Typing, 9800),
        ("c", StepJoining::TypingNewWord, 9999),
        ("d", StepJoining::Typing, 10_300),
        (" ", StepJoining::Typing, 10_600),
        ("e", StepJoining::TypingNewWord, 10_900),
        (" ", StepJoining::Typing, 11_200),
        ("f", StepJoining::TypingNewWord, 11_500),
    ]);

    let before_steps = texts_before_each_step(&edits);

    assert_eq!(before_steps, ["abbbbbbbbbbbbbbbbbbbbbbbb cd ", ""]);
}

#[test]
fn a_word_begun_exactly_ten_seconds_after_the_step_began_starts_a_new_step() {
    let mut edits: Vec<_> = (0..25)
        .map(|typed| ("a", StepJoining::Typing, typed * 400))
        .collect();
    edits.push(("b", StepJoining::TypingNewWord, 10_000));

    let before_steps = texts_before_each_step(&edits);

    assert_eq!(before_steps, ["aaaaaaaaaaaaaaaaaaaaaaaaa", ""]);
}

#[test]
fn a_switch_between_typing_and_deleting_ends_the_step_each_way() {
    let before_steps = texts_before_each_step(&[
        ("a", StepJoining::Typing, 0),
        ("b", StepJoining::Deleting, 0),
        ("c", StepJoining::Deleting, 0),
        ("d", StepJoining::Typing, 0),
    ]);

    assert_eq!(before_steps, ["abc", "a", ""]);
}

#[test]
fn deleting_for_more_than_ten_seconds_stays_one_step() {
    let edits: Vec<_> = (0..40)
        .map(|deleted| ("a", StepJoining::Deleting, deleted * 400))
        .collect();

    assert_eq!(texts_before_each_step(&edits), [""]);
}
