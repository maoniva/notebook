use std::path::Path;

use notebook_model::{NotebookSummary, Time};
use notebook_settings::StoredSettings;
use notebook_store::{
    FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest, RequestNumber,
    SavedWindowPlace, StorageAnswer, StorageRequest,
};
use notebook_store_sqlite::start_storage_thread;

/// What a library file holds, read through storage beside the app that may have it open. What is not saved yet is
/// not in the file.
#[derive(Debug, Default)]
pub struct LibraryFileContent {
    /// Every notebook, by name without regard to case.
    pub notebooks: Vec<NotebookSummary>,
    /// Every row of the settings' tables.
    pub settings: StoredSettings,
    /// The window's place, once one is saved.
    pub window_place: Option<SavedWindowPlace>,
}

pub fn read_library_file(path: &Path) -> Result<LibraryFileContent, String> {
    let storage = start_storage_thread()
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    let launch = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: FingerprintedTextLayoutEnvironment {
            text_width: 400,
            text_size: 13,
            layout_fingerprint: [0; 8],
        },
        blocks_before: 0,
        blocks_after: 0,
        now: Time::from_unix_millis(0),
    };
    let requests = [
        StorageRequest::Open(path.to_path_buf()),
        StorageRequest::ReadAtLaunch(launch),
        StorageRequest::ReadSettings,
        StorageRequest::ReadWindowPlace,
        StorageRequest::Close,
    ];
    let mut content = LibraryFileContent::default();
    for (number, request) in (1..).zip(requests) {
        storage
            .send(RequestNumber(number), request)
            .map_err(|_ended| "the storage thread ended".to_owned())?;
        let reply = storage.wait_for_reply().ok_or("the storage thread ended")?;
        match reply.answer {
            Ok(StorageAnswer::ReadAtLaunch(Some(launched))) => {
                content.notebooks = launched.notebooks;
            }
            Ok(StorageAnswer::Settings(settings)) => content.settings = settings,
            Ok(StorageAnswer::WindowPlace(place)) => content.window_place = place,
            Ok(_) => {}
            Err(error) => return Err(format!("the library file cannot be read: {error}")),
        }
    }
    Ok(content)
}
