use std::collections::HashMap;

use notebook_editing::{
    NoteDeletion, NotesGoneOrCome, Patch, PlannedEdit, SelectionWithItsNotes, SelectionsOfDeletion,
    StepJoining, UndoSteps, WrittenBlock,
};
use notebook_model::{BlockId, NoteBlock};

use crate::support::{BODY, blocks, caret, id, note, texts, written};
use crate::undo_steps::{at, changed, in_note_2, left_blank, note_1_holding, steps_to_undo};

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
fn a_remote_change_lets_go_of_the_redo_a_cancelled_step_brings_back_that_would_empty_a_note() {
    let redo_kept_with_blocks_left = |blocks_left: u64| {
        let mut steps = UndoSteps::default();
        let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
        recorded_on(&mut steps, &[], &eggs);
        steps.undone();
        steps.record(in_note_2(changed(3, "", "x")), StepJoining::Typing, at(0));
        steps.cut_at_remote_change(
            &[WrittenBlock::Removed(id(2))],
            NotesGoneOrCome::default(),
            &HashMap::from([(note(1), blocks_left), (note(2), 1)]),
        );
        steps.record(in_note_2(changed(3, "x", "")), StepJoining::Deleting, at(0));
        steps.step_to_redo().is_some()
    };

    assert!(redo_kept_with_blocks_left(2));
    assert!(!redo_kept_with_blocks_left(1));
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

    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(3))],
        NotesGoneOrCome::default(),
        &note_1_holding(2),
    );
    let kept = steps.step_to_undo().is_some();
    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(1))],
        NotesGoneOrCome::default(),
        &note_1_holding(1),
    );

    assert!(kept);
    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_step_to_redo_that_would_empty_a_note_goes_when_a_remote_change_removes_its_other_blocks() {
    let mut steps = UndoSteps::default();
    let eggs = blocks(&[written((1, 1, 0x10), BODY, "Eggs")]);
    recorded_on(&mut steps, &[], &eggs);
    steps.undone();

    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(3))],
        NotesGoneOrCome::default(),
        &note_1_holding(2),
    );
    let kept = steps.step_to_redo().is_some();
    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(2))],
        NotesGoneOrCome::default(),
        &note_1_holding(1),
    );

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
        NotesGoneOrCome::default(),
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
    steps.cut_at_remote_change(
        &[WrittenBlock::Removed(id(2))],
        NotesGoneOrCome::default(),
        &note_1_holding(1),
    );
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

fn note_2_deleted() -> NoteDeletion {
    let in_note_1 = SelectionWithItsNotes {
        selection: caret(1, "a", 1),
        anchor_note: Some(note(1)),
        head_note: Some(note(1)),
    };
    NoteDeletion {
        note: note(2),
        selections: SelectionsOfDeletion {
            before: in_note_1,
            after: in_note_1,
        },
    }
}

#[test]
fn a_note_deletion_drops_the_steps_to_redo_and_typing_after_it_starts_a_step() {
    let mut steps = UndoSteps::default();
    steps.record(changed(1, "", "a"), StepJoining::Typing, at(0));
    steps.record(changed(1, "a", "ab"), StepJoining::Alone, at(0));
    steps.undone();
    steps.record_note_deletion(note_2_deleted());
    let to_redo = steps.step_to_redo().cloned();
    steps.record(changed(1, "a", "ac"), StepJoining::Typing, at(0));
    steps.undone();

    assert_eq!(to_redo, None);
    let deletion = steps.step_to_undo().expect("the deletion");
    assert_eq!(deletion.note_deletion, Some(note_2_deleted()));
}

#[test]
fn a_block_another_device_writes_in_a_deleted_note_keeps_the_deletion_and_cuts_the_step_on_it() {
    let mut steps = UndoSteps::default();
    steps.record(in_note_2(changed(2, "", "b")), StepJoining::Alone, at(0));
    steps.record_note_deletion(note_2_deleted());
    let elsewhere = blocks(&[written((2, 2, 0x10), BODY, "c")]);

    steps.cut_at_remote_change(
        &[WrittenBlock::Put(&elsewhere[0])],
        NotesGoneOrCome::default(),
        &note_1_holding(1),
    );

    let deletion = steps.step_to_undo().expect("the deletion");
    assert_eq!(deletion.note_deletion, Some(note_2_deleted()));
    steps.undone();
    assert_eq!(steps.step_to_undo(), None);
}

#[test]
fn a_note_deletion_undone_cannot_be_made_again_once_the_note_was_left_blank_and_removed() {
    let mut steps = UndoSteps::default();
    steps.record_note_deletion(note_2_deleted());
    steps.undone();
    let blocks_now = blocks(&[
        written((1, 1, 0x10), BODY, "a"),
        written((2, 2, 0x10), BODY, ""),
    ]);

    left_blank(&mut steps, 2, &blocks_now);

    assert_eq!(steps.step_to_redo(), None);
}
