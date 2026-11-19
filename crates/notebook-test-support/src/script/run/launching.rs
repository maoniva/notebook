use std::path::Path;

use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::DefaultTextSize;

const RANDOM_SEED: u64 = 32;

pub(super) fn launched_app(
    library_path: &Path,
    launched_at: Time,
    default_text_size: DefaultTextSize,
    recorded: &RecordedStorage,
) -> Result<NotebookApp, String> {
    let storage = start_storage_thread()
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    let app = NotebookApp::new(
        recorded.link(storage)?,
        library_path.to_path_buf(),
        launched_at,
        RANDOM_SEED,
    );
    Ok(match default_text_size {
        DefaultTextSize::Pixels(default_text_size) => app.with_default_text_size(default_text_size),
        DefaultTextSize::TheApps => app,
    })
}
