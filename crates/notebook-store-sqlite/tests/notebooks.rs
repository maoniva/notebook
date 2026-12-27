use notebook_model::{NotebookId, Time};
use notebook_store::{
    Content, ContentId, LaunchPlace, LaunchRequest, LaunchedNotebook, NotebookSummary,
    NotebookToPut, Save, SavedChoices, StorageAnswer, StorageRequest, StoreError,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, fixed_id, new_library, note_blocks, note_to_put, notebook_id,
    notebook_save, without_settings,
};

fn other_notebook(number: u32) -> NotebookId {
    NotebookId::new(fixed_id(1, number))
}

const fn launch_request(notebook: Option<NotebookId>) -> LaunchRequest {
    LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order: None,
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
        note_order: notebook_model::NoteOrder::Written,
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

#[test]
fn a_renamed_notebook_is_listed_by_its_new_name() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let renamed = NotebookToPut {
        id: other_notebook(2),
        name: "Accounts".to_owned(),
        created: Time::from_unix_millis(CREATED),
    };
    save(
        &mut asker,
        Save {
            notebooks: vec![renamed],
            ..Save::default()
        },
    );
    let names: Vec<String> = launch(&mut asker, None)
        .notebooks
        .into_iter()
        .map(|notebook| notebook.name)
        .collect();
    assert_eq!(names, ["Accounts", "archive", "Journal"]);
}

#[test]
fn a_notebook_named_as_another_in_another_case_is_refused() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let clashing = NotebookToPut {
        id: other_notebook(3),
        name: "JOURNAL".to_owned(),
        created: Time::from_unix_millis(CREATED),
    };
    let answer = asker.ask(StorageRequest::Save(Box::new(Save {
        notebooks: vec![clashing],
        ..Save::default()
    })));
    let Err(StoreError::Database(error)) = answer else {
        panic!("a notebook named as another is refused by the database: {answer:?}");
    };
    assert_eq!(
        error.to_string(),
        "UNIQUE constraint failed: notebooks.name"
    );
    let names: Vec<String> = launch(&mut asker, None)
        .notebooks
        .into_iter()
        .map(|notebook| notebook.name)
        .collect();
    assert_eq!(names, ["archive", "Journal", "Work"]);
}

#[test]
fn removing_a_notebook_removes_its_notes_and_the_current_notebook_choice() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let choices = SavedChoices {
        note_order: notebook_model::NoteOrder::Written,
        dates_read_as_relative: false,
        current_notebook: Some(other_notebook(1)),
    };
    save(
        &mut asker,
        Save {
            choices: Some(choices),
            ..Save::default()
        },
    );
    save(
        &mut asker,
        Save {
            notebooks_to_remove: vec![other_notebook(1)],
            ..Save::default()
        },
    );
    let launched = launch(&mut asker, None);
    assert_eq!(
        launched.notebooks,
        [
            summary(notebook_id(), "Journal", 2),
            summary(other_notebook(2), "Work", 0),
        ]
    );
    assert_eq!(launched.name, "Journal");
    assert_eq!(
        asker.ask(StorageRequest::ReadChoices),
        Ok(StorageAnswer::Choices(Some(SavedChoices {
            current_notebook: None,
            ..choices
        })))
    );
    assert_eq!(
        asker.ask(StorageRequest::ReadAtLaunch(launch_request(Some(
            other_notebook(1)
        )))),
        Err(StoreError::UnknownNotebook)
    );
}

#[test]
fn a_save_that_removes_the_notebook_it_carries_the_viewport_anchor_of_removes_it() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let anchor = notebook_store::ViewportAnchorToSave {
        notebook: other_notebook(1),
        block: crate::support::block_id(100),
        distance_below_viewport_top: 40,
        height_above_in_note: None,
    };
    save(
        &mut asker,
        Save {
            viewport_anchor: Some(anchor),
            notebooks_to_remove: vec![other_notebook(1)],
            ..Save::default()
        },
    );
    let names: Vec<String> = launch(&mut asker, None)
        .notebooks
        .into_iter()
        .map(|notebook| notebook.name)
        .collect();
    assert_eq!(names, ["Journal", "Work"]);
}

#[test]
fn renaming_a_notebook_keeps_the_time_it_was_made() {
    let mut asker = Asker::open_new();
    three_notebooks(&mut asker);
    let renamed = NotebookToPut {
        id: other_notebook(2),
        name: "Accounts".to_owned(),
        created: Time::from_unix_millis(CREATED + 90_000),
    };
    save(
        &mut asker,
        Save {
            notebooks: vec![renamed],
            ..Save::default()
        },
    );
    let stored = asker
        .in_part_work(|transaction| {
            transaction.read_content(ContentId::Notebook(other_notebook(2)))
        })
        .expect("read");
    assert_eq!(
        stored.content,
        Some(Content::Notebook(without_settings(NotebookToPut {
            id: other_notebook(2),
            name: "Accounts".to_owned(),
            created: Time::from_unix_millis(CREATED),
        })))
    );
}
