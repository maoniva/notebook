use notebook_store::{Save, SavedWindowPlace, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library_path};

fn read_window_place(asker: &mut Asker) -> Option<SavedWindowPlace> {
    match asker.ask(StorageRequest::ReadWindowPlace) {
        Ok(StorageAnswer::WindowPlace(place)) => place,
        other => panic!("storage answers with the window's place, not {other:?}"),
    }
}

fn save_window_place(asker: &mut Asker, place: SavedWindowPlace) {
    let save = Save {
        window_place: Some(place),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

#[test]
fn a_new_library_file_holds_no_window_place() {
    let mut asker = Asker::open(&new_library_path());
    assert_eq!(read_window_place(&mut asker), None);
}

#[test]
fn a_saved_window_place_is_read_back_after_reopening() {
    let path = new_library_path();
    let mut asker = Asker::open(&path);
    save_window_place(
        &mut asker,
        SavedWindowPlace {
            width: 900,
            height: 700,
            position: Some((-40, 25)),
            maximised: false,
        },
    );
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(
        read_window_place(&mut asker),
        Some(SavedWindowPlace {
            width: 900,
            height: 700,
            position: Some((-40, 25)),
            maximised: false,
        })
    );
}

#[test]
fn a_later_save_replaces_the_window_place() {
    let mut asker = Asker::open(&new_library_path());
    save_window_place(
        &mut asker,
        SavedWindowPlace {
            width: 900,
            height: 700,
            position: Some((10, 20)),
            maximised: false,
        },
    );
    save_window_place(
        &mut asker,
        SavedWindowPlace {
            width: 640,
            height: 480,
            position: None,
            maximised: true,
        },
    );
    assert_eq!(
        read_window_place(&mut asker),
        Some(SavedWindowPlace {
            width: 640,
            height: 480,
            position: None,
            maximised: true,
        })
    );
}
