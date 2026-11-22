use notebook_store::{Save, SavedSidebar, SavedSidebars, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library};

fn read_sidebars(asker: &mut Asker) -> Option<SavedSidebars> {
    match asker.ask(StorageRequest::ReadSidebars) {
        Ok(StorageAnswer::Sidebars(sidebars)) => sidebars,
        other => panic!("storage answers with the sidebars, not {other:?}"),
    }
}

fn save_sidebars(asker: &mut Asker, sidebars: SavedSidebars) {
    let save = Save {
        sidebars: Some(sidebars),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

const NOTES_OPEN_AT_300: SavedSidebars = SavedSidebars {
    notes: SavedSidebar {
        open: true,
        width: 300,
    },
    info: SavedSidebar {
        open: false,
        width: 230,
    },
};

#[test]
fn a_new_library_file_holds_no_sidebars() {
    let mut asker = Asker::open_new();
    assert_eq!(read_sidebars(&mut asker), None);
}

#[test]
fn saved_sidebars_are_read_back_after_reopening_and_a_later_save_replaces_them() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    save_sidebars(&mut asker, NOTES_OPEN_AT_300);
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(read_sidebars(&mut asker), Some(NOTES_OPEN_AT_300));
    let both_open = SavedSidebars {
        info: SavedSidebar {
            open: true,
            width: 480,
        },
        ..NOTES_OPEN_AT_300
    };
    save_sidebars(&mut asker, both_open);
    assert_eq!(read_sidebars(&mut asker), Some(both_open));
}
