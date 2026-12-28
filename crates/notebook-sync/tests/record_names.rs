use notebook_model::{BlockId, Id, NoteId, NotebookId};
use notebook_store::ContentId;
use notebook_sync::{content_of_record_name, record_kind, record_name};

const BLOCK_BYTES: [u8; 16] = [
    0x01, 0x90, 0xa4, 0xb2, 0x6c, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
];

#[test]
fn a_record_is_named_after_its_kind_and_its_id() {
    let id = Id::from_bytes(BLOCK_BYTES);
    let block = ContentId::Block(BlockId::new(id));
    assert_eq!(
        record_name(block),
        "block.0190a4b2-6c00-7000-8000-000000000001"
    );
    assert_eq!(record_kind(block), "block");
    assert_eq!(
        record_name(ContentId::Note(NoteId::new(id))),
        "note.0190a4b2-6c00-7000-8000-000000000001"
    );
    assert_eq!(record_kind(ContentId::Note(NoteId::new(id))), "note");
    assert_eq!(
        record_name(ContentId::Notebook(NotebookId::new(id))),
        "notebook.0190a4b2-6c00-7000-8000-000000000001"
    );
    assert_eq!(
        record_kind(ContentId::Notebook(NotebookId::new(id))),
        "notebook"
    );
}

#[test]
fn the_librarys_settings_are_one_record_of_one_name_in_every_library() {
    let name = "settings.00000000-0000-0000-0000-000000000000";
    assert_eq!(record_name(ContentId::LibrarySettings), name);
    assert_eq!(record_kind(ContentId::LibrarySettings), "settings");
    assert_eq!(
        content_of_record_name(name),
        Some(ContentId::LibrarySettings)
    );
}

#[test]
fn the_librarys_ignored_words_are_one_record_of_one_name_in_every_library() {
    let name = "ignoredwords.00000000-0000-0000-0000-000000000000";
    assert_eq!(record_name(ContentId::IgnoredWords), name);
    assert_eq!(record_kind(ContentId::IgnoredWords), "ignoredwords");
    assert_eq!(content_of_record_name(name), Some(ContentId::IgnoredWords));
}

#[test]
fn a_record_name_gives_back_what_it_names() {
    let id = Id::from_bytes(BLOCK_BYTES);
    for content in [
        ContentId::Notebook(NotebookId::new(id)),
        ContentId::Note(NoteId::new(id)),
        ContentId::Block(BlockId::new(id)),
    ] {
        assert_eq!(content_of_record_name(&record_name(content)), Some(content));
    }
}

#[test]
fn a_name_not_made_by_this_client_names_nothing() {
    for name in [
        "",
        "block.",
        "page.0190a4b2-6c00-7000-8000-000000000001",
        "block.0190A4B2-6C00-7000-8000-000000000001",
        "block.0190a4b26c0070008000000000000001",
        "block.0190a4b2-6c00-7000-8000-0000000000012",
        "block.0190a4b2-6c00-7000-8000-00000000000g",
        "block.0190a4b2+6c00-7000-8000-000000000001",
        "settings.0190a4b2-6c00-7000-8000-000000000001",
        "ignoredwords.0190a4b2-6c00-7000-8000-000000000001",
    ] {
        assert_eq!(content_of_record_name(name), None, "{name}");
    }
}
