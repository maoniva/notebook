use notebook_model::Time;
use notebook_store::{
    LaunchPlace, LaunchRequest, RequestNumber, StorageAnswer, StorageRequest, StoreError,
};
use notebook_store_sqlite::start_storage_thread;

use crate::support::{ENVIRONMENT, new_library, notebook_save};

const fn launch_request() -> LaunchRequest {
    LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order: None,
        notebook: None,
        environment: ENVIRONMENT,
        blocks_before: 1,
        blocks_after: 1,
        now: Time::from_unix_millis(0),
    }
}

#[test]
fn requests_are_sent_without_waiting_and_answered_in_order_with_their_numbers() {
    let storage = start_storage_thread().expect("the storage thread starts");
    assert_eq!(storage.try_reply(), None);
    let library = new_library();
    let requests = [
        (
            RequestNumber(7),
            StorageRequest::ReadAtLaunch(launch_request()),
        ),
        (
            RequestNumber(8),
            StorageRequest::Open(library.to_path_buf()),
        ),
        (
            RequestNumber(3),
            StorageRequest::Save(Box::new(notebook_save(2, 2))),
        ),
        (RequestNumber(9), StorageRequest::Save(Box::default())),
        (RequestNumber(10), StorageRequest::Close),
    ];
    for (number, request) in requests {
        storage
            .send(number, request)
            .expect("the storage thread takes requests");
    }
    let mut replies = Vec::new();
    while let Some(reply) = storage.wait_for_reply() {
        replies.push((reply.request_number, reply.answer));
    }
    assert_eq!(
        replies,
        [
            (RequestNumber(7), Err(StoreError::NotOpen)),
            (RequestNumber(8), Ok(StorageAnswer::Opened)),
            (RequestNumber(3), Ok(StorageAnswer::Saved)),
            (RequestNumber(9), Ok(StorageAnswer::Saved)),
            (RequestNumber(10), Ok(StorageAnswer::Closed)),
        ]
    );
    assert_eq!(
        storage
            .send(RequestNumber(11), StorageRequest::Close)
            .map_err(|ended| ended.to_string()),
        Err("the storage thread has ended".to_owned())
    );
}

#[test]
fn the_storage_thread_wakes_the_caller_once_when_asked_and_after_every_reply() {
    let storage = start_storage_thread().expect("the storage thread starts");
    let wakes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&wakes);
    storage.wake_on_reply(notebook_store::ReplyWake::new(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 1);
    let library = new_library();
    for (number, request) in [
        (
            RequestNumber(1),
            StorageRequest::Open(library.to_path_buf()),
        ),
        (RequestNumber(2), StorageRequest::ReadSettings),
        (RequestNumber(3), StorageRequest::Close),
    ] {
        storage
            .send(number, request)
            .expect("the storage thread takes requests");
    }
    while storage.wait_for_reply().is_some() {}

    assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 4);
}
