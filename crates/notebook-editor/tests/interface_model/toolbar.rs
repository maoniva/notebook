use notebook_editor::{Action, CaretMovement, InterfaceModel, NamedAction, ToolbarShowing};
use notebook_model::{Formats, Selection};

use super::{FixedNotebook, at, model_with};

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

fn word() -> Selection {
    Selection {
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
    let mut model = model_with(Selection::caret(at(1, "ab cd", 0)));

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
