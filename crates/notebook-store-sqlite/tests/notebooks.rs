use notebook_model::{NotebookId, Time};
use notebook_store::{
    LaunchRequest, LaunchedNotebook, NotebookSummary, NotebookToPut, Save, SavedChoices,
    StorageAnswer, StorageRequest, StoreError,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, fixed_id, new_library, note_blocks, note_to_put, notebook_id,
    notebook_save,
};

fn other_notebook(number: u32) -> NotebookId {
    NotebookId::new(fixed_id(1, number))
}

fn launch_request(notebook: Option<NotebookId>) -> LaunchRequest {
    LaunchRequest {
        notebook,
        environment: ENVIRONMENT,
        blocks_before: 5,
        blocks_after: 5,
        now: Time::from_unix_millis(CREATED + 5000),
    }
}

fn launch(asker: &mut Asker, notebook: Option<NotebookId>) -> LaunchedNotebook {
    match asker.ask(StorageRequest::ReadAtLaunch(launch_request(notebook))) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

/// "Journal" with two notes, "archive" with one note and "Work" with none, written in that order.
fn three_notebooks(asker: &mut Asker) {
    let mut written = notebook_save(2, 2);
    for (number, name) in [(1, "archive"), (2, "Work")] {
        written.notebooks.push(NotebookToPut {
            id: other_notebook(number),
            name: name.to_owned(),
            created: Time::from_unix_millis(CREATED),
        });
    }
    let mut archived = note_to_put(10);
    archived.notebook = other_notebook(1);
    written.notes.push(archived);
    written.blocks.extend(note_blocks(10, &["filed away"], 100));
    save(asker, written);
}

fn summary(id: NotebookId, name: &str, note_count: u64) -> NotebookSummary {
    NotebookSummary {
        id,
        name: name.to_owned(),
        note_count,
    }
}

#[test]
fn the_launch_read_lists_every_notebook_by_name_without_case_and_opens_the_first() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let launched = launch(&mut asker, None);
    assert_eq!(
        launched.notebooks,
        [
            summary(other_notebook(1), "archive", 1),
            summary(notebook_id(), "Journal", 2),
            summary(other_notebook(2), "Work", 0),
        ]
    );
    assert_eq!(launched.id, other_notebook(1));
    assert_eq!(launched.name, "archive");
    assert_eq!(launched.notes.len(), 1);
    assert_eq!(launched.blocks.len(), 1);
}

#[test]
fn a_read_naming_a_notebook_opens_it_with_its_own_notes() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let launched = launch(&mut asker, Some(notebook_id()));
    assert_eq!(launched.name, "Journal");
    assert_eq!(launched.notes.len(), 2);
    let empty = launch(&mut asker, Some(other_notebook(2)));
    assert_eq!(empty.name, "Work");
    assert_eq!(empty.notes, []);
    assert_eq!(empty.viewport_anchor, None);
}

#[test]
fn a_read_naming_a_notebook_the_file_does_not_hold_is_refused() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    assert_eq!(
        asker.ask(StorageRequest::ReadAtLaunch(launch_request(Some(
            other_notebook(9)
        )))),
        Err(StoreError::UnknownNotebook)
    );
}

#[test]
fn the_current_notebook_saved_on_the_device_opens_at_the_next_launch() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    three_notebooks(&mut asker);
    let choices = SavedChoices {
        dates_read_as_relative: false,
        current_notebook: Some(other_notebook(2)),
    };
    save(
        &mut asker,
        Save {
            choices: Some(choices),
            ..Save::default()
        },
    );
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(
        asker.ask(StorageRequest::ReadChoices),
        Ok(StorageAnswer::Choices(Some(choices)))
    );
    assert_eq!(launch(&mut asker, None).name, "Work");
}
