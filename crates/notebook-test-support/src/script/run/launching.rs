use std::path::{Path, PathBuf};

use host_contract::{EmojiFont, EmojiFontSizing};

use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::{start_storage_thread, start_storage_thread_with_file_parts};
use notebook_sync::{SYNC_FILE_PART, SyncAccess};

use crate::sync_harness::DeviceEngine;

use notebook_store::{Save, ViewportAnchorToSave};

use crate::generated_library::write_library_file;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::HostKind;
use crate::script::scene::{BlocksLaidOutInAFrame, DefaultTextSize, SidebarsAtFirstLaunch};
use crate::script::scripted_engine::ScriptedEngine;
use crate::script::steps::SavedAnchor;

const RANDOM_SEED: u64 = 32;

const SUBSET_OF_LINUX_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

#[derive(Clone, Debug)]
pub(super) struct AppSettings {
    pub launched_at: Time,
    pub default_text_size: DefaultTextSize,
    pub blocks_laid_out_in_a_frame: BlocksLaidOutInAFrame,
    pub sidebars_at_first_launch: SidebarsAtFirstLaunch,
    pub scripted_engine: Option<ScriptedEngine>,
}

pub(super) fn launched_app(
    library_path: &Path,
    settings: &AppSettings,
    recorded: &RecordedStorage,
    sync: Option<&mut DeviceSync>,
) -> Result<NotebookApp, String> {
    let cannot_start = |error: std::io::Error| format!("the storage thread cannot start: {error}");
    let (storage, engine_end) = match sync {
        None => (start_storage_thread().map_err(cannot_start)?, None),
        Some(sync) => {
            let (storage, part_work) =
                start_storage_thread_with_file_parts(vec![SYNC_FILE_PART]).map_err(cannot_start)?;
            let (engine, end) = DeviceEngine::new(sync.access.clone(), part_work, sync.seed);
            sync.engine = Some(engine);
            (storage, Some(end))
        }
    };
    let app = NotebookApp::new(
        recorded.link(storage),
        library_path.to_path_buf(),
        settings.launched_at,
        RANDOM_SEED,
    )
    .with_emoji_font(&EmojiFont {
        file: PathBuf::from(SUBSET_OF_LINUX_EMOJI_FONT),
        sizing: EmojiFontSizing::TextSize,
    });
    let app = match (engine_end, settings.scripted_engine.as_ref()) {
        (Some(end), _) => app.with_sync_engine(end),
        (None, Some(scripted)) => app.with_sync_engine(scripted.app_end()),
        (None, None) => app,
    };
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

/// A device of a script of several devices: its access to the library, and its engine, made anew at each launch.
#[derive(Debug)]
pub struct DeviceSync {
    pub access: SyncAccess,
    pub seed: u8,
    pub engine: Option<DeviceEngine>,
}

impl super::ScriptRun {
    pub(in crate::script) fn launch_again(
        &mut self,
        anchor: Option<SavedAnchor>,
    ) -> Result<(), String> {
        if let Some(anchor) = anchor {
            let notebook = self
                .names
                .notebook()
                .ok_or("the library has no notebook to save a viewport anchor for")?;
            let save = Save {
                viewport_anchor: Some(ViewportAnchorToSave {
                    notebook,
                    block: self.names.block(anchor.block)?,
                    distance_below_viewport_top: anchor.distance_below_viewport_top,
                    height_above_in_note: None,
                }),
                ..Save::default()
            };
            write_library_file(save, &self.library_path)
                .map_err(|error| format!("the viewport anchor cannot be saved: {error}"))?;
        }
        let app = launched_app(
            &self.library_path,
            &self.app_settings,
            &self.storage,
            self.sync.as_mut(),
        )?;
        self.requests.clear();
        self.last_refresh_drew = None;
        self.last_outcome = None;
        self.pointer_shape = None;
        self.clipboard.forget_requests();
        self.host.launch_again(app)
    }
}

/// Where a run is made: the host it runs under, and the folder of the stored images it compares frames with.
#[derive(Clone, Copy, Debug)]
pub struct RunPlace<'a> {
    pub host: HostKind,
    pub stored_images: &'a Path,
}
