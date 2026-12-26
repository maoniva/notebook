use drawing_skia::{LayerGroupDrawing, MemoryLimit};
use geometry::{Scale, Size};
use host_contract::{HostState, TimeZoneOffsets};
use interface_kit::{LayerKind, LayersOff};
use notebook_model::Time;

use crate::script::Failure;
use crate::script::block_lines::{BlockLine, read_block_line};
use crate::script::launch_time::utc_time;
use crate::script::run::CountingStart;
use crate::script::words::{Values, Word, match_phrase};
use crate::script::written_library::{
    DEFAULT_NOTEBOOK_NAME, WrittenBlock, WrittenNote, WrittenNoteDates, WrittenNotebooks,
};

mod device_places;
mod devices;
mod hosts;
mod launch_conditions;
mod layers_off;
mod library;
mod settings;
mod steps_ahead;
pub(in crate::script) mod system_font_stand_in;

use device_places::{DevicePlace, check_device_places};
use devices::read_devices;
pub use hosts::HostKind;
use hosts::read_hosts;
use launch_conditions::LaunchCondition;
pub use library::SceneLibrary;
use library::{named_or_written_library, read_library, read_page};
pub use settings::{SettingLine, StoredBySettingLine, read_device_before_colon};
use settings::{check_setting_lines, is_setting_line_on_a_device};

/// Everything a script sets before its first step.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub library: SceneLibrary,
    pub hosts: Vec<HostKind>,
    pub app_area: Size,
    pub scale: Scale,
    pub launched_at: Time,
    pub default_text_size: DefaultTextSize,
    pub blocks_laid_out_in_a_frame: BlocksLaidOutInAFrame,
    pub sidebars_at_first_launch: SidebarsAtFirstLaunch,
    pub system_font: SystemFont,
    /// The kinds of layer the kit declares none of.
    pub layers_off: LayersOff,
    /// How the host draws the layer groups of its frames.
    pub layer_group_drawing: LayerGroupDrawing,
    pub memory_limit: MemoryLimit,
    pub first_step_line: usize,
    /// The devices of a script of several devices, by name, each its own app on one server; none for a script of one.
    pub devices: Vec<String>,
    /// Whether the devices start apart: each with the scene's library and a key store of its own, syncing nothing
    /// before its app launches, until `library keys reach every device`.
    pub devices_apart: bool,
    /// The host and the app area of each device that has its own.
    pub device_places: Vec<DevicePlace>,
    /// The script's first line that only the test host can take, in the script's words.
    pub test_host_line: Option<String>,
    /// Whether the app of a script of one device syncs through an engine the script plays, which sends what its
    /// steps say and takes every message: when the scene says so, or a step sends a remote change.
    pub sync_engine_scripted: bool,
    /// Whether the host's preferences ask for less motion.
    pub reduced_motion: bool,
    /// The time zone the host's preferences give, UTC unless the scene names another.
    pub time_zone: TimeZoneOffsets,
    /// Whether every host runs the script, or only the test host, as the scene line `test host only` says.
    pub where_it_runs: WhereItRuns,
    /// Where a script of `instruction-counts` starts counting: at the launch, as the scene line
    /// `instructions counted from launch` says, or at its step `count instructions from here`, if it has either.
    pub counting_start: CountingStart,
    /// What the scene stores of the settings before launch, in the order of its lines.
    pub settings: Vec<SettingLine>,
}

/// Which hosts run a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhereItRuns {
    /// Every host whose abilities the script's scene names, the real program's among them.
    EveryHost,
    /// The test host alone: the script driver passes the script over.
    TestHostOnly,
}

impl Scene {
    /// The state `host` reports at the start of the script: its app area at the scene's size and scale, and its
    /// preferences with less motion when the scene asks for it and in the scene's time zone.
    pub fn host_state(&self, host: HostKind) -> HostState {
        let mut state = host.state(self.app_area);
        state.area.scale = self.scale;
        state.preferences.reduce_motion = self.reduced_motion;
        state.preferences.time_zone = self.time_zone.clone();
        state
    }
}

/// Which sidebars open at a first launch, when the library file holds none the device kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarsAtFirstLaunch {
    #[default]
    Closed,
    TheApps,
}

/// The platform's own font, as the host names it to the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemFont {
    /// The host names none, as on Linux.
    #[default]
    None,
    /// Copies of EB Garamond's files in the script's own folder stand in for it.
    StandIn,
}

/// How many blocks read from storage the app lays out in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlocksLaidOutInAFrame {
    Every,
    Blocks(usize),
    TheApps,
}

/// The text size the app opens at when the library holds none, and goes back to with the key for the default text
/// size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultTextSize {
    Pixels(u16),
    TheApps,
}

const UNNAMED_DEFAULT_TEXT_SIZE: u16 = 17;

#[derive(Clone, Copy, Debug)]
enum SceneWord {
    Library,
    Controls,
    Notebook,
    Note,
    Host,
    Launch(LaunchCondition),
    Devices,
    ScriptedSyncEngine,
    ReducedMotion,
    TestHostOnly,
    InstructionsCountedFromLaunch,
    FramesDrawnFromKeptImages,
    MemoryLimit,
    Setting,
}

const FRAMES_DRAWN_FROM_KEPT_IMAGES: &str = "frames drawn from kept images";

const MEMORY_LIMIT_IN_SCREENS: &str = "memory limit in screens";

const SCENE_LINES: &[(&str, SceneWord)] = &[
    ("library", SceneWord::Library),
    ("controls", SceneWord::Controls),
    ("notebook", SceneWord::Notebook),
    ("note", SceneWord::Note),
    ("host", SceneWord::Host),
    ("app area", SceneWord::Launch(LaunchCondition::AppArea)),
    (
        "launched at",
        SceneWord::Launch(LaunchCondition::LaunchedAt),
    ),
    (
        "default text size",
        SceneWord::Launch(LaunchCondition::DefaultTextSize),
    ),
    (
        "blocks laid out in a frame",
        SceneWord::Launch(LaunchCondition::BlocksLaidOutInAFrame),
    ),
    (
        "sidebars at first launch",
        SceneWord::Launch(LaunchCondition::SidebarsAtFirstLaunch),
    ),
    (
        "system font",
        SceneWord::Launch(LaunchCondition::SystemFont),
    ),
    ("layers off", SceneWord::Launch(LaunchCondition::LayersOff)),
    ("layers on", SceneWord::Launch(LaunchCondition::LayersOn)),
    (
        FRAMES_DRAWN_FROM_KEPT_IMAGES,
        SceneWord::FramesDrawnFromKeptImages,
    ),
    (MEMORY_LIMIT_IN_SCREENS, SceneWord::MemoryLimit),
    ("devices", SceneWord::Devices),
    ("sync engine scripted", SceneWord::ScriptedSyncEngine),
    ("reduced motion", SceneWord::ReducedMotion),
    ("time zone", SceneWord::Launch(LaunchCondition::TimeZone)),
    ("test host only", SceneWord::TestHostOnly),
    (
        "instructions counted from launch",
        SceneWord::InstructionsCountedFromLaunch,
    ),
    ("setting", SceneWord::Setting),
];

/// Whether `words` set the scene rather than take a step.
pub fn is_scene_line(words: &[Word]) -> bool {
    match_phrase(SCENE_LINES, words).is_some()
        || read_block_line(words).is_some()
        || is_setting_line_on_a_device(words)
}

/// The scene as its lines are read, until the first step completes it.
#[derive(Debug, Default)]
pub struct SceneLines {
    named_library: Option<SceneLibrary>,
    notebooks: Vec<String>,
    notes: Vec<WrittenNote>,
    hosts: Option<Vec<HostKind>>,
    app_area: Option<(Size, Scale)>,
    launched_at: Option<Time>,
    default_text_size: Option<DefaultTextSize>,
    blocks_laid_out_in_a_frame: Option<BlocksLaidOutInAFrame>,
    sidebars_at_first_launch: Option<SidebarsAtFirstLaunch>,
    system_font: Option<SystemFont>,
    layers_off: Option<LayersOff>,
    layers_on: Option<Vec<LayerKind>>,
    frames_from_kept_images: Option<()>,
    memory_limit: Option<MemoryLimit>,
    devices: Option<(Vec<String>, bool)>,
    device_places: Vec<DevicePlace>,
    scripted_sync_engine: Option<()>,
    reduced_motion: Option<()>,
    time_zone: Option<TimeZoneOffsets>,
    test_host_only: Option<()>,
    instructions_counted_from_launch: Option<()>,
    settings: Vec<SettingLine>,
}

impl SceneLines {
    pub fn read(&mut self, line: usize, words: &[Word]) -> Result<(), String> {
        if let Some(block_line) = read_block_line(words) {
            return self.read_block(line, block_line?);
        }
        if is_setting_line_on_a_device(words) {
            return self.read_setting_on_a_device(line, words);
        }
        let (scene_word, rest) =
            match_phrase(SCENE_LINES, words).expect("a scene line spells a scene word");
        let mut values = Values::new(rest);
        match scene_word {
            SceneWord::Library => {
                set_once(
                    &mut self.named_library,
                    read_library(&mut values)?,
                    "a library",
                )?;
            }
            SceneWord::Controls => set_once(
                &mut self.named_library,
                SceneLibrary::Controls(read_page(&mut values)?),
                "a library",
            )?,
            SceneWord::Notebook => self
                .notebooks
                .push(values.word("the notebook's name")?.text.clone()),
            SceneWord::Note => self.start_note(line, read_note_dates(&mut values)?),
            SceneWord::Host if values.next_is("of") => {
                self.read_host_of_a_device(line, &mut values)?;
            }
            SceneWord::Launch(LaunchCondition::AppArea) if values.next_is("of") => {
                self.read_app_area_of_a_device(line, &mut values)?;
            }
            SceneWord::Host => set_once(&mut self.hosts, read_hosts(&mut values)?, "its hosts")?,
            SceneWord::Launch(condition) => {
                self.read_launch_condition(condition, &mut values)?;
            }
            SceneWord::MemoryLimit => {
                let screens = values.number("how many screens")?;
                set_once(
                    &mut self.memory_limit,
                    MemoryLimit { screens },
                    "a memory limit",
                )?;
            }
            SceneWord::Setting => self.read_setting(line, None, &mut values)?,
            SceneWord::Devices => {
                set_once(&mut self.devices, read_devices(&mut values)?, "its devices")?;
            }
            SceneWord::ScriptedSyncEngine
            | SceneWord::ReducedMotion
            | SceneWord::TestHostOnly
            | SceneWord::InstructionsCountedFromLaunch
            | SceneWord::FramesDrawnFromKeptImages => self.set_switch(scene_word)?,
        }
        values.end()
    }

    /// Whether the scene has the host draw its frames from kept images.
    pub const fn draws_from_kept_images(&self) -> bool {
        self.frames_from_kept_images.is_some()
    }

    fn set_switch(&mut self, scene_word: SceneWord) -> Result<(), String> {
        let (switch, words) = match scene_word {
            SceneWord::ScriptedSyncEngine => {
                (&mut self.scripted_sync_engine, "a scripted sync engine")
            }
            SceneWord::ReducedMotion => (&mut self.reduced_motion, "reduced motion"),
            SceneWord::TestHostOnly => (&mut self.test_host_only, "test host only"),
            SceneWord::InstructionsCountedFromLaunch => (
                &mut self.instructions_counted_from_launch,
                "instructions counted from launch",
            ),
            SceneWord::FramesDrawnFromKeptImages => (
                &mut self.frames_from_kept_images,
                FRAMES_DRAWN_FROM_KEPT_IMAGES,
            ),
            _ => {
                return Err(format!(
                    "{scene_word:?} is not a scene line that is on or off"
                ));
            }
        };
        set_once(switch, (), words)
    }

    fn start_note(&mut self, line: usize, dates: WrittenNoteDates) {
        if self.notebooks.is_empty() {
            self.notebooks.push(DEFAULT_NOTEBOOK_NAME.to_owned());
        }
        self.notes.push(WrittenNote {
            line,
            notebook: self.notebooks.len() - 1,
            dates,
            blocks: Vec::new(),
        });
    }

    fn read_block(&mut self, line: usize, block_line: BlockLine) -> Result<(), String> {
        let note = self
            .notes
            .last_mut()
            .ok_or_else(|| "a block line belongs under a note line".to_owned())?;
        note.blocks.push(WrittenBlock {
            line,
            kind: block_line.kind,
            indent: block_line.indent,
            text: block_line.text,
            spans: block_line.spans,
        });
        Ok(())
    }

    /// The scene these lines set, checked when the first step is reached on `line`.
    pub fn complete(self, line: usize) -> Result<Scene, Failure> {
        let missing = |what: &str| Failure {
            line,
            message: format!("the scene names no {what}"),
        };
        check_notes_hold_blocks(&self.notes)?;
        let written = WrittenNotebooks {
            names: self.notebooks,
            notes: self.notes,
        };
        let library = named_or_written_library(self.named_library, written)
            .map_err(|message| Failure { line, message })?;
        if self.devices.is_some() && matches!(library, SceneLibrary::SavedFile(_)) {
            return Err(Failure {
                line,
                message: "a script of several devices does not open a saved library file"
                    .to_owned(),
            });
        }
        let (app_area, scale) = self.app_area.ok_or_else(|| missing("app area"))?;
        let launched_at = match self.launched_at {
            Some(time) => time,
            None if matches!(library, SceneLibrary::Controls(_)) => Time::from_unix_millis(0),
            None => return Err(missing("launch time")),
        };
        let (devices, devices_apart) = self.devices.unwrap_or_default();
        check_device_places(&self.device_places, &devices)?;
        check_setting_lines(&self.settings, &devices, &library)?;
        Ok(Scene {
            library,
            hosts: self.hosts.ok_or_else(|| missing("host"))?,
            app_area,
            scale,
            launched_at,
            default_text_size: self
                .default_text_size
                .unwrap_or(DefaultTextSize::Pixels(UNNAMED_DEFAULT_TEXT_SIZE)),
            blocks_laid_out_in_a_frame: self
                .blocks_laid_out_in_a_frame
                .unwrap_or(BlocksLaidOutInAFrame::Every),
            sidebars_at_first_launch: self.sidebars_at_first_launch.unwrap_or_default(),
            system_font: self.system_font.unwrap_or_default(),
            layers_off: self
                .layers_off
                .unwrap_or_default()
                .but(&self.layers_on.unwrap_or_default()),
            layer_group_drawing: layer_group_drawing(self.frames_from_kept_images),
            memory_limit: self.memory_limit.unwrap_or_default(),
            first_step_line: line,
            devices_apart,
            device_places: self.device_places,
            devices,
            settings: self.settings,
            test_host_line: line_of_kept_images(self.frames_from_kept_images, self.memory_limit),
            sync_engine_scripted: self.scripted_sync_engine.is_some(),
            reduced_motion: self.reduced_motion.is_some(),
            time_zone: self.time_zone.unwrap_or_else(TimeZoneOffsets::utc),
            where_it_runs: where_it_runs(self.test_host_only),
            counting_start: counting_start(self.instructions_counted_from_launch),
        })
    }
}

fn check_notes_hold_blocks(notes: &[WrittenNote]) -> Result<(), Failure> {
    let without_blocks = notes.iter().find(|note| note.blocks.is_empty());
    without_blocks.map_or(Ok(()), |note| {
        Err(Failure {
            line: note.line,
            message: "a note holds at least one block".to_owned(),
        })
    })
}

fn read_note_dates(values: &mut Values<'_>) -> Result<WrittenNoteDates, String> {
    let mut dates = WrittenNoteDates::default();
    if values.next_is("written") {
        values.exactly("written")?;
        let date = values.word("a written day as yyyy-mm-dd")?;
        let millis = utc_time(&date.text, "00:00:00")?.unix_millis();
        dates.written = Some(
            i32::try_from(millis.div_euclid(86_400_000)).map_err(|error| {
                format!("the written day {} is out of range: {error}", date.text)
            })?,
        );
    }
    if values.next_is("modified") {
        values.exactly("modified")?;
        values.exactly("at")?;
        dates.modified = Some(read_launch_time(values)?);
    }
    Ok(dates)
}

fn read_launch_time(values: &mut Values<'_>) -> Result<Time, String> {
    let date = values.word("a date as yyyy-mm-dd")?;
    let time = values.word("a time as hh:mm:ss")?;
    utc_time(&date.text, &time.text)
}

const fn where_it_runs(test_host_only: Option<()>) -> WhereItRuns {
    if test_host_only.is_some() {
        WhereItRuns::TestHostOnly
    } else {
        WhereItRuns::EveryHost
    }
}

const fn counting_start(counted_from_launch: Option<()>) -> CountingStart {
    if counted_from_launch.is_some() {
        CountingStart::Launch
    } else {
        CountingStart::Never
    }
}

fn line_of_kept_images(
    frames_from_kept_images: Option<()>,
    memory_limit: Option<MemoryLimit>,
) -> Option<String> {
    let drawn_from_them =
        frames_from_kept_images.map(|()| FRAMES_DRAWN_FROM_KEPT_IMAGES.to_owned());
    drawn_from_them.or_else(|| {
        memory_limit.map(|limit| format!("{MEMORY_LIMIT_IN_SCREENS} {}", limit.screens))
    })
}

const fn layer_group_drawing(frames_from_kept_images: Option<()>) -> LayerGroupDrawing {
    if frames_from_kept_images.is_some() {
        LayerGroupDrawing::FromKeptImages
    } else {
        LayerGroupDrawing::StraightThrough
    }
}

fn set_once<T>(place: &mut Option<T>, value: T, what: &str) -> Result<(), String> {
    if place.is_some() {
        return Err(format!("the scene names {what} already"));
    }
    *place = Some(value);
    Ok(())
}
