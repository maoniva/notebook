use notebook_editor::{
    Action, Ask, CaretAfterReplacements, ContentChange, Replacement, TextInputChange, TextRange,
    ToolbarShowing,
};
use notebook_model::{Formats, TextSelection};

use super::{FixedNotebook, at, caret, described, model_with};

const TEXT: &str = "I recieve it";

fn word() -> TextSelection {
    TextSelection {
        anchor: at(1, TEXT, 2),
        head: at(1, TEXT, 9),
    }
}

#[test]
fn a_right_click_on_a_misspelled_word_selects_it_and_hides_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, TEXT)]);
    let mut model = model_with(caret(1, TEXT, 0));
    model
        .apply(Action::ShowToolbar, &mut notebook)
        .expect("showing the toolbar reads nothing");

    let applied = model
        .apply(Action::SelectMisspelledWord(word()), &mut notebook)
        .expect("selecting a word reads nothing");

    assert_eq!(model.text_selection(), Some(word()));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
    assert_eq!(applied.changes, [ContentChange::EndUndoStep]);
    assert_eq!(
        applied.asks,
        [Ask::TellTextInput(TextInputChange::Selection)]
    );
}

#[test]
fn a_replacement_keeps_the_formats_of_its_first_character_and_undoes_to_the_selection_before() {
    let bold_and_highlight = Formats::BOLD.with(Formats::HIGHLIGHT);
    let mut notebook = FixedNotebook::of(&[(1, TEXT)]).with_format(1, 2..9, bold_and_highlight);
    let mut model = model_with(word());

    let applied = model
        .apply(
            Action::MakeReplacements {
                replacements: vec![Replacement {
                    over: TextRange {
                        start: word().anchor,
                        end: word().head,
                    },
                    text: "relieve".to_owned(),
                }],
                caret: CaretAfterReplacements::AfterNewText,
                known_to_text_input: false,
            },
            &mut notebook,
        )
        .expect("the block is loaded");

    assert_eq!(
        described(&applied.changes),
        ["Alone edit putting \"I relieve it\""]
    );
    let [ContentChange::Edit { planned, .. }] = applied.changes.as_slice() else {
        panic!("one edit is made");
    };
    let spans: Vec<_> = planned.patch.put[0]
        .block
        .spans()
        .iter()
        .map(|span| (span.start.get(), span.end.get(), span.formats))
        .collect();
    assert_eq!(spans, [(2, 9, bold_and_highlight)]);
    assert_eq!(planned.inverse.selection, word());
    assert_eq!(model.text_selection(), Some(caret(1, "I relieve it", 9)));
    assert_eq!(
        applied.asks,
        [
            Ask::Reveal(at(1, "I relieve it", 9)),
            Ask::TellTextInput(TextInputChange::TextAndSelection),
        ]
    );
}

#[test]
fn replacements_of_typed_text_are_one_undo_step_and_keep_the_caret_in_the_text_around_them() {
    const TYPED: &str = "teh  so";
    let mut notebook = FixedNotebook::of(&[(1, TYPED)]);
    let mut model = model_with(caret(1, TYPED, 5));
    let over = |start, end| TextRange {
        start: at(1, TYPED, start),
        end: at(1, TYPED, end),
    };

    let applied = model
        .apply(
            Action::MakeReplacements {
                replacements: vec![
                    Replacement {
                        over: over(0, 3),
                        text: "Those".to_owned(),
                    },
                    Replacement {
                        over: over(3, 5),
                        text: ". ".to_owned(),
                    },
                ],
                caret: CaretAfterReplacements::KeptInText,
                known_to_text_input: false,
            },
            &mut notebook,
        )
        .expect("the block is loaded");

    assert_eq!(
        described(&applied.changes),
        [
            "Alone edit putting \"teh. so\"",
            "Alone edit putting \"Those. so\"",
            "JoinLatestUndoSteps",
        ]
    );
    assert_eq!(model.text_selection(), Some(caret(1, "Those. so", 7)));
    assert_eq!(
        applied.asks,
        [Ask::TellTextInput(TextInputChange::TextAndSelection)]
    );
}

#[test]
fn a_replacement_the_platform_made_itself_tells_the_text_input_nothing() {
    let mut notebook = FixedNotebook::of(&[(1, TEXT)]);
    let mut model = model_with(word());

    let applied = model
        .apply(
            Action::MakeReplacements {
                replacements: vec![Replacement {
                    over: TextRange {
                        start: word().anchor,
                        end: word().head,
                    },
                    text: "relieve".to_owned(),
                }],
                caret: CaretAfterReplacements::AfterNewText,
                known_to_text_input: true,
            },
            &mut notebook,
        )
        .expect("the block is loaded");

    assert_eq!(
        described(&applied.changes),
        ["Alone edit putting \"I relieve it\""]
    );
    assert_eq!(model.text_selection(), Some(caret(1, "I relieve it", 9)));
    assert_eq!(applied.asks, [Ask::Reveal(at(1, "I relieve it", 9))]);
}
