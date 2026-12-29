use notebook_library::OpenLibrary;
use notebook_model::{Id, NoteId, NotebookId, Time};
use notebook_store::{ChangeNumber, Content, ContentId, NoteToPut, RemoteChange, RemoteItem, Save};
use notebook_test_support::{NoReceipt, ScratchFolder, notes_of_lines};

use crate::support::{library_opened_with, notebook_to_put};

const NOW: Time = Time::from_unix_millis(1_800_000_000_000);

fn library_with_the_first_note_moved_to_work(
    folder: &ScratchFolder,
    mut content: Save,
) -> (OpenLibrary, NotebookId) {
    let work = notebook_to_put(2, "Work");
    let moved = content.notes[0].id;
    "Journal".clone_into(&mut content.notebooks[0].name);
    content.notebooks.push(work.clone());
    let mut library = library_opened_with(content, folder, NOW);
    assert!(library.move_note(moved, work.id, NOW));
    (library, work.id)
}

fn write_alone(library: &mut OpenLibrary, item: RemoteItem) {
    let change = RemoteChange {
        items: vec![item],
        receipt: Box::new(NoReceipt),
    };
    let written = library.write_remote_change(change, None, NOW);
    library.apply_remote(&written, None);
    assert_eq!(written.refused, []);
}

fn note_counts(library: &OpenLibrary) -> Vec<(String, u64)> {
    let notebooks = library.notebooks().into_iter();
    notebooks
        .map(|notebook| (notebook.name, notebook.note_count))
        .collect()
}

#[test]
fn a_note_moved_and_not_saved_yet_stays_counted_in_its_new_notebook_as_a_change_of_another_note_comes()
 {
    let folder = ScratchFolder::new("tests/count-of-a-moved-note").expect("a folder");
    let content = notes_of_lines(&["Monday", "Tuesday"]);
    let (mut library, work) = library_with_the_first_note_moved_to_work(&folder, content);

    let brought = NoteToPut {
        id: NoteId::new(Id::from_bytes([5; 16])),
        notebook: work,
        created: NOW,
        modified: NOW,
        written: None,
        deleted: None,
    };
    let put = Some(Content::Note(brought));
    write_alone(
        &mut library,
        RemoteItem::alone(ContentId::Note(brought.id), put, None, false),
    );

    assert_eq!(
        note_counts(&library),
        [("Journal".to_owned(), 1), ("Work".to_owned(), 2)]
    );
}

#[test]
fn a_note_moved_and_not_saved_yet_stays_in_its_new_notebook_as_the_removal_of_one_of_its_blocks_comes()
 {
    let folder = ScratchFolder::new("tests/moved-note-losing-a-block").expect("a folder");
    let content = notes_of_lines(&["Monday\nFerry", "Tuesday"]);
    let removed = content.blocks[1].block.id();
    let (mut library, _) = library_with_the_first_note_moved_to_work(&folder, content);

    let read_change_number = Some(ChangeNumber(6));
    write_alone(
        &mut library,
        RemoteItem::alone(ContentId::Block(removed), None, read_change_number, false),
    );

    assert_eq!(
        note_counts(&library),
        [("Journal".to_owned(), 1), ("Work".to_owned(), 1)]
    );
}
