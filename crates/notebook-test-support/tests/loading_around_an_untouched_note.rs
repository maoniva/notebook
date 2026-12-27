use notebook_editing::{Edit, plan_edit};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Id, NoteId, NoteOrder, TextPosition, TextSelection, Time};
use notebook_store::PlaceRequest;
use notebook_test_support::{ScratchFolder, notes_of_lines};

use crate::support::library_opened_with;

const NOW: Time = Time::from_unix_millis(1_800_000_000_000);

fn loaded_texts(library: &OpenLibrary) -> Vec<&str> {
    let blocks = library.loaded_run().blocks.iter();
    blocks.map(|held| held.block.text()).collect()
}

fn text_at_place(library: &OpenLibrary) -> Option<&str> {
    let block = library.block_at_place()?;
    let mut blocks = library.loaded_run().blocks.iter();
    let held = blocks.find(|held| held.block.id() == block)?;
    Some(held.block.text())
}

#[test]
fn the_block_at_a_place_in_an_untouched_note_is_named_only_when_it_is_loaded() {
    let folder = ScratchFolder::new("tests/around-an-untouched-note").expect("a folder");
    let mut library = library_opened_with(notes_of_lines(&["Eggs"]), &folder, NOW);
    let untouched_note = NoteId::new(Id::from_bytes([9; 16]));
    let add_note = Edit::AddNote {
        note: untouched_note,
        block: BlockId::new(Id::from_bytes([8; 16])),
    };
    let saved_block = library.loaded_run().blocks[0].block.id();
    let caret = TextSelection::caret(TextPosition::start_of(saved_block));
    let planned = plan_edit(&add_note, library.loaded_run(), caret).expect("a note is added");
    library.apply(&planned.patch, NOW);
    let load_around = |library: &mut OpenLibrary, blocks_after| {
        library.load_around(PlaceRequest {
            note: untouched_note,
            order: 0,
            blocks_before: 5,
            blocks_after,
            note_order: NoteOrder::Written,
        });
        library.wait_for_replies();
    };

    load_around(&mut library, 5);
    assert_eq!(loaded_texts(&library), ["Eggs", ""]);
    assert_eq!(text_at_place(&library), Some(""));

    load_around(&mut library, 1);
    assert_eq!(loaded_texts(&library), ["Eggs"]);
    assert_eq!(text_at_place(&library), Some("Eggs"));
}
