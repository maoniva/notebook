use notebook_model::Time;
use notebook_store::{LaunchRequest, RequestNumber, StorageAnswer, StorageRequest, StoreError};
use notebook_store_sqlite::start_storage_thread;

use crate::support::{ENVIRONMENT, new_library_path, notebook_save};

const fn launch_request() -> LaunchRequest {
    LaunchRequest {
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
    let requests = [
        (
            RequestNumber(7),
            StorageRequest::ReadAtLaunch(launch_request()),
        ),
        (RequestNumber(8), StorageRequest::Open(new_library_path())),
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
