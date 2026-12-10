use geometry::{Scale, Size};
use host_contract::{Haptics, HostState};
use host_test::{ios_state, linux_desktop_state, macos_desktop_state};
use host_test_apps::ControlsPage;
use notebook_model::Time;

use std::path::PathBuf;

use crate::generated_library::library_made_once_for_the_run;
use crate::recipe::Recipe;
use crate::script::Failure;
use crate::script::block_lines::{BlockLine, read_block_line};
use crate::script::launch_time::utc_time;
use crate::script::window_steps::app_area_size;
use crate::script::words::{Values, Word, match_phrase};
use crate::script::written_library::{
    DEFAULT_NOTEBOOK_NAME, WrittenBlock, WrittenNote, WrittenNoteDates, WrittenNotebooks,
};

/// The hosts a script can run under, each reporting the abilities and preferences of that platform's host, and iOS's
/// without haptics, as the iOS host reports so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    LinuxDesktop,
    MacosDesktop,
    Ios,
    IosWithoutHaptics,
}

impl HostKind {
    pub const fn state(self, size: Size) -> HostState {
        match self {
            Self::LinuxDesktop => linux_desktop_state(size),
            Self::MacosDesktop => macos_desktop_state(size),
            Self::Ios => ios_state(size),
            Self::IosWithoutHaptics => without_haptics(ios_state(size)),
        }
    }

    pub fn words(self) -> &'static str {
        HOSTS
            .iter()
            .find(|(_, host)| *host == self)
            .map_or("an unnamed host", |(words, _)| words)
    }
}

/// Where a script's library comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneLibrary {
    Generated(Recipe),
    Written(WrittenNotebooks),
    Empty,
    Controls(ControlsPage),
}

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
    pub first_step_line: usize,
    /// The devices of a script of several devices, by name, each its own app on one server; none for a script of one.
    pub devices: Vec<String>,
    /// Whether the devices start apart: each with the scene's library and a key store of its own, syncing nothing
    /// before its app launches, until `library keys reach every device`.
    pub devices_apart: bool,
    /// The script's first step that only the test host can take, in the script's words.
    pub test_host_step: Option<String>,
    /// Whether the app of a script of one device syncs through an engine the script plays, which sends what its
    /// steps say and takes every message: when the scene says so, or a step sends a remote change.
    pub sync_engine_scripted: bool,
    /// Whether the host's preferences ask for less motion.
    pub reduced_motion: bool,
    /// Whether every host runs the script, or only the test host, as the scene line `test host only` says.
    pub where_it_runs: WhereItRuns,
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
    /// preferences with less motion when the scene asks for it.
    pub const fn host_state(&self, host: HostKind) -> HostState {
        let mut state = host.state(self.app_area);
        state.area.scale = self.scale;
        state.preferences.reduce_motion = self.reduced_motion;
        state
    }

    /// The file of the scene's generated library that the run made once for every script, when the scene names a
    /// recipe and the run made each once.
    pub fn library_made_once_for_the_run(&self) -> Option<PathBuf> {
        match &self.library {
            SceneLibrary::Generated(recipe) => library_made_once_for_the_run(recipe),
            _ => None,
        }
    }
}

/// Which sidebars open at a first launch, when the library file holds none the device kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarsAtFirstLaunch {
    Closed,
    TheApps,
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
    AppArea,
    LaunchedAt,
    DefaultTextSize,
    BlocksLaidOutInAFrame,
    SidebarsAtFirstLaunch,
    Devices,
    ScriptedSyncEngine,
    ReducedMotion,
    TestHostOnly,
}

const SCENE_LINES: &[(&str, SceneWord)] = &[
    ("library", SceneWord::Library),
    ("controls", SceneWord::Controls),
    ("notebook", SceneWord::Notebook),
    ("note", SceneWord::Note),
    ("host", SceneWord::Host),
    ("app area", SceneWord::AppArea),
    ("launched at", SceneWord::LaunchedAt),
    ("default text size", SceneWord::DefaultTextSize),
    (
        "blocks laid out in a frame",
        SceneWord::BlocksLaidOutInAFrame,
    ),
    ("sidebars at first launch", SceneWord::SidebarsAtFirstLaunch),
    ("devices", SceneWord::Devices),
    ("sync engine scripted", SceneWord::ScriptedSyncEngine),
    ("reduced motion", SceneWord::ReducedMotion),
    ("test host only", SceneWord::TestHostOnly),
];

const HOSTS: &[(&str, HostKind)] = &[
    ("linux desktop", HostKind::LinuxDesktop),
    ("macos desktop", HostKind::MacosDesktop),
    ("ios", HostKind::Ios),
    ("ios without haptics", HostKind::IosWithoutHaptics),
];

const HOST_CHOICES: &str = "linux desktop, macos desktop, ios or ios without haptics";

const fn without_haptics(state: HostState) -> HostState {
    let mut state = state;
    state.abilities.haptics = Haptics::NotPlayed;
    state
}

/// Whether `words` set the scene rather than take a step.
pub fn is_scene_line(words: &[Word]) -> bool {
    match_phrase(SCENE_LINES, words).is_some() || read_block_line(words).is_some()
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
    devices: Option<(Vec<String>, bool)>,
    scripted_sync_engine: Option<()>,
    reduced_motion: Option<()>,
    test_host_only: Option<()>,
}

impl SceneLines {
    pub fn read(&mut self, line: usize, words: &[Word]) -> Result<(), String> {
        if let Some(block_line) = read_block_line(words) {
            return self.read_block(line, block_line?);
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
            SceneWord::Host => set_once(&mut self.hosts, read_hosts(&mut values)?, "its hosts")?,
            SceneWord::AppArea => set_once(
                &mut self.app_area,
                read_app_area(&mut values)?,
                "an app area",
            )?,
            SceneWord::LaunchedAt => set_once(
                &mut self.launched_at,
                read_launch_time(&mut values)?,
                "a launch time",
            )?,
            SceneWord::DefaultTextSize => set_once(
                &mut self.default_text_size,
                read_default_text_size(&mut values)?,
                "a default text size",
            )?,
            SceneWord::BlocksLaidOutInAFrame => set_once(
                &mut self.blocks_laid_out_in_a_frame,
                read_blocks_laid_out_in_a_frame(&mut values)?,
                "how many blocks are laid out in a frame",
            )?,
            SceneWord::Devices => {
                set_once(&mut self.devices, read_devices(&mut values)?, "its devices")?;
            }
            SceneWord::ScriptedSyncEngine => {
                set_once(&mut self.scripted_sync_engine, (), "a scripted sync engine")?;
            }
            SceneWord::ReducedMotion => set_once(&mut self.reduced_motion, (), "reduced motion")?,
            SceneWord::TestHostOnly => set_once(&mut self.test_host_only, (), "test host only")?,
            SceneWord::SidebarsAtFirstLaunch => set_once(
                &mut self.sidebars_at_first_launch,
                read_sidebars_at_first_launch(&mut values)?,
                "the sidebars at first launch",
            )?,
        }
        values.end()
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
        if let Some(note_without_blocks) = self.notes.iter().find(|note| note.blocks.is_empty()) {
            return Err(Failure {
                line: note_without_blocks.line,
                message: "a note holds at least one block".to_owned(),
            });
        }
        let library = match (self.named_library, self.notebooks.is_empty()) {
            (Some(library), true) => library,
            (None, false) => SceneLibrary::Written(WrittenNotebooks {
                names: self.notebooks,
                notes: self.notes,
            }),
            (None, true) => return Err(missing("library")),
            (Some(_), false) => {
                return Err(Failure {
                    line,
                    message: "the scene names a recipe and writes notes, and a script does one"
                        .to_owned(),
                });
            }
        };
        let (app_area, scale) = self.app_area.ok_or_else(|| missing("app area"))?;
        let controls = matches!(library, SceneLibrary::Controls(_));
        let launched_at = match self.launched_at {
            Some(time) => time,
            None if controls => Time::from_unix_millis(0),
            None => return Err(missing("launch time")),
        };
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
            sidebars_at_first_launch: self
                .sidebars_at_first_launch
                .unwrap_or(SidebarsAtFirstLaunch::Closed),
            first_step_line: line,
            devices_apart: self.devices.as_ref().is_some_and(|(_, apart)| *apart),
            devices: self.devices.map(|(devices, _)| devices).unwrap_or_default(),
            test_host_step: None,
            sync_engine_scripted: self.scripted_sync_engine.is_some(),
            reduced_motion: self.reduced_motion.is_some(),
            where_it_runs: if self.test_host_only.is_some() {
                WhereItRuns::TestHostOnly
            } else {
                WhereItRuns::EveryHost
            },
        })
    }
}

fn read_hosts(values: &mut Values<'_>) -> Result<Vec<HostKind>, String> {
    let mut hosts = vec![values.one_of(HOST_CHOICES, HOSTS)?];
    while values.next_is(",") {
        values.exactly(",")?;
        hosts.push(values.one_of(HOST_CHOICES, HOSTS)?);
    }
    Ok(hosts)
}

fn read_devices(values: &mut Values<'_>) -> Result<(Vec<String>, bool), String> {
    let mut devices: Vec<String> = Vec::new();
    let mut apart = false;
    while !values.rest_is_empty() {
        let name = values.word("a device's name")?.text.clone();
        if name == "apart" && values.rest_is_empty() {
            apart = true;
            break;
        }
        if devices.contains(&name) {
            return Err(format!("the device {name} is named twice"));
        }
        devices.push(name);
    }
    if (2..=4).contains(&devices.len()) {
        Ok((devices, apart))
    } else {
        Err("a scene names two to four devices".to_owned())
    }
}

fn read_library(values: &mut Values<'_>) -> Result<SceneLibrary, String> {
    let name = values.word("the name of a recipe, or empty")?;
    if name.text == "empty" {
        return Ok(SceneLibrary::Empty);
    }
    Recipe::named(&name.text)
        .map(SceneLibrary::Generated)
        .ok_or_else(|| format!("there is no recipe named \"{}\"", name.text))
}

fn read_page(values: &mut Values<'_>) -> Result<ControlsPage, String> {
    let name = values.word("the name of a page of controls, such as list")?;
    ControlsPage::named(&name.text)
        .ok_or_else(|| format!("there is no page of controls named \"{}\"", name.text))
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

fn read_app_area(values: &mut Values<'_>) -> Result<(Size, Scale), String> {
    let size = app_area_size(values)?;
    if !values.next_is("at") {
        return Ok((size, Scale(1.0)));
    }
    values.exactly("at")?;
    values.exactly("scale")?;
    let scale: f32 = values.number("a scale, in device pixels to a pixel")?;
    if scale.is_nan() || scale <= 0.0 {
        return Err(format!("a scale is above 0, and {scale} is not"));
    }
    Ok((size, Scale(scale)))
}

fn read_default_text_size(values: &mut Values<'_>) -> Result<DefaultTextSize, String> {
    if values.next_is("of") {
        values.exactly("of")?;
        values.exactly("the")?;
        values.exactly("app")?;
        return Ok(DefaultTextSize::TheApps);
    }
    Ok(DefaultTextSize::Pixels(
        values.number("a whole number of pixels, or \"of the app\"")?,
    ))
}

fn read_blocks_laid_out_in_a_frame(
    values: &mut Values<'_>,
) -> Result<BlocksLaidOutInAFrame, String> {
    if values.next_is("of") {
        values.exactly("of")?;
        values.exactly("the")?;
        values.exactly("app")?;
        return Ok(BlocksLaidOutInAFrame::TheApps);
    }
    Ok(BlocksLaidOutInAFrame::Blocks(
        values.number("a whole number of blocks, or \"of the app\"")?,
    ))
}

fn read_sidebars_at_first_launch(values: &mut Values<'_>) -> Result<SidebarsAtFirstLaunch, String> {
    if values.next_is("closed") {
        values.exactly("closed")?;
        return Ok(SidebarsAtFirstLaunch::Closed);
    }
    values.exactly("of")?;
    values.exactly("the")?;
    values.exactly("app")?;
    Ok(SidebarsAtFirstLaunch::TheApps)
}

fn set_once<T>(place: &mut Option<T>, value: T, what: &str) -> Result<(), String> {
    if place.is_some() {
        return Err(format!("the scene names {what} already"));
    }
    *place = Some(value);
    Ok(())
}
