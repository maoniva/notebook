use std::path::Path;

use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{BlocksLaidOutInAFrame, DefaultTextSize};

const RANDOM_SEED: u64 = 32;

/// What the scene sets of the app it launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppSettings {
    pub default_text_size: DefaultTextSize,
    pub blocks_laid_out_in_a_frame: BlocksLaidOutInAFrame,
}

pub(super) fn launched_app(
    library_path: &Path,
    launched_at: Time,
    settings: AppSettings,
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
    let app = match settings.default_text_size {
        DefaultTextSize::Pixels(default_text_size) => app.with_default_text_size(default_text_size),
        DefaultTextSize::TheApps => app,
    };
    Ok(match settings.blocks_laid_out_in_a_frame {
        BlocksLaidOutInAFrame::Every => app.with_blocks_laid_out_in_a_frame(usize::MAX),
        BlocksLaidOutInAFrame::Blocks(amount) => app.with_blocks_laid_out_in_a_frame(amount),
        BlocksLaidOutInAFrame::TheApps => app,
    })
}
