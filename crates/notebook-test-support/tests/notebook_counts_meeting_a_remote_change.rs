use notebook_model::{Id, NoteId, NotebookId, Time};
use notebook_store::{
    Content, ContentId, NoteToPut, NotebookToPut, RemoteChange, RemoteItem, Save,
};
use notebook_test_support::{NoReceipt, ScratchFolder};

use crate::support::library_opened_with;

const NOW: Time = Time::from_unix_millis(10);

fn notebook(number: u8, name: &str) -> NotebookToPut {
    NotebookToPut {
        id: NotebookId::new(Id::from_bytes([number; 16])),
        name: name.to_owned(),
        created: Time::from_unix_millis(1),
    }
}

fn note(number: u8, notebook: &NotebookToPut) -> NoteToPut {
    NoteToPut {
        id: NoteId::new(Id::from_bytes([number; 16])),
        notebook: notebook.id,
        created: Time::from_unix_millis(1),
        modified: Time::from_unix_millis(1),
        written: None,
        deleted: None,
    }
}

#[test]
fn a_note_moved_and_not_saved_yet_stays_counted_in_its_new_notebook_as_a_change_of_another_note_comes()
 {
    let folder = ScratchFolder::new("tests/count-of-a-moved-note").expect("a folder");
    let (journal, work) = (notebook(1, "Journal"), notebook(2, "Work"));
    let (moved, stays) = (note(3, &journal), note(4, &journal));
    let library_content = Save {
        notebooks: vec![journal.clone(), work.clone()],
        notes: vec![moved, stays],
        ..Save::default()
    };
    let mut library = library_opened_with(library_content, &folder, NOW);
    assert!(library.move_note(moved.id, work.id, NOW));

    let brought = note(5, &work);
    let change = RemoteChange {
        items: vec![RemoteItem::alone(
            ContentId::Note(brought.id),
            Some(Content::Note(brought)),
            None,
            false,
        )],
        receipt: Box::new(NoReceipt),
    };
    let written = library.write_remote_change(change, None, NOW);
    library.apply_remote(&written, None);

    let counts: Vec<(String, u64)> = library
        .notebooks()
        .into_iter()
        .map(|notebook| (notebook.name, notebook.note_count))
        .collect();
    assert_eq!(counts, [("Journal".to_owned(), 1), ("Work".to_owned(), 2)]);
}
