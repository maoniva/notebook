use notebook_editor::{
    Action, InterfaceModel, NamedAction, NoteListShows, ReadFirst, SearchMode, ToolbarShowing,
};
use notebook_model::{Id, NotebookId, Time};

use super::{FixedNotebook, caret, model_with};

fn notebook(number: u8) -> NotebookId {
    NotebookId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [200 + number; 10],
    ))
}

#[test]
fn switching_notebooks_reads_the_other_first_then_lets_go_of_the_selection_and_the_toolbar() {
    let mut fixed = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1)).with_current_notebook(notebook(1));
    model
        .apply(Action::ShowToolbar, &mut fixed)
        .expect("showing the toolbar reads nothing");
    let before = model.clone();

    let refused = model.apply(Action::SwitchNotebook(notebook(2)), &mut fixed);

    assert_eq!(refused, Err(ReadFirst::Notebook(notebook(2))));
    assert_eq!(model, before);
    fixed.reads_made.push(ReadFirst::Notebook(notebook(2)));
    let applied = model
        .apply(Action::SwitchNotebook(notebook(2)), &mut fixed)
        .expect("the other notebook was read");
    assert!(applied.taken);
    assert_eq!(model.current_notebook(), Some(notebook(2)));
    assert_eq!(model.text_selection(), None);
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn switching_to_the_current_notebook_does_nothing() {
    let mut fixed = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1)).with_current_notebook(notebook(1));
    let before = model.clone();
    let applied = model
        .apply(Action::SwitchNotebook(notebook(1)), &mut fixed)
        .expect("nothing is read");
    assert!(!applied.taken);
    assert_eq!(model, before);
}

#[test]
fn the_notebook_view_has_the_keyboards_focus_until_the_shell_says_it_moved_off() {
    let mut fixed = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));
    assert!(model.notebook_view_focused());
    let applied = model
        .apply(Action::FocusNotebookView(false), &mut fixed)
        .expect("nothing is read");
    assert!(applied.taken);
    assert!(!model.notebook_view_focused());
    assert_eq!(model.text_selection(), Some(caret(1, "ab", 1)));
}

fn showing_recently_deleted(fixed: &mut FixedNotebook) -> InterfaceModel {
    let mut model = model_with(caret(1, "ab", 1)).with_current_notebook(notebook(1));
    assert_eq!(model.note_list_shows(), NoteListShows::Notes);
    let applied = model
        .apply(Action::Named(NamedAction::ShowRecentlyDeleted), fixed)
        .expect("nothing is read");
    assert!(applied.taken);
    assert_eq!(model.note_list_shows(), NoteListShows::RecentlyDeleted);
    assert_eq!(model.text_selection(), Some(caret(1, "ab", 1)));
    model
}

#[test]
fn the_note_list_shows_recently_deleted_until_show_notes_goes_back() {
    let mut fixed = FixedNotebook::of(&[(1, "ab")]);
    let mut model = showing_recently_deleted(&mut fixed);
    let applied = model
        .apply(Action::Named(NamedAction::ShowNotes), &mut fixed)
        .expect("nothing is read");
    assert!(applied.taken);
    assert_eq!(model.note_list_shows(), NoteListShows::Notes);
}

#[test]
fn switching_notebooks_and_a_new_note_go_back_to_the_notes() {
    let mut fixed = FixedNotebook::of(&[(1, "ab")]);
    let mut model = showing_recently_deleted(&mut fixed);
    fixed.reads_made.push(ReadFirst::Notebook(notebook(2)));
    model
        .apply(Action::SwitchNotebook(notebook(2)), &mut fixed)
        .expect("the other notebook was read");
    assert_eq!(model.note_list_shows(), NoteListShows::Notes);

    let mut model = showing_recently_deleted(&mut fixed);
    model
        .apply(Action::Named(NamedAction::NewNote), &mut fixed)
        .expect("a new note reads nothing here");
    assert_eq!(model.note_list_shows(), NoteListShows::Notes);
}

#[test]
fn switching_notebooks_leaves_search_mode_with_search_text_and_without() {
    for text in ["", "ferry"] {
        let mut fixed = FixedNotebook::of(&[(1, "Ferry")]);
        let mut model = model_with(caret(1, "Ferry", 1)).with_current_notebook(notebook(1));
        for action in [
            Action::Named(NamedAction::StartSearch),
            Action::Search(text.to_owned()),
        ] {
            model
                .apply(action, &mut fixed)
                .expect("a search reads nothing");
        }
        assert_eq!(model.search_mode(), SearchMode::On);
        fixed.reads_made.push(ReadFirst::Notebook(notebook(2)));
        model
            .apply(Action::SwitchNotebook(notebook(2)), &mut fixed)
            .expect("the other notebook was read");
        assert_eq!(model.search_mode(), SearchMode::Off);
        assert_eq!(model.search_text(), "");
    }
}
