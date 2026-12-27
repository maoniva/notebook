use notebook_editing::{Edit, plan_edit};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Id, NoteId, NoteOrder, TextPosition, TextSelection, Time};
use notebook_store::{FingerprintedTextLayoutEnvironment, LaunchRequest, NoteBlock, PlaceRequest};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{ScratchFolder, make_library_file, notes_of_lines};

const NOW: Time = Time::from_unix_millis(1_800_000_000_000);

fn library_of_one_note(folder: &ScratchFolder) -> OpenLibrary {
    let path = folder.path().join("library.sqlite");
    make_library_file(notes_of_lines(&["Eggs"]), &path).expect("the library file");
    let mut library = OpenLibrary::open(start_storage_thread().expect("storage"), path);
    library.read_at_launch(LaunchRequest {
        notebook: None,
        note_order: None,
        environment: FingerprintedTextLayoutEnvironment {
            text_width: 640,
            text_size: 17,
            layout_fingerprint: *b"untouche",
        },
        blocks_before: 10,
        blocks_after: 10,
        now: NOW,
    });
    library.wait_for_replies();
    library
}

fn loaded(library: &OpenLibrary) -> Vec<BlockId> {
    let blocks = library.loaded_run().blocks.iter();
    blocks.map(|held: &NoteBlock| held.block.id()).collect()
}

#[test]
fn the_block_at_a_place_in_an_untouched_note_is_named_only_when_it_is_loaded() {
    let folder = ScratchFolder::new("tests/around-an-untouched-note").expect("a folder");
    let mut library = library_of_one_note(&folder);
    let saved_block = loaded(&library)[0];
    let untouched_note = NoteId::new(Id::from_bytes([9; 16]));
    let untouched_block = BlockId::new(Id::from_bytes([8; 16]));
    let add_note = Edit::AddNote {
        note: untouched_note,
        block: untouched_block,
    };
    let caret = TextSelection::caret(TextPosition::start_of(saved_block));
    let planned = plan_edit(&add_note, library.loaded_run(), caret).expect("a note is added");
    library.apply(&planned.patch, NOW);
    let mut load_around = |blocks_after| {
        library.load_around(PlaceRequest {
            note: untouched_note,
            order: 0,
            blocks_before: 5,
            blocks_after,
            note_order: NoteOrder::Written,
        });
        library.wait_for_replies();
        (loaded(&library), library.block_at_place())
    };

    assert_eq!(
        load_around(5),
        (vec![saved_block, untouched_block], Some(untouched_block))
    );
    assert_eq!(load_around(1), (vec![saved_block], Some(saved_block)));
}
