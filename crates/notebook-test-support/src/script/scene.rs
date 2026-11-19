use geometry::Size;
use host_contract::HostState;
use host_test::{ios_state, linux_desktop_state, macos_desktop_state};
use notebook_model::{Indent, Kind, Time};

use crate::recipe::Recipe;
use crate::script::launch_time::utc_time;
use crate::script::steps::app_area_size;
use crate::script::words::{Values, Word, match_phrase};
use crate::script::{Failure, written_library::WrittenBlock, written_library::WrittenNote};

/// The hosts a script can run under, each reporting the abilities and preferences of that platform's host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    LinuxDesktop,
    MacosDesktop,
    Ios,
}

impl HostKind {
    pub const fn state(self, size: Size) -> HostState {
        match self {
            Self::LinuxDesktop => linux_desktop_state(size),
            Self::MacosDesktop => macos_desktop_state(size),
            Self::Ios => ios_state(size),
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
    Written(Vec<WrittenNote>),
}

/// Everything a script sets before its first step.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub library: SceneLibrary,
    pub hosts: Vec<HostKind>,
    pub app_area: Size,
    pub launched_at: Time,
    pub first_step_line: usize,
}

#[derive(Clone, Copy, Debug)]
enum SceneWord {
    Library,
    Note,
    Block(Kind),
    Host,
    AppArea,
    LaunchedAt,
}

const SCENE_LINES: &[(&str, SceneWord)] = &[
    ("library", SceneWord::Library),
    ("note", SceneWord::Note),
    ("body", SceneWord::Block(Kind::Body)),
    ("large heading", SceneWord::Block(Kind::LargeHeading)),
    ("small heading", SceneWord::Block(Kind::SmallHeading)),
    ("bullet", SceneWord::Block(Kind::Bullet)),
    ("numbered", SceneWord::Block(Kind::Numbered)),
    (
        "checkbox checked",
        SceneWord::Block(Kind::Task { done: true }),
    ),
    (
        "checkbox unchecked",
        SceneWord::Block(Kind::Task { done: false }),
    ),
    ("host", SceneWord::Host),
    ("app area", SceneWord::AppArea),
    ("launched at", SceneWord::LaunchedAt),
];

const HOSTS: &[(&str, HostKind)] = &[
    ("linux desktop", HostKind::LinuxDesktop),
    ("macos desktop", HostKind::MacosDesktop),
    ("ios", HostKind::Ios),
];

const HOST_CHOICES: &str = "linux desktop, macos desktop or ios";

/// Whether `words` set the scene rather than take a step.
pub fn is_scene_line(words: &[Word]) -> bool {
    match_phrase(SCENE_LINES, words).is_some()
}

/// The scene as its lines are read, until the first step completes it.
#[derive(Debug, Default)]
pub struct SceneLines {
    recipe: Option<Recipe>,
    notes: Vec<WrittenNote>,
    hosts: Option<Vec<HostKind>>,
    app_area: Option<Size>,
    launched_at: Option<Time>,
}

impl SceneLines {
    pub fn read(&mut self, line: usize, words: &[Word]) -> Result<(), String> {
        let (scene_word, rest) =
            match_phrase(SCENE_LINES, words).expect("a scene line spells a scene word");
        let mut values = Values::new(rest);
        match scene_word {
            SceneWord::Library => {
                let name = values.word("the name of a recipe")?;
                let recipe = Recipe::named(&name.text)
                    .ok_or_else(|| format!("there is no recipe named \"{}\"", name.text))?;
                set_once(&mut self.recipe, recipe, "a library")?;
            }
            SceneWord::Note => self.notes.push(WrittenNote {
                line,
                blocks: Vec::new(),
            }),
            SceneWord::Block(kind) => self.read_block(line, kind, &mut values)?,
            SceneWord::Host => {
                let mut hosts = vec![values.one_of(HOST_CHOICES, HOSTS)?];
                while values.next_is(",") {
                    values.exactly(",")?;
                    hosts.push(values.one_of(HOST_CHOICES, HOSTS)?);
                }
                set_once(&mut self.hosts, hosts, "its hosts")?;
            }
            SceneWord::AppArea => set_once(
                &mut self.app_area,
                app_area_size(&mut values)?,
                "an app area",
            )?,
            SceneWord::LaunchedAt => {
                let date = values.word("a date as yyyy-mm-dd")?;
                let time = values.word("a time as hh:mm:ss")?;
                set_once(
                    &mut self.launched_at,
                    utc_time(&date.text, &time.text)?,
                    "a launch time",
                )?;
            }
        }
        values.end()
    }

    fn read_block(&mut self, line: usize, kind: Kind, values: &mut Values) -> Result<(), String> {
        let note = self
            .notes
            .last_mut()
            .ok_or_else(|| "a block line belongs under a note line".to_owned())?;
        let depth = if values.next_is("indent") {
            values.exactly("indent")?;
            values.number("an indent from 0 to 8")?
        } else {
            0
        };
        let indent = Indent::new(depth)
            .map_err(|_refused| format!("expected an indent from 0 to 8, but found {depth}"))?;
        let text = values.word("the block's text in quotes")?;
        if !text.quoted {
            return Err(format!(
                "expected the block's text in quotes, but found \"{}\"",
                text.text
            ));
        }
        note.blocks.push(WrittenBlock {
            line,
            kind,
            indent,
            text: text.text.clone(),
        });
        Ok(())
    }

    /// The scene these lines set, checked when the first step is reached on `line`.
    pub fn complete(self, line: usize) -> Result<Scene, Failure> {
        let missing = |what: &str| Failure {
            line,
            message: format!("the scene names no {what}"),
        };
        if let Some(empty_note) = self.notes.iter().find(|note| note.blocks.is_empty()) {
            return Err(Failure {
                line: empty_note.line,
                message: "a note holds at least one block".to_owned(),
            });
        }
        let library = match (self.recipe, self.notes.is_empty()) {
            (Some(recipe), true) => SceneLibrary::Generated(recipe),
            (None, false) => SceneLibrary::Written(self.notes),
            (None, true) => return Err(missing("library")),
            (Some(_), false) => {
                return Err(Failure {
                    line,
                    message: "the scene names a recipe and writes notes, and a script does one"
                        .to_owned(),
                });
            }
        };
        Ok(Scene {
            library,
            hosts: self.hosts.ok_or_else(|| missing("host"))?,
            app_area: self.app_area.ok_or_else(|| missing("app area"))?,
            launched_at: self.launched_at.ok_or_else(|| missing("launch time"))?,
            first_step_line: line,
        })
    }
}

fn set_once<T>(place: &mut Option<T>, value: T, what: &str) -> Result<(), String> {
    if place.is_some() {
        return Err(format!("the scene names {what} already"));
    }
    *place = Some(value);
    Ok(())
}
