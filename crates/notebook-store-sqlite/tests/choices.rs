use notebook_store::{Save, SavedChoices, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library};

fn read_choices(asker: &mut Asker) -> Option<SavedChoices> {
    match asker.ask(StorageRequest::ReadChoices) {
        Ok(StorageAnswer::Choices(choices)) => choices,
        other => panic!("storage answers with the choices, not {other:?}"),
    }
}

fn save_choices(asker: &mut Asker, choices: SavedChoices) {
    let save = Save {
        choices: Some(choices),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

#[test]
fn a_new_library_file_holds_no_choices() {
    let mut asker = Asker::open_new();
    assert_eq!(read_choices(&mut asker), None);
}

#[test]
fn saved_choices_are_read_back_after_reopening_and_a_later_save_replaces_them() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let relative = SavedChoices {
        dates_read_as_relative: true,
        current_notebook: None,
    };
    save_choices(&mut asker, relative);
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(read_choices(&mut asker), Some(relative));
    let full = SavedChoices {
        dates_read_as_relative: false,
        current_notebook: None,
    };
    save_choices(&mut asker, full);
    assert_eq!(read_choices(&mut asker), Some(full));
}
