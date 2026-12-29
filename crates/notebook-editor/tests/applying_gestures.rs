use host_contract::PointerButton;
use notebook_editor::{
    Action, Applied, Ask, ContentChange, InterfaceModel, NamedAction, TextInputChange,
    ToolbarShowing,
};
use notebook_model::{Formats, Indent, Kind, TextPosition, TextSelection};

use crate::interface_model::{
    FixedNotebook, apply, at, block_id, caret, described, model_with, typed_formats,
};

const fn from_to(anchor: TextPosition, head: TextPosition) -> TextSelection {
    TextSelection { anchor, head }
}

fn put_kinds(changes: &[ContentChange]) -> Vec<Vec<Kind>> {
    changes
        .iter()
        .filter_map(|change| match change {
            ContentChange::Edit { planned, .. } => Some(
                planned
                    .patch
                    .put
                    .iter()
                    .map(|put| put.block.kind())
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn a_press_over_characters_sets_the_selection_ends_the_undo_step_and_shows_no_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model = model_with(caret(1, "ab cd", 0));
    let _ = apply(
        &mut model,
        NamedAction::ToggleFormat(Formats::BOLD),
        &mut notebook,
    );

    let applied = model.apply(
        Action::Press {
            selection: from_to(at(1, "ab cd", 3), at(1, "ab cd", 5)).into(),
            button: PointerButton::Primary,
        },
        &mut notebook,
    );

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            changes: vec![ContentChange::EndUndoStep],
            setting_changes: Vec::new(),
            asks: vec![Ask::TellTextInput(TextInputChange::Selection)],
        })
    );
    assert_eq!(
        model.text_selection(),
        Some(from_to(at(1, "ab cd", 3), at(1, "ab cd", 5)))
    );
    assert_eq!(
        typed_formats(&model, caret(1, "ab cd", 0), &notebook),
        Formats::NONE
    );
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

fn model_with_toolbar_shown(
    selection: TextSelection,
    notebook: &mut FixedNotebook,
) -> InterfaceModel {
    let mut model = model_with(selection);
    model
        .apply(Action::ShowToolbar, notebook)
        .expect("showing the toolbar reads nothing");
    model
}

#[test]
fn a_press_that_leaves_a_caret_hides_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model =
        model_with_toolbar_shown(from_to(at(1, "ab cd", 0), at(1, "ab cd", 2)), &mut notebook);

    let _ = model.apply(
        Action::Press {
            selection: caret(1, "ab cd", 4).into(),
            button: PointerButton::Primary,
        },
        &mut notebook,
    );

    assert_eq!(model.text_selection(), Some(caret(1, "ab cd", 4)));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn a_press_with_shift_that_grows_the_selection_keeps_a_shown_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model =
        model_with_toolbar_shown(from_to(at(1, "ab cd", 0), at(1, "ab cd", 2)), &mut notebook);

    let _ = model.apply(
        Action::Press {
            selection: from_to(at(1, "ab cd", 0), at(1, "ab cd", 4)).into(),
            button: PointerButton::Primary,
        },
        &mut notebook,
    );

    assert_eq!(model.toolbar(), ToolbarShowing::Shown);
}

#[test]
fn a_right_click_press_puts_the_caret_there_and_hides_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model =
        model_with_toolbar_shown(from_to(at(1, "ab cd", 0), at(1, "ab cd", 2)), &mut notebook);

    let applied = model.apply(
        Action::Press {
            selection: caret(1, "ab cd", 4).into(),
            button: PointerButton::Secondary,
        },
        &mut notebook,
    );

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            changes: vec![ContentChange::EndUndoStep],
            setting_changes: Vec::new(),
            asks: vec![Ask::TellTextInput(TextInputChange::Selection)],
        })
    );
    assert_eq!(model.text_selection(), Some(caret(1, "ab cd", 4)));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn releasing_a_press_over_characters_shows_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model = model_with(from_to(at(1, "ab cd", 0), at(1, "ab cd", 2)));

    let applied = model.apply(Action::ReleasePress { after_drag: false }, &mut notebook);

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            ..Applied::default()
        })
    );
    assert_eq!(model.toolbar(), ToolbarShowing::Shown);
}

#[test]
fn releasing_a_press_at_a_caret_shows_nothing_and_is_not_taken() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model = model_with(caret(1, "ab cd", 2));

    let applied = model.apply(Action::ReleasePress { after_drag: false }, &mut notebook);

    assert_eq!(applied, Ok(Applied::default()));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn a_drag_moves_the_selection_ends_the_undo_step_and_asks_nothing() {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    let mut model = model_with(caret(1, "ab cd", 0));

    let applied = model.apply(
        Action::DragSelection(from_to(at(1, "ab cd", 0), at(1, "ab cd", 4)).into()),
        &mut notebook,
    );

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            changes: vec![ContentChange::EndUndoStep],
            setting_changes: Vec::new(),
            ..Applied::default()
        })
    );
    assert_eq!(
        model.text_selection(),
        Some(from_to(at(1, "ab cd", 0), at(1, "ab cd", 4)))
    );
}

#[test]
fn a_checkbox_click_checks_its_item_as_the_key_does_and_keeps_the_selection() {
    let unchecked = Kind::Checkbox { checked: false };
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (1, "cd")]).with_kind(1, unchecked);
    let mut clicked = model_with(caret(2, "cd", 1));
    let mut keyed = model_with(caret(1, "ab", 1));

    let click = clicked
        .apply(Action::ToggleCheckedAt(block_id(1)), &mut notebook)
        .expect("the item is loaded");
    let key =
        apply(&mut keyed, NamedAction::ToggleChecked, &mut notebook).expect("the item is loaded");

    assert_eq!(click.changes[0], ContentChange::EndUndoStep);
    assert_eq!(
        described(&click.changes[1..]),
        ["Alone edit putting \"ab\""]
    );
    assert_eq!(
        put_kinds(&click.changes),
        [[Kind::Checkbox { checked: true }]]
    );
    assert_eq!(put_kinds(&click.changes), put_kinds(&key.changes));
    assert_eq!(
        click.asks,
        [Ask::TellTextInput(TextInputChange::TextAndSelection)]
    );
    assert_eq!(clicked.text_selection(), Some(caret(2, "cd", 1)));
}

#[test]
fn a_click_on_a_block_that_is_not_a_checkbox_list_item_is_not_taken() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));

    let applied = model.apply(Action::ToggleCheckedAt(block_id(1)), &mut notebook);

    assert_eq!(applied, Ok(Applied::default()));
}

fn bullet_list() -> FixedNotebook {
    FixedNotebook::of(&[(1, "a"), (1, "b"), (1, "c")])
        .with_kind(1, Kind::Bullet)
        .with_kind(2, Kind::Bullet)
        .with_kind(3, Kind::Bullet)
}

#[test]
fn dropping_a_lifted_list_item_moves_it_as_one_edit_and_lets_go_of_it() {
    let mut notebook = bullet_list();
    let mut model = model_with(caret(3, "c", 1));
    let _ = model.apply(Action::LiftListItem(block_id(1)), &mut notebook);
    let lifted = model.dragged_list_item();

    let applied = model
        .apply(
            Action::DropListItem {
                gap: 2,
                indent: Indent::new(0).expect("an indent"),
            },
            &mut notebook,
        )
        .expect("the list is loaded");

    assert_eq!(lifted, Some(block_id(1)));
    assert_eq!(
        described(&applied.changes),
        ["EndUndoStep", "Alone edit putting \"a\""]
    );
    assert_eq!(
        applied.asks,
        [Ask::TellTextInput(TextInputChange::TextAndSelection)]
    );
    assert_eq!(model.dragged_list_item(), None);
}

#[test]
fn a_list_item_dropped_where_it_started_only_ends_the_undo_step_and_is_not_taken() {
    let mut notebook = bullet_list();
    let mut model = model_with(caret(3, "c", 1));
    let _ = model.apply(Action::LiftListItem(block_id(1)), &mut notebook);

    let applied = model.apply(
        Action::DropListItem {
            gap: 0,
            indent: Indent::new(0).expect("an indent"),
        },
        &mut notebook,
    );

    assert_eq!(
        applied,
        Ok(Applied {
            taken: false,
            changes: vec![ContentChange::EndUndoStep],
            setting_changes: Vec::new(),
            asks: Vec::new(),
        })
    );
    assert_eq!(model.dragged_list_item(), None);
}

#[test]
fn a_list_item_put_back_is_let_go_of() {
    let mut notebook = bullet_list();
    let mut model = model_with(caret(3, "c", 1));
    let _ = model.apply(Action::LiftListItem(block_id(2)), &mut notebook);

    let applied = model.apply(Action::PutBackListItem, &mut notebook);

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            ..Applied::default()
        })
    );
    assert_eq!(model.dragged_list_item(), None);
}
