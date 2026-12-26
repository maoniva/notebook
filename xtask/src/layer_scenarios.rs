mod posts;
mod table;
mod taking;
mod taking_in_the_mac_app;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use taking::RunBy;

const LOGS_FOLDERS: &str = "/var/tmp/notebook-rust/layer-scenarios";
const TABLE_FILE: &str = "table.md";
const RUNS_EACH_WAY: [u8; 3] = [1, 2, 3];
const LAYERS_OFF: &str = "--layers-off";
const LAYERS_ON: &str = "--layers-on";
const STRAIGHT_THROUGH: &str = "--straight-through";
const LAYER_KINDS: [&str; 6] = [
    "root",
    "scrolled-content",
    "notebook-view",
    "panes",
    "animations",
    "overlays",
];
const BAND_LENGTH: &str = "--band-length";
const LOGS: &str = "--logs";
const POSTS: &str = "--posts";
const IN_THE_MAC_APP: &str = "--in-the-mac-app";

struct Scenario {
    name: &'static str,
    shown_as: &'static str,
    kinds_judged: &'static str,
    run_by: RunBy,
    mac_app_trace: Option<&'static str>,
    in_the_measuring_build: bool,
}

const ALL: &[Scenario] = &[
    Scenario {
        name: "strip-pan",
        shown_as: "The strip's pan",
        kinds_judged: "panes",
        run_by: RunBy::MeasuringProgram,
        mac_app_trace: None,
        in_the_measuring_build: true,
    },
    Scenario {
        name: "notebook-scroll",
        shown_as: "The notebook view's scroll",
        kinds_judged: "notebook-view",
        run_by: RunBy::Program(taking::SCROLL_THE_NOTEBOOK),
        mac_app_trace: Some("layers-notebook-scroll"),
        in_the_measuring_build: true,
    },
    Scenario {
        name: "note-list-scroll",
        shown_as: "The note list's scroll",
        kinds_judged: "scrolled-content",
        run_by: RunBy::Program(taking::SCROLL_THE_NOTE_LIST),
        mac_app_trace: Some("layers-note-list-scroll"),
        in_the_measuring_build: true,
    },
    Scenario {
        name: "sidebars",
        shown_as: "A sidebar sliding",
        kinds_judged: "panes,animations",
        run_by: RunBy::Program(taking::SLIDE_THE_SIDEBARS),
        mac_app_trace: Some("layers-sidebars"),
        in_the_measuring_build: false,
    },
    Scenario {
        name: "toolbar-fade",
        shown_as: "The toolbar's fade",
        kinds_judged: "animations",
        run_by: RunBy::Program(taking::FADE_THE_TOOLBAR),
        mac_app_trace: Some("layers-toolbar-fade"),
        in_the_measuring_build: true,
    },
    Scenario {
        name: "spinner",
        shown_as: "A spinner over a still screen",
        kinds_judged: "root",
        run_by: RunBy::MeasuringProgram,
        mac_app_trace: None,
        in_the_measuring_build: true,
    },
    Scenario {
        name: "typing",
        shown_as: "Typing in a note",
        kinds_judged: "notebook-view",
        run_by: RunBy::Program(taking::TYPE_IN_A_NOTE),
        mac_app_trace: Some("layers-typing"),
        in_the_measuring_build: true,
    },
];

impl Scenario {
    fn trace_in_the_mac_app(&self) -> Result<&'static str, String> {
        self.mac_app_trace
            .ok_or_else(|| format!("{} does not run in the Mac app", self.name))
    }
}

enum RunsTaken {
    Logs(PathBuf),
    Posts(PathBuf),
}

impl RunsTaken {
    fn folder(&self) -> &Path {
        match self {
            Self::Logs(folder) | Self::Posts(folder) => folder,
        }
    }

    const fn option(&self) -> &'static str {
        match self {
            Self::Logs(_) => LOGS,
            Self::Posts(_) => POSTS,
        }
    }
}

#[derive(Clone, Copy)]
enum Way {
    On,
    Off,
}

impl Way {
    const BOTH: [Self; 2] = [Self::On, Self::Off];

    const fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

fn log_path(logs_folder: &Path, scenario: &Scenario, way: Way, number: u8) -> PathBuf {
    logs_folder
        .join(scenario.name)
        .join(format!("{}-{number}.log", way.name()))
}

/// The usage of `cargo xtask layer-scenarios`, with the list of scenarios.
pub fn usage() -> String {
    let mut usage = format!(
        "usage: cargo xtask layer-scenarios [scenario...] [{LAYERS_OFF} <kind>[,<kind>...]] [{STRAIGHT_THROUGH}] \
         [{BAND_LENGTH} <points>]\n       cargo xtask layer-scenarios [scenario...] [{IN_THE_MAC_APP}] {LOGS} <folder>\n       cargo \
         xtask layer-scenarios [scenario...] {POSTS} <folder>\n\n\
         It builds the programs, runs each scenario three times with the kinds of layer it judges on and three times \
         with them off, and every other kind as the app has it, and writes a table of both ways' times beside the logs, in \
         {LOGS_FOLDERS}/<worktree>/{TABLE_FILE}.\n\
         {LAYERS_OFF} and {STRAIGHT_THROUGH} take the place of the kinds a scenario judges, \
         and {BAND_LENGTH} sets the length of a band in the runs of both ways.\n\
         {IN_THE_MAC_APP}, which tools/layer-scenarios-mac.sh gives on the Mac, takes the runs of the scenarios the Mac \
         app has, in the script driver's window.\n\
         With {LOGS}, it writes the table of the runs already in <folder>, and with {POSTS}, which \
         tools/layer-scenarios-simulator.sh gives, that of the measuring build's posts there.\n\nscenarios, with the kinds each judges:\n"
    );
    for scenario in ALL {
        writeln!(usage, "  {:<16} {}", scenario.name, scenario.kinds_judged).unwrap_or_default();
    }
    usage
}

#[derive(Default)]
struct Arguments {
    selected: Vec<&'static Scenario>,
    layers_off: Option<String>,
    straight_through: bool,
    band_length: Vec<String>,
    in_the_mac_app: bool,
    runs_taken: Option<RunsTaken>,
}

impl Arguments {
    fn read(words: &[String]) -> Result<Self, String> {
        let mut read = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let mut value = || {
                words
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("{word} names no value"))
            };
            match word.as_str() {
                LAYERS_OFF if read.layers_off.is_some() => {
                    return Err(format!(
                        "{LAYERS_OFF} is given twice; name every kind in one list"
                    ));
                }
                LAYERS_OFF => read.layers_off = Some(kinds(value()?)?),
                STRAIGHT_THROUGH if read.straight_through => {
                    return Err(format!("{STRAIGHT_THROUGH} is given twice"));
                }
                BAND_LENGTH if !read.band_length.is_empty() => {
                    return Err(format!("{BAND_LENGTH} is given twice"));
                }
                STRAIGHT_THROUGH => read.straight_through = true,
                BAND_LENGTH => read.band_length = vec![word.clone(), points(&value()?)?],
                IN_THE_MAC_APP => read.in_the_mac_app = true,
                LOGS | POSTS if read.runs_taken.is_some() => {
                    return Err(format!(
                        "{POSTS} and {LOGS} each name a folder of runs already taken; give one"
                    ));
                }
                LOGS => read.runs_taken = Some(RunsTaken::Logs(PathBuf::from(value()?))),
                POSTS => read.runs_taken = Some(RunsTaken::Posts(PathBuf::from(value()?))),
                option if option.starts_with('-') => {
                    return Err(format!("there is no option {option}"));
                }
                name => read.selected.push(scenario_named(name)?),
            }
        }
        read.refuse_a_switch_for_runs_taken()?;
        read.settle_the_scenarios()?;
        Ok(read)
    }

    fn refuse_a_switch_for_runs_taken(&self) -> Result<(), String> {
        let takes_no_switch = self.off_switches().is_empty() && self.band_length.is_empty();
        match &self.runs_taken {
            Some(taken) if !takes_no_switch => Err(format!(
                "{} reports runs already taken, so it takes no switch",
                taken.option()
            )),
            _ => Ok(()),
        }
    }

    fn settle_the_scenarios(&mut self) -> Result<(), String> {
        let in_the_measuring_build = matches!(self.runs_taken, Some(RunsTaken::Posts(_)));
        if self.selected.is_empty() {
            self.selected = ALL
                .iter()
                .filter(|scenario| !self.in_the_mac_app || scenario.mac_app_trace.is_some())
                .filter(|scenario| !in_the_measuring_build || scenario.in_the_measuring_build)
                .collect();
        }
        for scenario in &self.selected {
            if self.in_the_mac_app {
                scenario.trace_in_the_mac_app()?;
            }
            if in_the_measuring_build && !scenario.in_the_measuring_build {
                return Err(format!(
                    "{} does not run in the measuring build",
                    scenario.name
                ));
            }
        }
        Ok(())
    }

    fn off_switches(&self) -> Vec<String> {
        let layers_off =
            (self.layers_off.iter()).flat_map(|kinds| [LAYERS_OFF.to_owned(), kinds.clone()]);
        let straight_through = self.straight_through.then(|| STRAIGHT_THROUGH.to_owned());
        layers_off.chain(straight_through).collect()
    }

    fn on_switches(&self, scenario: &Scenario) -> Vec<String> {
        let judged = match &self.layers_off {
            Some(kinds) => kinds,
            None if self.straight_through => return Vec::new(),
            None => scenario.kinds_judged,
        };
        vec![LAYERS_ON.to_owned(), judged.to_owned()]
    }

    fn switches(&self, scenario: &Scenario, way: Way) -> Vec<String> {
        let given = self.off_switches();
        let off = match way {
            Way::On => self.on_switches(scenario),
            Way::Off if given.is_empty() => {
                vec![LAYERS_OFF.to_owned(), scenario.kinds_judged.to_owned()]
            }
            Way::Off => given,
        };
        [off, self.band_length.clone()].concat()
    }
}

fn scenario_named(name: &str) -> Result<&'static Scenario, String> {
    ALL.iter()
        .find(|scenario| scenario.name == name)
        .ok_or_else(|| format!("there is no scenario named {name}"))
}

fn kinds(list: String) -> Result<String, String> {
    if let Some(unknown) = list.split(',').find(|kind| !LAYER_KINDS.contains(kind)) {
        return Err(format!(
            "there is no kind of layer named {unknown}; the kinds are {}",
            LAYER_KINDS.join(", ")
        ));
    }
    Ok(list)
}

fn points(value: &str) -> Result<String, String> {
    value
        .parse::<u16>()
        .ok()
        .filter(|points| *points > 0)
        .map(|points| points.to_string())
        .ok_or_else(|| format!("{BAND_LENGTH} takes a whole number of points from 1"))
}

/// Runs `cargo xtask layer-scenarios` with the arguments after its name: takes the runs, or reads those already taken,
/// and writes their table.
pub fn run(root: &Path, words: &[String]) -> ExitCode {
    let arguments = match Arguments::read(words) {
        Ok(arguments) => arguments,
        Err(why) => {
            eprint!("{why}\n\n{}", usage());
            return ExitCode::from(2);
        }
    };
    match measure_and_write_table(root, &arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            println!("cannot measure: {why}");
            ExitCode::FAILURE
        }
    }
}

fn measure_and_write_table(root: &Path, arguments: &Arguments) -> Result<(), String> {
    let taken_now;
    let runs_taken = if let Some(taken) = &arguments.runs_taken {
        taken
    } else {
        let worktree = root.file_name().unwrap_or(root.as_os_str());
        let folder = Path::new(LOGS_FOLDERS).join(worktree);
        taking::take_runs(root, &folder, arguments)?;
        taken_now = RunsTaken::Logs(folder);
        &taken_now
    };
    let table = table::of_scenarios(runs_taken, &arguments.selected)?;
    let table_file = runs_taken.folder().join(TABLE_FILE);
    std::fs::write(&table_file, &table)
        .map_err(|error| format!("cannot write {}: {error}", table_file.display()))?;
    println!("{table}\nTable: {}", table_file.display());
    Ok(())
}
