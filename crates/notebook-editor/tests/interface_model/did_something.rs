use notebook_editor::{Action, InterfaceModel, NamedAction, TextRange};
use notebook_model::{Formats, Selection, SelectionEnd};

use super::{FixedNotebook, at, block_id, caret, model_with};

fn does_something(
    model: &mut InterfaceModel,
    action: Action,
    notebook: &mut FixedNotebook,
) -> bool {
    let before = model.clone();
    let applied = model
        .apply(action, notebook)
        .expect("every block it needs is loaded");
    applied.did_something(&before, model)
}

#[test]
fn typing_refused_over_a_note_date_selected_alone_does_nothing() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]).with_note_date_words("1 December");
    let mut model = InterfaceModel::new();
    let note_date = Selection {
        anchor: SelectionEnd::NoteDateStart(block_id(1)),
        head: SelectionEnd::Text(at(1, "Milk", 0)),
    };
    model
        .apply(Action::DragSelection(note_date), &mut notebook)
        .expect("setting the selection reads nothing");
    let start = at(1, "Milk", 0);
    let typed = Action::Type {
        over: TextRange { start, end: start },
        text: "x".to_owned(),
    };

    assert!(!does_something(&mut model, typed, &mut notebook));
    assert_eq!(model.selection(), Some(note_date));
}

#[test]
fn a_selection_the_platform_sets_does_something_only_where_it_differs() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = model_with(caret(1, "Milk", 1));
    let select = |byte| Action::SelectFromPlatform(caret(1, "Milk", byte));

    assert!(!does_something(&mut model, select(1), &mut notebook));
    assert!(does_something(&mut model, select(2), &mut notebook));
}

#[test]
fn bold_at_a_bare_caret_does_something_when_turned_on_and_when_turned_off() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = model_with(caret(1, "Milk", 1));
    let bold = || Action::Named(NamedAction::ToggleFormat(Formats::BOLD));

    assert!(does_something(&mut model, bold(), &mut notebook));
    assert!(does_something(&mut model, bold(), &mut notebook));
}

#[test]
fn asking_to_read_the_clipboard_does_nothing_until_the_paste_arrives() {
    let mut notebook = FixedNotebook::of(&[(1, "Milk")]);
    let mut model = model_with(caret(1, "Milk", 1));

    for paste in [NamedAction::Paste, NamedAction::PasteAndMatchStyle] {
        assert!(!does_something(
            &mut model,
            Action::NamedByKey(paste),
            &mut notebook
        ));
    }
}
