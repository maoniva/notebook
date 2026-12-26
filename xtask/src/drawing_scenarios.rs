mod table;
mod taking;
mod taking_in_the_mac_app;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::speed::run_folders;
use taking::RunBy;

const RUNS_OF: &str = "drawing-scenarios";
const TABLE_FILE: &str = "table.md";
const RUNS: [u8; 3] = [1, 2, 3];
const IN_THE_MAC_APP: &str = "--in-the-mac-app";
const LOGS: &str = "--logs";

struct Scenario {
    name: &'static str,
    shown_as: &'static str,
    run_by: RunBy,
    mac_app_trace: Option<&'static str>,
}

const ALL: &[Scenario] = &[
    Scenario {
        name: "strip-pan",
        shown_as: "The strip's pan",
        run_by: RunBy::MeasuringProgram,
        mac_app_trace: None,
    },
    Scenario {
        name: "notebook-scroll",
        shown_as: "The notebook view's scroll",
        run_by: RunBy::Program(taking::SCROLL_THE_NOTEBOOK),
        mac_app_trace: Some("scenario-notebook-scroll"),
    },
    Scenario {
        name: "note-list-scroll",
        shown_as: "The note list's scroll",
        run_by: RunBy::Program(taking::SCROLL_THE_NOTE_LIST),
        mac_app_trace: Some("scenario-note-list-scroll"),
    },
    Scenario {
        name: "sidebars",
        shown_as: "A sidebar sliding",
        run_by: RunBy::Program(taking::SLIDE_THE_SIDEBARS),
        mac_app_trace: Some("scenario-sidebars"),
    },
    Scenario {
        name: "toolbar-fade",
        shown_as: "The toolbar's fade",
        run_by: RunBy::Program(taking::FADE_THE_TOOLBAR),
        mac_app_trace: Some("scenario-toolbar-fade"),
    },
    Scenario {
        name: "typing",
        shown_as: "Typing in a note",
        run_by: RunBy::Program(taking::TYPE_IN_A_NOTE),
        mac_app_trace: Some("scenario-typing"),
    },
];

impl Scenario {
    fn trace_in_the_mac_app(&self) -> Result<&'static str, String> {
        self.mac_app_trace
            .ok_or_else(|| format!("{} does not run in the Mac app", self.name))
    }
}

fn log_path(logs_folder: &Path, scenario: &Scenario, number: u8) -> PathBuf {
    logs_folder
        .join(scenario.name)
        .join(format!("{number}.log"))
}

/// The usage of `cargo xtask drawing-scenarios`, with the list of scenarios.
pub fn usage() -> String {
    let mut usage = format!(
        "usage: cargo xtask drawing-scenarios [scenario...] [{IN_THE_MAC_APP}] [{LOGS} <folder>]\n\n\
         It builds the programs, runs each scenario three times and writes a table of how long the frames took to draw \
         beside the logs, in /var/tmp/notebook-rust/worktrees/<worktree>/{RUNS_OF}/<time>-<process>/{TABLE_FILE}, \
         and keeps the last ten runs.\n\
         {IN_THE_MAC_APP}, which tools/drawing-scenarios-mac.sh gives on the Mac, takes the runs of the scenarios the \
         Mac app has, in the script driver's window.\n\
         With {LOGS}, it writes the table of the runs already in <folder>.\n\nscenarios:\n"
    );
    for scenario in ALL {
        writeln!(usage, "  {:<16} {}", scenario.name, scenario.shown_as).unwrap_or_default();
    }
    usage
}

#[derive(Default)]
struct Arguments {
    selected: Vec<&'static Scenario>,
    in_the_mac_app: bool,
    logs_folder: Option<PathBuf>,
}

impl Arguments {
    fn read(words: &[String]) -> Result<Self, String> {
        let mut read = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            match word.as_str() {
                IN_THE_MAC_APP => read.in_the_mac_app = true,
                LOGS => {
                    let folder = words
                        .next()
                        .ok_or_else(|| format!("{LOGS} names no folder"))?;
                    read.logs_folder = Some(PathBuf::from(folder));
                }
                option if option.starts_with('-') => {
                    return Err(format!("there is no option {option}"));
                }
                name => read.selected.push(scenario_named(name)?),
            }
        }
        if read.selected.is_empty() {
            read.selected = ALL
                .iter()
                .filter(|scenario| !read.in_the_mac_app || scenario.mac_app_trace.is_some())
                .collect();
        }
        if read.in_the_mac_app {
            for scenario in &read.selected {
                scenario.trace_in_the_mac_app()?;
            }
        }
        Ok(read)
    }
}

fn scenario_named(name: &str) -> Result<&'static Scenario, String> {
    ALL.iter()
        .find(|scenario| scenario.name == name)
        .ok_or_else(|| format!("there is no scenario named {name}"))
}

/// Runs `cargo xtask drawing-scenarios` with the arguments after its name: takes the runs, or reads those already taken,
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
    let logs_folder = if let Some(folder) = &arguments.logs_folder {
        folder.clone()
    } else {
        taking::build(root, arguments.in_the_mac_app)?;
        let folder = run_folders::new_run_folder(root, RUNS_OF)?;
        taking::take_runs(root, &folder, arguments)?;
        run_folders::keep_only_the_logs(&folder)?;
        folder
    };
    let table = table::of_scenarios(&logs_folder, &arguments.selected)?;
    let table_file = logs_folder.join(TABLE_FILE);
    std::fs::write(&table_file, &table)
        .map_err(|error| format!("cannot write {}: {error}", table_file.display()))?;
    println!("{table}\nTable: {}", table_file.display());
    Ok(())
}
