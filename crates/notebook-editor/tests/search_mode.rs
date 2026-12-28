use notebook_editor::{Action, InterfaceModel, NamedAction, NoteListShows, SearchMode};

use crate::interface_model::{FixedNotebook, apply};

fn searching_for(text: &str) -> InterfaceModel {
    let mut model = InterfaceModel::new();
    apply(
        &mut model,
        NamedAction::StartSearch,
        &mut FixedNotebook::of(&[]),
    )
    .expect("starting a search reads nothing");
    change(&mut model, Action::Search(text.to_owned()));
    model
}

fn change(model: &mut InterfaceModel, action: Action) {
    model
        .apply(action, &mut FixedNotebook::of(&[]))
        .expect("a search reads nothing");
}

fn mode_and_text(model: &InterfaceModel) -> (SearchMode, &str) {
    (model.search_mode(), model.search_text())
}

#[test]
fn search_mode_is_off_at_launch_and_on_once_search_starts_with_no_search_text() {
    assert_eq!(mode_and_text(&InterfaceModel::new()), (SearchMode::Off, ""));
    assert_eq!(mode_and_text(&searching_for("")), (SearchMode::On, ""));
}

#[test]
fn emptying_the_search_text_stays_in_search_mode_and_leaving_it_empties_the_search_text() {
    let mut model = searching_for("ferry");
    change(&mut model, Action::Search(String::new()));
    assert_eq!(mode_and_text(&model), (SearchMode::On, ""));
    change(&mut model, Action::Search("ferry".to_owned()));
    change(&mut model, Action::LeaveSearch);
    assert_eq!(mode_and_text(&model), (SearchMode::Off, ""));
}

#[test]
fn a_new_note_and_recently_deleted_leave_search_mode() {
    for action in [NamedAction::NewNote, NamedAction::ShowRecentlyDeleted] {
        let mut model = searching_for("ferry");
        apply(&mut model, action, &mut FixedNotebook::of(&[(1, "Ferry")]))
            .expect("the notebook is loaded whole");
        assert_eq!(mode_and_text(&model), (SearchMode::Off, ""));
    }
}

#[test]
fn starting_a_search_goes_back_from_recently_deleted_to_the_notes_with_no_search_text() {
    let mut model = InterfaceModel::new();
    for action in [NamedAction::ShowRecentlyDeleted, NamedAction::StartSearch] {
        apply(&mut model, action, &mut FixedNotebook::of(&[]))
            .expect("the note list's own actions read nothing");
    }
    assert_eq!(model.note_list_shows(), NoteListShows::Notes);
    assert_eq!(mode_and_text(&model), (SearchMode::On, ""));
}
