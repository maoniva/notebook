use std::path::{Path, PathBuf};

use host_contract::{EmojiFont, EmojiFontSizing};

use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{BlocksLaidOutInAFrame, DefaultTextSize};

const RANDOM_SEED: u64 = 32;

/// A few emoji of Noto Color Emoji, the colour emoji font of Linux, which every script's app draws emoji in, so that a
/// script's frames do not depend on the fonts of the machine it runs on.
const TEST_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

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
        recorded.link(storage),
        library_path.to_path_buf(),
        launched_at,
        RANDOM_SEED,
    )
    .with_emoji_font(&EmojiFont {
        file: PathBuf::from(TEST_EMOJI_FONT),
        sizing: EmojiFontSizing::TextSize,
    });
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
