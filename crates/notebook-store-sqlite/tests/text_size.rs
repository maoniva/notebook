use notebook_store::{Save, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library_path};

fn read_text_size(asker: &mut Asker) -> Option<u32> {
    match asker.ask(StorageRequest::ReadTextSize) {
        Ok(StorageAnswer::TextSize(text_size)) => text_size,
        other => panic!("reading the text size answers with one, not {other:?}"),
    }
}

fn save_text_size(asker: &mut Asker, text_size: u32) {
    let save = Save {
        text_size: Some(text_size),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

#[test]
fn a_new_library_file_holds_no_text_size() {
    let mut asker = Asker::open(&new_library_path());
    assert_eq!(read_text_size(&mut asker), None);
}

#[test]
fn the_text_size_saved_last_reads_back_after_the_file_opens_again() {
    let path = new_library_path();
    let mut asker = Asker::open(&path);
    save_text_size(&mut asker, 20);
    save_text_size(&mut asker, 14);
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(read_text_size(&mut asker), Some(14));
}

#[test]
fn a_save_without_a_text_size_keeps_the_saved_one() {
    let mut asker = Asker::open(&new_library_path());
    save_text_size(&mut asker, 22);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::default())),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(read_text_size(&mut asker), Some(22));
}
