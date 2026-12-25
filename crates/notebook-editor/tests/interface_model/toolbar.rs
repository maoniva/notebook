use notebook_editor::{
    Action, Ask, CaretMovement, InterfaceModel, NamedAction, OpenSidebars, ToolbarShowing,
};
use notebook_model::{Formats, TextSelection};

use super::{FixedNotebook, apply, at, caret, model_with};

fn toolbar_after(model: &mut InterfaceModel, action: &Action) -> ToolbarShowing {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    model
        .apply(Action::ShowToolbar, &mut notebook)
        .expect("showing the toolbar reads nothing");
    while let Err(read) = model.apply(action.clone(), &mut notebook) {
        notebook.reads_made.push(read);
    }
    model.toolbar()
}

fn word() -> TextSelection {
    TextSelection {
        anchor: at(1, "ab cd", 3),
        head: at(1, "ab cd", 5),
    }
}

#[test]
fn a_key_that_moves_the_caret_hides_the_toolbar() {
    let showing = [
        NamedAction::Move(CaretMovement::Left),
        NamedAction::Extend(CaretMovement::Right),
        NamedAction::SelectAll,
        NamedAction::Delete(CaretMovement::Left),
    ]
    .map(|named| toolbar_after(&mut model_with(word()), &Action::NamedByKey(named)));

    assert_eq!(showing, [ToolbarShowing::Hidden; 4]);
}

#[test]
fn a_key_that_moves_the_caret_hides_the_toolbar_even_where_it_cannot_move() {
    let mut model = model_with(TextSelection::caret(at(1, "ab cd", 0)));

    let showing = toolbar_after(
        &mut model,
        &Action::NamedByKey(NamedAction::Move(CaretMovement::Left)),
    );

    assert_eq!(showing, ToolbarShowing::Hidden);
}

#[test]
fn a_key_that_formats_keeps_the_toolbar() {
    let showing = toolbar_after(
        &mut model_with(word()),
        &Action::NamedByKey(NamedAction::ToggleFormat(Formats::BOLD)),
    );

    assert_eq!(showing, ToolbarShowing::Shown);
}

#[test]
fn select_all_from_a_control_keeps_the_toolbar() {
    let showing = toolbar_after(
        &mut model_with(word()),
        &Action::Named(NamedAction::SelectAll),
    );

    assert_eq!(showing, ToolbarShowing::Shown);
}

#[test]
fn lifting_a_list_item_leaves_the_toolbar_as_it_was() {
    let showing = toolbar_after(
        &mut model_with(word()),
        &Action::LiftListItem(super::block_id(1)),
    );

    assert_eq!(showing, ToolbarShowing::Shown);
}

#[test]
fn showing_the_edit_menu_hides_the_toolbar_and_asks_for_the_menu() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 0));
    model
        .apply(Action::ShowToolbar, &mut notebook)
        .expect("showing the toolbar reads nothing");
    assert_eq!(model.toolbar(), ToolbarShowing::Shown);

    let applied = apply(&mut model, NamedAction::ShowEditMenu, &mut notebook);

    assert_eq!(
        applied.map(|applied| applied.asks),
        Ok(vec![Ask::ShowEditMenu])
    );
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn cancel_hides_the_toolbar_and_keeps_the_selection() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let selection = TextSelection {
        anchor: at(1, "abc", 0),
        head: at(1, "abc", 2),
    };
    let mut model = model_with(selection);
    model
        .apply(Action::ShowToolbar, &mut notebook)
        .expect("showing the toolbar reads nothing");

    let cancelled = apply(&mut model, NamedAction::Cancel, &mut notebook);

    assert_eq!(cancelled.map(|applied| applied.taken), Ok(true));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
    assert_eq!(model.text_selection(), Some(selection));
}

#[test]
fn cancel_with_the_toolbar_hidden_and_no_sidebar_open_is_not_taken() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 1)).with_open_sidebars(OpenSidebars::default());

    let cancelled = apply(&mut model, NamedAction::Cancel, &mut notebook);

    assert_eq!(cancelled.map(|applied| applied.taken), Ok(false));
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}
