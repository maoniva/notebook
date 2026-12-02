use std::path::{Path, PathBuf};

use host_contract::{EmojiFont, EmojiFontSizing};

use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{BlocksLaidOutInAFrame, DefaultTextSize, SidebarsAtFirstLaunch};

const RANDOM_SEED: u64 = 32;

const SUBSET_OF_LINUX_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppSettings {
    pub default_text_size: DefaultTextSize,
    pub blocks_laid_out_in_a_frame: BlocksLaidOutInAFrame,
    pub sidebars_at_first_launch: SidebarsAtFirstLaunch,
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
        recorded.link(storage),
        library_path.to_path_buf(),
        launched_at,
        RANDOM_SEED,
    )
    .with_emoji_font(&EmojiFont {
        file: PathBuf::from(SUBSET_OF_LINUX_EMOJI_FONT),
        sizing: EmojiFontSizing::TextSize,
    });
    let app = match settings.default_text_size {
        DefaultTextSize::Pixels(default_text_size) => app.with_default_text_size(default_text_size),
        DefaultTextSize::TheApps => app,
    };
    let app = match settings.sidebars_at_first_launch {
        SidebarsAtFirstLaunch::Closed => {
            app.with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default())
        }
        SidebarsAtFirstLaunch::TheApps => app,
    };
    Ok(match settings.blocks_laid_out_in_a_frame {
        BlocksLaidOutInAFrame::Every => app.with_blocks_laid_out_in_a_frame(usize::MAX),
        BlocksLaidOutInAFrame::Blocks(amount) => app.with_blocks_laid_out_in_a_frame(amount),
        BlocksLaidOutInAFrame::TheApps => app,
    })
}
