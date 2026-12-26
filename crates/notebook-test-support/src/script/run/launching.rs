use std::path::{Path, PathBuf};

use host_contract::{EmojiFont, EmojiFontSizing};
use stored_images::StoredImages;

use host_test::TestKeyStore;
use interface_kit::LayersOff;
use notebook_app::{KeyStoreServices, NotebookApp};
use notebook_model::Time;
use notebook_store_sqlite::{start_storage_thread, start_storage_thread_with_file_parts};
use notebook_sync::SYNC_FILE_PART;
use notebook_sync_contract::SyncStatus;

use crate::sync_harness::DeviceEngine;

use notebook_store::{Save, ViewportAnchorToSave};

use crate::generated_library::write_library_file;
use crate::layer_checks::LayerChecks;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::system_font_stand_in::{place_stand_in, stand_in_files};
use crate::script::scene::{
    BlocksLaidOutInAFrame, DefaultTextSize, SidebarsAtFirstLaunch, SystemFont,
};
use crate::script::scene::{HostKind, Scene};
use crate::script::scripted_sync::ScriptedSync;
use crate::script::steps::SavedAnchor;

const RANDOM_SEED: u64 = 32;

const SEEDS_OF_ONE_LAUNCH: u64 = 1 << 8;

const SUBSET_OF_LINUX_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppSettings {
    pub launched_at: Time,
    pub default_text_size: DefaultTextSize,
    pub blocks_laid_out_in_a_frame: BlocksLaidOutInAFrame,
    pub sidebars_at_first_launch: SidebarsAtFirstLaunch,
    pub system_font: SystemFont,
    pub layers_off: LayersOff,
    pub launches_before: u64,
}

impl AppSettings {
    pub(super) fn beside(library_path: &Path, scene: &Scene) -> Result<Self, String> {
        if scene.system_font == SystemFont::StandIn {
            place_stand_in(library_path)?;
        }
        Ok(Self {
            launched_at: scene.launched_at,
            default_text_size: scene.default_text_size,
            blocks_laid_out_in_a_frame: scene.blocks_laid_out_in_a_frame,
            sidebars_at_first_launch: scene.sidebars_at_first_launch,
            system_font: scene.system_font,
            layers_off: scene.layers_off,
            launches_before: 0,
        })
    }
}

pub(super) enum LaunchedSync<'a> {
    Nothing,
    Device(&'a mut DeviceSync),
    Scripted(&'a mut Option<ScriptedSync>),
}

impl<'a> LaunchedSync<'a> {
    pub(super) const fn chosen(
        device: Option<&'a mut DeviceSync>,
        scripted_wanted: bool,
        scripted: &'a mut Option<ScriptedSync>,
    ) -> Self {
        match (device, scripted_wanted) {
            (Some(device), _) => Self::Device(device),
            (None, true) => Self::Scripted(scripted),
            (None, false) => Self::Nothing,
        }
    }
}

pub(super) fn launched_app(
    library_path: &Path,
    settings: AppSettings,
    recorded: &RecordedStorage,
    sync: LaunchedSync<'_>,
) -> Result<NotebookApp, String> {
    let cannot_start = |error: std::io::Error| format!("the storage thread cannot start: {error}");
    let device_seed = match &sync {
        LaunchedSync::Device(sync) => u64::from(sync.seed),
        LaunchedSync::Nothing | LaunchedSync::Scripted(_) => 0,
    };
    let random_seed = RANDOM_SEED + device_seed + settings.launches_before * SEEDS_OF_ONE_LAUNCH;
    let (storage, engine_end) = match sync {
        LaunchedSync::Nothing => (start_storage_thread().map_err(cannot_start)?, None),
        LaunchedSync::Device(sync) => {
            let (storage, part_work) =
                start_storage_thread_with_file_parts(vec![SYNC_FILE_PART]).map_err(cannot_start)?;
            let (engine, end) = DeviceEngine::new(part_work, sync.seed);
            sync.engine = Some(engine);
            (storage, Some(end))
        }
        LaunchedSync::Scripted(scripted) => {
            let (storage, part_work) =
                start_storage_thread_with_file_parts(Vec::new()).map_err(cannot_start)?;
            let (engine, end) = ScriptedSync::new(part_work);
            *scripted = Some(engine);
            (storage, Some(end))
        }
    };
    let app = NotebookApp::new(
        recorded.link(storage),
        library_path.to_path_buf(),
        settings.launched_at,
        random_seed,
    )
    .with_emoji_font(&EmojiFont {
        file: PathBuf::from(SUBSET_OF_LINUX_EMOJI_FONT),
        sizing: EmojiFontSizing::TextSize,
    })
    .with_actions_applied_kept()
    .with_layers_off(settings.layers_off);
    let app = match settings.system_font {
        SystemFont::StandIn => app.with_system_font_files(&stand_in_files(library_path)),
        SystemFont::None => app,
    };
    let app = match engine_end {
        Some(end) => app
            .with_sync_engine(end)
            .with_key_store_services(KeyStoreServices::of_tests()),
        None => app,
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

/// A device of a script of several devices: its seed, its key store until its host is given it, and its engine,
/// made anew at each launch.
#[derive(Debug)]
pub struct DeviceSync {
    pub seed: u8,
    pub key_store: Option<TestKeyStore>,
    pub engine: Option<DeviceEngine>,
    pub last_round_statuses: Vec<SyncStatus>,
}

impl super::ScriptRun {
    pub(in crate::script) fn launch_again(
        &mut self,
        anchor: Option<SavedAnchor>,
    ) -> Result<(), String> {
        if let Some(anchor) = anchor {
            let notebook = self.names.notebook_to_save_an_anchor_for()?;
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
        self.app_settings.launches_before += 1;
        let scripted_wanted = self.scripted_sync.is_some();
        let sync =
            LaunchedSync::chosen(self.sync.as_mut(), scripted_wanted, &mut self.scripted_sync);
        let app = launched_app(&self.library_path, self.app_settings, &self.storage, sync)?;
        self.requests.clear();
        self.last_refresh_drew = None;
        self.last_outcome = None;
        self.pointer_shape = None;
        self.layer_checks = self.layer_checks.as_ref().map(LayerChecks::launched_again);
        self.clipboard.forget_requests();
        self.spell_checker.forget_requests();
        self.host.launch_again(app)
    }
}

/// Where a run is made: the host it runs under, the folder of the stored images it compares frames with, and whether
/// it checks the layer groups of each frame, where its host can (`docs/design/scripts.md`, "The layer checks").
#[derive(Clone, Copy, Debug)]
pub struct RunPlace<'a> {
    pub host: HostKind,
    pub stored_images: &'a StoredImages,
    pub checks_layers: bool,
}

impl<'a> RunPlace<'a> {
    /// The place of a script's run, whose layer groups are checked.
    #[must_use]
    pub const fn of_a_script(host: HostKind, stored_images: &'a StoredImages) -> Self {
        Self {
            host,
            stored_images,
            checks_layers: true,
        }
    }
}
