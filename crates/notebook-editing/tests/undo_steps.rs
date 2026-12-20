use std::collections::HashMap;

use notebook_editing::{
    Edit, Patch, PlannedEdit, StepJoining, UndoSteps, WrittenBlock, apply_patch, plan_edit,
};
use notebook_model::{BlockId, Formats, NoteBlock, NoteId, Time};

use crate::support::{BODY, blocks, caret, id, note, texts, whole_run, written};

const fn at(millis: i64) -> Time {
    Time::from_unix_millis(millis)
}

fn note_1_holding(block_count: u64) -> HashMap<NoteId, u64> {
    HashMap::from([(note(1), block_count)])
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

    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(2))],
        &[note(2)],
        &note_1_holding(1),
    );
    let kept = steps.step_to_undo().is_some();
    steps.cut_at_remote_change(&[], &[note(1)], &HashMap::new());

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

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(2));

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

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(2));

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

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(2));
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

fn changed(block: u8, text_before: &'static str, text_after: &str) -> PlannedEdit {
    let blocks_before = blocks(&[written((1, block, block * 0x10), BODY, text_before)]);
    let edit = Edit::ReplaceText {
        block: id(block),
        start: caret(block, text_before, 0).head.text_offset,
        end: caret(block, text_before, text_before.len())
            .head
            .text_offset,
        text: text_after.to_owned(),
        formats: Formats::NONE,
    };
    plan_edit(
        &edit,
        whole_run(&blocks_before),
        caret(block, text_before, 0),
    )
    .expect("replacing the block's text")
}

#[test]
fn an_edit_changes_nothing_only_when_it_leaves_the_same_text_in_the_same_formats() {
    let blocks_now = blocks(&[written((1, 1, 0x10), BODY, "ab")]);
    let in_bold = Edit::ReplaceText {
        block: id(1),
        start: caret(1, "ab", 0).head.text_offset,
        end: caret(1, "ab", 2).head.text_offset,
        text: "ab".to_owned(),
        formats: Formats::BOLD,
    };
    let in_bold =
        plan_edit(&in_bold, whole_run(&blocks_now), caret(1, "ab", 2)).expect("the block is there");

    assert!(changed(1, "ab", "ab").changes_nothing());
    assert!(!changed(1, "ab", "ac").changes_nothing());
    assert!(!in_bold.changes_nothing());
}

#[test]
fn a_step_whose_edits_cancel_out_is_dropped_and_the_redo_before_it_is_back() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Alone, at(0));
    steps.record(changed(1, "a", "ab"), StepJoining::Alone, at(0));
    steps.undone();
    steps.record(changed(1, "a", "ax"), StepJoining::Typing, at(0));
    steps.record(changed(1, "ax", "a"), StepJoining::Typing, at(0));

    assert_eq!(steps_to_redo(&mut steps), [[(id(1), "ab".to_owned())]]);
    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), "ab".to_owned())], [(id(1), "a".to_owned())]]
    );
}

#[test]
fn several_words_typed_in_one_edit_and_then_deleted_can_still_be_undone() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "milk and jam"), StepJoining::Typing, at(0));
    steps.record(changed(1, "milk and jam", ""), StepJoining::Deleting, at(0));

    assert_eq!(
        steps_to_undo(&mut steps),
        [
            [(id(1), String::new())],
            [(id(1), "milk and jam".to_owned())]
        ]
    );
}

#[test]
fn a_remote_change_cuts_the_redo_that_a_cancelled_step_would_bring_back() {
    let mut steps = UndoSteps::default();
    steps.record(changed(2, "a", "b"), StepJoining::Alone, at(0));
    steps.undone();
    steps.record(changed(1, "", "x"), StepJoining::Typing, at(0));

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(1));
    steps.record(changed(1, "x", ""), StepJoining::Deleting, at(0));

    assert_eq!(steps.step_to_undo(), None);
    assert_eq!(steps.step_to_redo(), None);
}

#[test]
fn a_remote_change_that_leaves_a_block_as_the_steps_left_it_cuts_nothing() {
    let mut steps = UndoSteps::default();
    let here = changed(1, "", "a").patch.put;
    steps.record(changed(1, "", "a"), StepJoining::Alone, at(0));
    steps.record(changed(1, "a", "b"), StepJoining::Alone, at(0));
    steps.undone();

    steps.cut_at_remote_change(&[WrittenBlock::Put(&here[0])], &[], &note_1_holding(1));
    let kept = (
        steps.step_to_undo().is_some(),
        steps.step_to_redo().is_some(),
    );
    steps.undone();
    let emptied = changed(1, "a", "").patch.put;
    steps.cut_at_remote_change(&[WrittenBlock::Put(&emptied[0])], &[], &note_1_holding(1));

    assert_eq!(kept, (true, true));
    assert_eq!(steps_to_redo(&mut steps).len(), 2);
}

#[test]
fn a_remote_change_that_leaves_a_block_as_it_is_keeps_the_redo_a_cancelled_step_brings_back() {
    let mut steps = UndoSteps::default();
    let here = changed(2, "", "a").patch.put;
    steps.record(changed(2, "a", "b"), StepJoining::Alone, at(0));
    steps.undone();
    steps.record(changed(1, "", "x"), StepJoining::Typing, at(0));

    steps.cut_at_remote_change(&[WrittenBlock::Put(&here[0])], &[], &note_1_holding(2));
    steps.record(changed(1, "x", ""), StepJoining::Deleting, at(0));

    assert_eq!(steps_to_redo(&mut steps), [[(id(2), "b".to_owned())]]);
}

fn in_note_2(mut planned: PlannedEdit) -> PlannedEdit {
    planned.patch.put[0].note = note(2);
    planned.inverse.put[0].note = note(2);
    planned
}

#[test]
fn a_remote_change_lets_go_of_the_redo_a_cancelled_step_brings_back_that_would_empty_a_note() {
    let redo_kept_with_blocks_left = |blocks_left: u64| {
        let mut steps = UndoSteps::default();
        let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
        recorded_on(&mut steps, &[], &eggs);
        steps.undone();
        steps.record(in_note_2(changed(3, "", "x")), StepJoining::Typing, at(0));
        steps.cut_at_remote_change(
            &[WrittenBlock::Removed(id(2))],
            &[],
            &HashMap::from([(note(1), blocks_left), (note(2), 1)]),
        );
        steps.record(in_note_2(changed(3, "x", "")), StepJoining::Deleting, at(0));
        steps.step_to_redo().is_some()
    };

    assert!(redo_kept_with_blocks_left(2));
    assert!(!redo_kept_with_blocks_left(1));
}

#[test]
fn a_long_word_typed_in_one_edit_and_then_deleted_can_still_be_undone() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "bread"), StepJoining::Typing, at(0));
    steps.record(changed(1, "bread", ""), StepJoining::Deleting, at(0));

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), String::new())], [(id(1), "bread".to_owned())]]
    );
}

#[test]
fn two_steps_joined_that_cancel_each_other_out_are_both_dropped() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Alone, at(0));
    steps.record(changed(1, "a", ""), StepJoining::Alone, at(0));
    steps.record(changed(1, "", "a"), StepJoining::Alone, at(0));

    steps.join_latest_two();

    assert_eq!(steps_to_undo(&mut steps), [[(id(1), "a".to_owned())]]);
}

#[test]
fn one_character_of_several_code_points_typed_and_deleted_leaves_no_step() {
    for character in ["👍🏽", "🇫🇷", "e\u{301}", "👩‍👩‍👧"] {
        let mut steps = UndoSteps::default();
        steps.record(changed(2, "a", "b"), StepJoining::Alone, at(0));
        steps.undone();
        steps.record(changed(1, "", character), StepJoining::Typing, at(0));
        steps.record(changed(1, character, ""), StepJoining::Deleting, at(0));

        assert_eq!(steps.step_to_undo(), None, "{character}");
        assert!(steps.step_to_redo().is_some(), "{character}");
    }
}

#[test]
fn a_character_composed_and_then_deleted_leaves_no_step() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "é"), StepJoining::Alone, at(0));
    steps.record(changed(1, "é", ""), StepJoining::Deleting, at(0));

    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn what_a_replacement_put_before_the_text_it_kept_can_be_undone_once_deleted() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "à", "l'à"), StepJoining::Typing, at(0));
    steps.record(changed(1, "l'à", "à"), StepJoining::Deleting, at(0));

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), "à".to_owned())], [(id(1), "l'à".to_owned())]]
    );
}

fn left_blank(steps: &mut UndoSteps, left: u8, blocks_now: &[NoteBlock]) {
    let removal = Edit::RemoveNote { note: note(left) };
    let planned =
        plan_edit(&removal, whole_run(blocks_now), caret(1, "a", 0)).expect("a note removed");
    steps.leave_blank_note(note(left), &planned, Some(note(1)), &note_1_holding(1));
}

fn made_note_2(steps: &mut UndoSteps, blocks_now: &mut Vec<NoteBlock>) {
    let making = Edit::AddNote {
        note: note(2),
        block: id(9),
    };
    let planned = plan_edit(&making, whole_run(blocks_now), caret(1, "a", 1)).expect("a note made");
    apply_patch(blocks_now, &planned.patch);
    steps.record(planned, StepJoining::Alone, at(0));
}

#[test]
fn a_blank_note_left_after_its_text_was_undone_comes_back_with_its_text_in_one_redo() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "a")]);
    made_note_2(&mut steps, &mut blocks_now);
    let mut typed_blocks = blocks_now.clone();
    steps.record(
        typed_in(&mut typed_blocks, 9, "Tea"),
        StepJoining::Alone,
        at(0),
    );
    steps.undone();

    left_blank(&mut steps, 2, &blocks_now);

    assert_eq!(steps.step_to_undo(), None);
    let redo = steps.step_to_redo().expect("a step").clone();
    let mut left = blocks(&[written((1, 1, 0x10), BODY, "a")]);
    apply_patch(&mut left, &redo.patch);
    assert_eq!(texts(&left), [(id(1), "a"), (id(9), "Tea")]);
    apply_patch(&mut left, &redo.inverse);
    assert_eq!(texts(&left), [(id(1), "a")]);
    assert_eq!(redo.inverse.remove_notes, [note(2)]);
    steps.redone();
    assert_eq!(steps.step_to_redo(), None);
}

#[test]
fn a_note_made_and_left_blank_leaves_no_step_and_the_redo_before_it_is_back() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "a")]);
    steps.record(typed_at_end(&blocks_now, "b"), StepJoining::Alone, at(0));
    steps.undone();
    made_note_2(&mut steps, &mut blocks_now);

    left_blank(&mut steps, 2, &blocks_now);

    assert_eq!(steps.step_to_undo(), None);
    let redo = steps.step_to_redo().expect("the step undone before");
    assert_eq!(texts(&redo.patch.put), [(id(1), "ab")]);
}

#[test]
fn a_block_another_device_puts_in_a_note_made_here_cuts_the_step_that_made_it() {
    let mut steps = UndoSteps::default();
    let mut blocks_now = blocks(&[written((1, 1, 0x10), BODY, "a")]);
    made_note_2(&mut steps, &mut blocks_now);
    let elsewhere = blocks(&[written((1, 5, 0x50), BODY, "c")]);
    let in_the_note = blocks(&[written((2, 6, 0x60), BODY, "d")]);

    steps.cut_at_remote_change(
        &[WrittenBlock::Put(&elsewhere[0])],
        &[],
        &HashMap::from([(note(1), 2), (note(2), 1)]),
    );
    let kept = steps.step_to_undo().is_some();
    steps.cut_at_remote_change(
        &[WrittenBlock::Put(&in_the_note[0])],
        &[],
        &HashMap::from([(note(1), 2), (note(2), 2)]),
    );

    assert!(kept);
    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn letters_typed_with_pauses_and_then_deleted_can_be_undone_but_for_the_last() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.record(changed(1, "a", "ab"), StepJoining::Typing, at(600));
    steps.record(changed(1, "ab", "abc"), StepJoining::Typing, at(1200));
    steps.record(changed(1, "abc", "ab"), StepJoining::Deleting, at(1800));
    steps.record(changed(1, "ab", "a"), StepJoining::Deleting, at(2400));
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(3000));

    assert_eq!(
        steps_to_undo(&mut steps),
        [
            [(id(1), String::new())],
            [(id(1), "a".to_owned())],
            [(id(1), "ab".to_owned())],
            [(id(1), "a".to_owned())],
        ]
    );
}

#[test]
fn a_character_whose_step_an_undo_exposed_can_be_undone_once_deleted() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.record(changed(1, "a", "ab"), StepJoining::Typing, at(600));
    steps.undone();
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(1200));

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), String::new())], [(id(1), "a".to_owned())]]
    );
}

#[test]
fn a_character_redone_can_be_undone_once_deleted() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.undone();
    steps.redone();
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(600));

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), String::new())], [(id(1), "a".to_owned())]]
    );
}

fn recorded_on(steps: &mut UndoSteps, put: &[NoteBlock], taken: &[NoteBlock]) {
    let removed = |other: &[NoteBlock], blocks: &[NoteBlock]| {
        let stays = |block: BlockId| other.iter().any(|put| put.block.id() == block);
        let ids = blocks.iter().map(|taken| taken.block.id());
        ids.filter(|&block| !stays(block)).collect()
    };
    let patch = |put: &[NoteBlock], taken: &[NoteBlock]| Patch {
        put: put.to_vec(),
        remove: removed(put, taken),
        ..Patch::unchanged(caret(1, "", 0))
    };
    let planned = PlannedEdit {
        patch: patch(put, taken),
        inverse: patch(taken, put),
    };
    steps.record(planned, StepJoining::Alone, at(0));
}

#[test]
fn a_step_to_redo_that_would_leave_a_note_with_no_block_is_forgotten_with_another_note() {
    let mut steps = UndoSteps::default();
    let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
    let milk_and_tea = blocks(&[
        written((1, 2, 0x20), BODY, "Milk"),
        written((2, 3, 0x10), BODY, "Tea"),
    ]);
    recorded_on(&mut steps, &milk_and_tea, &[]);
    recorded_on(&mut steps, &[], &eggs);
    steps.undone();
    steps.undone();

    steps.forget_note(note(2), &note_1_holding(1));

    assert_eq!(steps.step_to_redo(), None);
}

#[test]
fn a_step_to_undo_that_would_empty_a_note_goes_when_a_remote_change_removes_its_other_blocks() {
    let mut steps = UndoSteps::default();
    let milk = blocks(&[written((1, 2, 0x20), BODY, "Milk")]);
    recorded_on(&mut steps, &milk, &[]);

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(3))], &[], &note_1_holding(2));
    let kept = steps.step_to_undo().is_some();
    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(1))], &[], &note_1_holding(1));

    assert!(kept);
    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_step_to_redo_that_would_empty_a_note_goes_when_a_remote_change_removes_its_other_blocks() {
    let mut steps = UndoSteps::default();
    let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
    recorded_on(&mut steps, &[], &eggs);
    steps.undone();

    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(3))], &[], &note_1_holding(2));
    let kept = steps.step_to_redo().is_some();
    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(1));

    assert!(kept);
    assert_eq!(steps.step_to_redo(), None);
}

#[test]
fn a_step_that_takes_a_block_out_of_a_note_that_holds_another_is_kept_when_another_note_is_forgotten()
 {
    let mut steps = UndoSteps::default();
    let milk = blocks(&[written((1, 2, 0x20), BODY, "Milk")]);
    let eggs_and_tea = blocks(&[
        written((1, 1, 0x10), BODY, "Eggs"),
        written((2, 3, 0x10), BODY, "Tea"),
    ]);
    recorded_on(&mut steps, &milk, &[]);
    recorded_on(&mut steps, &[], &eggs_and_tea);

    steps.forget_note(note(2), &note_1_holding(2));

    let kept = steps.step_to_undo().expect("the step that put Milk");
    assert_eq!(texts(&kept.patch.put), [(id(2), "Milk")]);
}

#[test]
fn a_step_that_puts_a_block_back_where_a_forgotten_step_freed_the_place_is_kept() {
    let mut steps = UndoSteps::default();
    let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
    let milk_from_another_device = blocks(&[written((1, 2, 0x10), BODY, "Milk")]);
    let milk_and_tea = blocks(&[
        written((1, 2, 0x10), BODY, "Milk"),
        written((2, 3, 0x10), BODY, "Tea"),
    ]);
    recorded_on(&mut steps, &[], &eggs);
    steps.cut_at_remote_change(
        &[WrittenBlock::Put(&milk_from_another_device[0])],
        &[],
        &note_1_holding(1),
    );
    recorded_on(&mut steps, &[], &milk_and_tea);

    steps.forget_note(note(2), &note_1_holding(1));

    let kept = steps.step_to_undo().expect("the step that removed Eggs");
    assert_eq!(texts(&kept.inverse.put), [(id(1), "Eggs")]);
}

#[test]
fn a_character_typed_and_deleted_leaves_no_step_though_another_note_was_forgotten_between() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.forget_note(note(2), &note_1_holding(1));
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(600));

    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_character_typed_and_deleted_leaves_no_step_though_a_remote_change_cut_an_older_one() {
    let mut steps = UndoSteps::default();
    steps.record(changed(2, "", "b"), StepJoining::Alone, at(0));
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.cut_at_remote_change(&[WrittenBlock::Removed(id(2))], &[], &note_1_holding(1));
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(600));

    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_character_typed_and_deleted_leaves_no_step_though_a_later_step_was_forgotten_with_its_note() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.record(in_note_2(changed(2, "", "b")), StepJoining::Alone, at(0));
    steps.forget_note(note(2), &note_1_holding(1));
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(600));

    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_character_whose_step_two_joined_steps_that_cancel_out_exposed_can_be_undone_once_deleted() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.record(changed(1, "a", "b"), StepJoining::Alone, at(0));
    steps.record(changed(1, "b", "a"), StepJoining::Alone, at(0));
    steps.join_latest_two();
    steps.record(changed(1, "a", ""), StepJoining::Deleting, at(600));

    assert_eq!(
        steps_to_undo(&mut steps),
        [[(id(1), String::new())], [(id(1), "a".to_owned())]]
    );
}
