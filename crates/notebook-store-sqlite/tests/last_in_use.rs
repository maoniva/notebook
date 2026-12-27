use notebook_model::Time;
use notebook_store::{Save, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library};

pub fn read_last_in_use(asker: &mut Asker) -> Option<Time> {
    match asker.ask(StorageRequest::ReadLastInUse) {
        Ok(StorageAnswer::LastInUse(last_in_use)) => last_in_use,
        other => panic!("storage answers when the app was last in use, not {other:?}"),
    }
}

fn save_last_in_use(asker: &mut Asker, unix_millis: i64) {
    let save = Save {
        last_in_use: Some(Time::from_unix_millis(unix_millis)),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

#[test]
fn a_new_library_file_holds_no_time_the_app_was_last_in_use() {
    let mut asker = Asker::open_new();
    assert_eq!(read_last_in_use(&mut asker), None);
}

#[test]
fn when_the_app_was_last_in_use_is_read_back_after_reopening_and_a_later_save_replaces_it() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    save_last_in_use(&mut asker, 1_795_348_800_000);
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(
        read_last_in_use(&mut asker),
        Some(Time::from_unix_millis(1_795_348_800_000))
    );
    save_last_in_use(&mut asker, 1_795_348_500_000);
    assert_eq!(
        read_last_in_use(&mut asker),
        Some(Time::from_unix_millis(1_795_348_500_000))
    );
}

#[test]
fn a_save_that_does_not_say_when_the_app_was_in_use_keeps_the_time_saved_before() {
    let mut asker = Asker::open_new();
    save_last_in_use(&mut asker, 1_795_348_800_000);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::default())),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(
        read_last_in_use(&mut asker),
        Some(Time::from_unix_millis(1_795_348_800_000))
    );
}
