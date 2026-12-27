use host_contract::{ComposingClause, InputOffset, InputRange};
use notebook_editing::fragment_from_plain_text;
use notebook_editor::{
    Action, Applied, Ask, InterfaceModel, NamedAction, Pasted, ReadFirst, TextInputChange,
    TextRange, ToolbarShowing,
};
use notebook_model::{Affinity, Formats, TextOffset, TextPosition, TextSelection};

use super::{FixedNotebook, at, caret, described, model_with, typed_formats};

const fn over(start: TextPosition, end: TextPosition) -> TextRange {
    TextRange { start, end }
}

fn typed(start: TextPosition, end: TextPosition, text: &str) -> Action {
    Action::Type {
        over: over(start, end),
        text: text.to_owned(),
    }
}

const fn input_range(start: usize, end: usize) -> InputRange {
    InputRange {
        start: InputOffset(start),
        end: InputOffset(end),
    }
}

const KANA: &str = "かな";

fn composing_kana(start: TextPosition, end: TextPosition) -> Action {
    Action::Compose {
        over: over(start, end),
        text: KANA.to_owned(),
        selection_in_text: input_range(6, 6),
        clauses: vec![
            ComposingClause {
                range: input_range(0, 3),
                active: true,
            },
            ComposingClause {
                range: input_range(3, 6),
                active: false,
            },
        ],
    }
}

fn applied(model: &mut InterfaceModel, action: Action, notebook: &mut FixedNotebook) -> Applied {
    model
        .apply(action, notebook)
        .expect("every block it needs is loaded")
}

fn shown_text(model: &InterfaceModel, notebook: &FixedNotebook) -> Option<String> {
    let composition = model.composition()?;
    let block = notebook
        .blocks
        .iter()
        .find(|note_block| note_block.block.id() == composition.block())?;
    Some(composition.shown_block(&block.block).text().to_owned())
}

#[test]
fn typing_at_the_caret_is_a_typing_edit_that_reveals_the_caret_and_hides_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    applied(&mut model, Action::ShowToolbar, &mut notebook);

    let applied = applied(
        &mut model,
        typed(at(1, "ab", 1), at(1, "ab", 1), "x"),
        &mut notebook,
    );

    assert_eq!(described(&applied.changes), ["Typing edit putting \"axb\""]);
    assert_eq!(applied.asks, [Ask::Reveal(at(1, "axb", 2))]);
    assert_eq!(model.text_selection(), Some(caret(1, "axb", 2)));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn typing_over_a_selection_with_a_line_break_replaces_it_splits_and_types_on_in_the_new_block() {
    let mut notebook = FixedNotebook::of(&[(1, "abcd")]);
    let mut model = model_with(caret(1, "abcd", 0));

    let applied = applied(
        &mut model,
        typed(at(1, "abcd", 1), at(1, "abcd", 3), "x\ny"),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        [
            "EndUndoStep",
            "TypingNewWord edit putting \"axd\"",
            "Typing edit putting \"ax\" \"d\"",
            "TypingNewWord edit putting \"yd\"",
            "EndUndoStep"
        ]
    );
    assert_eq!(model.text_selection(), Some(caret(51, "yd", 1)));
}

#[test]
fn typing_over_the_one_line_break_between_two_blocks_joins_them() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (1, "cd")]);
    let mut model = model_with(caret(2, "cd", 0));

    let applied = applied(
        &mut model,
        typed(at(1, "ab", 2), at(2, "cd", 0), ""),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        ["Deleting edit putting \"abcd\""]
    );
    assert_eq!(model.text_selection(), Some(caret(1, "abcd", 2)));
}

#[test]
fn typing_at_the_caret_a_format_action_set_types_in_that_format_and_keeps_it_at_the_new_caret() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    applied(
        &mut model,
        Action::Named(NamedAction::ToggleFormat(Formats::BOLD)),
        &mut notebook,
    );

    let applied = applied(
        &mut model,
        typed(at(1, "ab", 1), at(1, "ab", 1), "x"),
        &mut notebook,
    );

    let [notebook_editor::ContentChange::Edit { planned, .. }] = applied.changes.as_slice() else {
        panic!("typing makes one edit, not {:?}", applied.changes);
    };
    let spans = planned.patch.put[0].block.spans();
    assert_eq!(
        spans
            .iter()
            .map(|span| (span.start.get(), span.end.get(), span.formats))
            .collect::<Vec<_>>(),
        [(1, 2, Formats::BOLD)]
    );
    assert_eq!(
        model.typing_formats_at(
            caret(1, "axb", 2),
            &planned.patch.put[0].block,
            TextOffset::START
        ),
        Formats::BOLD
    );
}

#[test]
fn a_join_that_the_note_s_first_block_refuses_leaves_the_selection_as_it_was() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (2, "cd")]);
    let mut model = model_with(caret(2, "cd", 1));

    let applied = applied(
        &mut model,
        typed(at(1, "ab", 2), at(2, "cd", 0), ""),
        &mut notebook,
    );

    assert_eq!(applied.changes, []);
    assert_eq!(applied.asks, []);
    assert_eq!(model.text_selection(), Some(caret(2, "cd", 1)));
}

#[test]
fn typing_from_the_last_loaded_block_reads_the_blocks_beside_it_first() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    notebook.reaches_end = false;
    let mut model = model_with(caret(1, "ab", 1));

    let refused = model.apply(typed(at(1, "ab", 1), at(1, "ab", 1), "x"), &mut notebook);

    assert_eq!(refused, Err(ReadFirst::BlocksBeside(at(1, "ab", 1))));
    assert_eq!(model.text_selection(), Some(caret(1, "ab", 1)));
}

#[test]
fn composing_with_clauses_shows_the_text_in_its_block_and_puts_nothing_in_the_library() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));

    let applied = applied(
        &mut model,
        composing_kana(at(1, "ab", 1), at(1, "ab", 1)),
        &mut notebook,
    );

    assert_eq!(applied.changes, []);
    assert_eq!(applied.asks, [Ask::Reveal(at(1, "aかなb", 7))]);
    assert_eq!(model.text_selection(), Some(caret(1, "aかなb", 7)));
    assert_eq!(shown_text(&model, &notebook).as_deref(), Some("aかなb"));
    let composition = model.composition().expect("a composition is open");
    assert_eq!(composition.in_shown_block(), 1..7);
    assert_eq!(
        composition
            .clauses()
            .iter()
            .map(|clause| (clause.range.start.0, clause.range.end.0, clause.active))
            .collect::<Vec<_>>(),
        [(0, 3, true), (3, 6, false)]
    );
}

#[test]
fn ending_a_composition_puts_its_text_in_as_one_edit_and_keeps_the_input_method_s_selection() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    applied(
        &mut model,
        composing_kana(at(1, "ab", 1), at(1, "ab", 1)),
        &mut notebook,
    );

    let applied = applied(&mut model, Action::EndComposing, &mut notebook);

    assert_eq!(
        described(&applied.changes),
        ["Alone edit putting \"aかなb\""]
    );
    assert_eq!(applied.asks, []);
    assert_eq!(model.composition(), None);
    assert_eq!(model.text_selection(), Some(caret(1, "aかなb", 7)));
}

#[test]
fn finishing_a_composition_the_app_ends_tells_the_platform() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    let nothing_open = applied(&mut model, Action::FinishComposing, &mut notebook);
    applied(
        &mut model,
        composing_kana(at(1, "ab", 1), at(1, "ab", 1)),
        &mut notebook,
    );

    let applied = applied(&mut model, Action::FinishComposing, &mut notebook);

    assert_eq!(nothing_open, Applied::default());
    assert_eq!(
        described(&applied.changes),
        ["Alone edit putting \"aかなb\""]
    );
    assert_eq!(applied.asks, [Ask::EndPlatformComposing]);
}

#[test]
fn text_typed_over_the_whole_composition_goes_in_as_an_undo_step_of_its_own() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    applied(
        &mut model,
        composing_kana(at(1, "ab", 1), at(1, "ab", 1)),
        &mut notebook,
    );

    let applied = applied(
        &mut model,
        typed(at(1, "aかなb", 1), at(1, "aかなb", 7), "漢"),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        ["EndUndoStep", "Typing edit putting \"a漢b\"", "EndUndoStep"]
    );
    assert_eq!(model.composition(), None);
    assert_eq!(model.text_selection(), Some(caret(1, "a漢b", 4)));
}

#[test]
fn text_typed_before_the_composition_goes_in_and_the_composition_stays_open_after_it() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    applied(
        &mut model,
        composing_kana(at(1, "ab", 1), at(1, "ab", 1)),
        &mut notebook,
    );

    let applied = applied(
        &mut model,
        typed(at(1, "aかなb", 0), at(1, "aかなb", 0), "z"),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        [
            "EndUndoStep",
            "TypingNewWord edit putting \"zab\"",
            "EndUndoStep"
        ]
    );
    notebook.blocks[0].block = match &applied.changes[1] {
        notebook_editor::ContentChange::Edit { planned, .. } => planned.patch.put[0].block.clone(),
        other => panic!("typing makes an edit, not {other:?}"),
    };
    assert_eq!(shown_text(&model, &notebook).as_deref(), Some("zaかなb"));
    assert_eq!(model.text_selection(), Some(caret(1, "zaかなb", 8)));
}

#[test]
fn composing_over_a_selection_across_blocks_deletes_it_and_ending_joins_the_two_undo_steps() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (1, "cd")]);
    let mut model = model_with(caret(1, "ab", 1));

    let composed = applied(
        &mut model,
        Action::Compose {
            over: over(at(1, "ab", 1), at(2, "cd", 1)),
            text: "x".to_owned(),
            selection_in_text: input_range(1, 1),
            clauses: Vec::new(),
        },
        &mut notebook,
    );
    assert_eq!(
        described(&composed.changes),
        ["EndUndoStep", "Deleting edit putting \"ad\""]
    );
    let mut notebook = FixedNotebook::of(&[(1, "ad")]);

    let ended = applied(&mut model, Action::EndComposing, &mut notebook);

    assert_eq!(
        described(&ended.changes),
        ["Alone edit putting \"axd\"", "JoinLatestUndoSteps"]
    );
    assert_eq!(model.text_selection(), Some(caret(1, "axd", 2)));
}

#[test]
fn a_platform_selection_keeps_the_typing_format_only_at_the_caret_it_was_set_at() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 1));
    applied(
        &mut model,
        Action::Named(NamedAction::ToggleFormat(Formats::BOLD)),
        &mut notebook,
    );

    let same = applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 1)),
        &mut notebook,
    );
    let held_at_the_same_caret = typed_formats(&model, caret(1, "abc", 1), &notebook);
    let elsewhere = TextSelection {
        anchor: at(1, "abc", 0),
        head: at(1, "abc", 2),
    };
    applied(
        &mut model,
        Action::SelectFromPlatform(elsewhere),
        &mut notebook,
    );

    assert_eq!(same.changes, []);
    assert_eq!(same.asks, []);
    assert_eq!(held_at_the_same_caret, Formats::BOLD);
    assert_eq!(
        typed_formats(&model, caret(1, "abc", 1), &notebook),
        Formats::NONE
    );
    assert_eq!(model.text_selection(), Some(elsewhere));
}

#[test]
fn a_paste_arriving_puts_its_fragment_over_the_selection_as_an_undo_step_of_its_own() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(TextSelection {
        anchor: at(1, "abc", 1),
        head: at(1, "abc", 2),
    });
    let fragment = fragment_from_plain_text("xy").expect("a fragment");

    let applied = applied(
        &mut model,
        Action::PasteArrived(Pasted::Fragment(fragment)),
        &mut notebook,
    );

    assert_eq!(described(&applied.changes), ["Alone edit putting \"axyc\""]);
    assert_eq!(
        applied.asks,
        [
            Ask::Reveal(at(1, "axyc", 3)),
            Ask::TellTextInput(TextInputChange::TextAndSelection)
        ]
    );
    assert_eq!(model.text_selection(), Some(caret(1, "axyc", 3)));
}

#[test]
fn a_cut_written_deletes_the_selection_only_while_it_is_still_the_one_cut() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let cut = TextSelection {
        anchor: at(1, "abc", 0),
        head: at(1, "abc", 2),
    };
    let mut model = model_with(caret(1, "abc", 3));

    let moved_on = applied(&mut model, Action::CutWritten(cut), &mut notebook);
    let mut model = model_with(cut);
    let deleted = applied(&mut model, Action::CutWritten(cut), &mut notebook);

    assert_eq!(moved_on, Applied::default());
    assert_eq!(described(&deleted.changes), ["Alone edit putting \"c\""]);
    assert_eq!(model.text_selection(), Some(caret(1, "c", 0)));
}

#[test]
fn splitting_where_the_next_block_of_the_note_may_not_be_loaded_reads_the_rest_of_the_note() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    notebook.reaches_end = false;
    notebook
        .reads_made
        .push(ReadFirst::BlocksBeside(at(1, "ab", 1)));
    let mut model = model_with(caret(1, "ab", 1));

    let split = model.apply(Action::Named(NamedAction::SplitBlock), &mut notebook);
    let typed_break = model.apply(typed(at(1, "ab", 1), at(1, "ab", 1), "\n"), &mut notebook);

    assert_eq!(split, Err(ReadFirst::RestOfNotes(caret(1, "ab", 1))));
    assert_eq!(typed_break, Err(ReadFirst::RestOfNotes(caret(1, "ab", 1))));
}

#[test]
fn a_platform_selection_at_the_caret_s_own_offset_keeps_the_caret_s_affinity() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let line_end = TextPosition {
        affinity: Affinity::Before,
        ..at(1, "abc", 2)
    };
    let mut model = model_with(TextSelection::caret(line_end));

    applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 2)),
        &mut notebook,
    );

    assert_eq!(model.text_selection(), Some(TextSelection::caret(line_end)));
}

#[test]
fn a_platform_selection_hides_the_toolbar_only_when_it_moves_the_selection() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 1));
    applied(&mut model, Action::ShowToolbar, &mut notebook);

    applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 1)),
        &mut notebook,
    );
    let in_place = model.toolbar();
    applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 2)),
        &mut notebook,
    );

    assert_eq!(in_place, ToolbarShowing::Shown);
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

fn changes_of_typing(text: &str, caret_at: usize, typed_text: &str) -> Vec<String> {
    let mut notebook = FixedNotebook::of(&[(1, text)]);
    let mut model = model_with(caret(1, text, caret_at));
    let here = at(1, text, caret_at);
    let applied = applied(&mut model, typed(here, here, typed_text), &mut notebook);
    described(&applied.changes)
}

#[test]
fn text_typed_with_the_first_letter_of_a_word_is_told_apart_from_the_rest_of_a_word() {
    assert_eq!(
        changes_of_typing("", 0, "a"),
        ["TypingNewWord edit putting \"a\""]
    );
    assert_eq!(
        changes_of_typing("a ", 2, "b"),
        ["TypingNewWord edit putting \"a b\""]
    );
    assert_eq!(
        changes_of_typing("a", 1, " b"),
        ["TypingNewWord edit putting \"a b\""]
    );
    assert_eq!(
        changes_of_typing("a", 1, " "),
        ["Typing edit putting \"a \""]
    );
    assert_eq!(
        changes_of_typing("a", 1, "b "),
        ["Typing edit putting \"ab \""]
    );
}

#[test]
fn a_line_break_typed_starts_an_undo_step_that_the_typing_after_it_joins() {
    assert_eq!(
        changes_of_typing("ab", 1, "\n"),
        ["EndUndoStep", "Typing edit putting \"a\" \"b\""]
    );
}

#[test]
fn a_replacement_the_platform_makes_in_text_already_typed_is_an_undo_step_of_its_own() {
    let mut notebook = FixedNotebook::of(&[(1, "a teh")]);
    let mut model = model_with(caret(1, "a teh", 5));

    let applied = applied(
        &mut model,
        typed(at(1, "a teh", 2), at(1, "a teh", 5), "the"),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        [
            "EndUndoStep",
            "TypingNewWord edit putting \"a the\"",
            "EndUndoStep"
        ]
    );
}

#[test]
fn the_platform_deleting_beside_the_caret_deletes_as_backspace_does() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 2));

    let applied = applied(
        &mut model,
        typed(at(1, "abc", 1), at(1, "abc", 2), ""),
        &mut notebook,
    );

    assert_eq!(
        described(&applied.changes),
        ["Deleting edit putting \"ac\""]
    );
}

#[test]
fn a_platform_selection_ends_the_undo_step_only_when_it_moves_the_caret() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 1));

    let repeated = applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 1)),
        &mut notebook,
    );
    let moved = applied(
        &mut model,
        Action::SelectFromPlatform(caret(1, "abc", 2)),
        &mut notebook,
    );

    assert_eq!(repeated.changes, []);
    assert_eq!(described(&moved.changes), ["EndUndoStep"]);
}

#[test]
fn a_list_marker_typed_starts_a_list_in_one_undo_step_and_tells_the_text_input_after_the_typing() {
    let mut notebook = FixedNotebook::of(&[(1, "-")]);
    let mut model = model_with(caret(1, "-", 1));

    let started = applied(
        &mut model,
        typed(at(1, "-", 1), at(1, "-", 1), " "),
        &mut notebook,
    );

    assert_eq!(
        described(&started.changes),
        [
            "Typing edit putting \"- \"",
            "Alone edit putting \"- \"",
            "Alone edit putting \"\"",
            "JoinLatestUndoSteps"
        ]
    );
    assert!(
        started
            .asks
            .ends_with(&[Ask::Reveal(at(1, "", 0)), Ask::TellTextInputAfterTyping])
    );
}

#[test]
fn ending_the_selection_keeps_composing_text_and_leaves_an_undrawn_caret_after_it() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = model_with(caret(1, "Milk", 4));
    let end = at(1, "Milk", 4);
    applied(&mut model, composing_kana(end, end), &mut notebook);
    let ended = applied(&mut model, Action::EndSelection, &mut notebook);
    assert!(ended.taken);
    assert_eq!(model.composition(), None);
    assert_eq!(ended.changes.len(), 1);
    assert_eq!(ended.asks, [Ask::EndPlatformComposing]);
    assert_eq!(model.text_selection(), Some(caret(1, "Milkかな", 10)));
    assert!(model.selection_ended());
}

#[test]
fn setting_the_selection_where_it_ended_draws_the_caret_again() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = model_with(caret(1, "Milk", 2));
    applied(&mut model, Action::EndSelection, &mut notebook);
    let set = Action::SelectFromPlatform(caret(1, "Milk", 2));
    applied(&mut model, set, &mut notebook);
    assert!(!model.selection_ended());
}

#[test]
fn ending_the_selection_places_no_caret_where_there_is_none() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = InterfaceModel::new();
    let ended = applied(&mut model, Action::EndSelection, &mut notebook);
    assert!(!ended.taken);
    assert_eq!(model.text_selection(), None);
}
