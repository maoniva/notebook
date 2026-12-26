use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use super::taking_in_the_mac_app;
use super::{Arguments, RUNS_EACH_WAY, Scenario, Way, log_path};
use crate::speed::logs::WALL_CLOCK;
use crate::speed::measuring::{self, QuietLease, RunningProgram, VirtualScreen};
use crate::speed::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};

/// The line each run's log starts with, naming the run's switches.
pub const RUN: &str = "scenario run";
/// The name of the switches on the line [`RUN`].
pub const SWITCHES: &str = "switches";
/// The line before the frames that count, which `measure-layer-scenarios` writes too.
pub const SCENARIO_STARTED: &str = "scenario started";
/// The line after the frames that count, which `measure-layer-scenarios` writes too.
pub const SCENARIO_STOPPED: &str = "scenario stopped";

const MEASURING_PROGRAM: &str = "target/release/measure-layer-scenarios";
const WAIT_AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(3);
const WAIT_AFTER_THE_LAST_INPUT: Duration = Duration::from_millis(300);
const TURNS_OF_THE_NOTE_LIST_EACH_WAY: usize = 4;
const KEYS_OF_A_PASS: usize = 50;
const TYPED_WORDS: &str = "the quick brown fox jumps over the lazy dog ";

type Drive = fn(&mut VirtualScreen) -> Result<(), String>;

/// What runs a scenario.
pub enum RunBy {
    /// `measure-layer-scenarios`, on the test host and off the screen.
    MeasuringProgram,
    /// The program itself in its window, driven through its steps.
    Program(ProgramSteps),
}

/// How the program is driven through a scenario: made ready, and then a pass that is not measured, for what is done once,
/// before those that are.
#[derive(Clone, Copy)]
pub struct ProgramSteps {
    pub(super) opens_in_the_long_note: bool,
    make_ready: Drive,
    drive_a_pass: Drive,
    passes: usize,
}

/// Turns the wheel fast over the notebook view up the notebook, with the info sidebar open. The pass that is
/// not measured starts at the notebook's end, and the others where the one before stopped.
pub const SCROLL_THE_NOTEBOOK: ProgramSteps = ProgramSteps {
    opens_in_the_long_note: false,
    make_ready: |screen| {
        screen.point_at_the_window()?;
        screen.send_input("keys ctrl+2 sleep1")
    },
    drive_a_pass: |screen| screen.send_input("wheel up 100 4"),
    passes: 15,
};

/// Turns the wheel over the note list, about a click for each refresh, up from the note at the end of the
/// notebook and down again.
pub const SCROLL_THE_NOTE_LIST: ProgramSteps = ProgramSteps {
    opens_in_the_long_note: false,
    make_ready: |screen| {
        screen.point_at_the_window()?;
        screen.send_input("keys pointer480,540,1920,1080 sleep1")
    },
    drive_a_pass: |screen| {
        for turn in ["wheel up 100 16", "wheel down 100 16"] {
            for _ in 0..TURNS_OF_THE_NOTE_LIST_EACH_WAY {
                screen.send_input(turn)?;
            }
        }
        Ok(())
    },
    passes: 1,
};

/// Slides the info sidebar open and shut and the notes sidebar shut and open.
pub const SLIDE_THE_SIDEBARS: ProgramSteps = ProgramSteps {
    opens_in_the_long_note: false,
    make_ready: VirtualScreen::point_at_the_window,
    drive_a_pass: |screen| {
        screen.send_input("keys ctrl+2 sleep0.6 ctrl+2 sleep0.6 ctrl+1 sleep0.6 ctrl+1 sleep0.6")
    },
    passes: 6,
};

/// Selects a word of the long note with a double click, which shows the toolbar, and hides it with a key.
pub const FADE_THE_TOOLBAR: ProgramSteps = ProgramSteps {
    opens_in_the_long_note: true,
    make_ready: VirtualScreen::point_at_the_window,
    drive_a_pass: |screen| screen.send_input("keys click click sleep0.7 shift+Right sleep0.7"),
    passes: 12,
};

/// Types a key every 50 ms into the long note, each pass starting the same words again.
pub const TYPE_IN_A_NOTE: ProgramSteps = ProgramSteps {
    opens_in_the_long_note: true,
    make_ready: VirtualScreen::point_at_the_window,
    drive_a_pass: |screen| {
        let text: String = TYPED_WORDS.chars().cycle().take(KEYS_OF_A_PASS).collect();
        screen.send_input(&format!("type 50 {text}"))
    },
    passes: 4,
};

/// Builds the programs and takes every run of the scenarios `arguments` selects, a run of each way in turn, writing
/// their logs under `logs_folder`. The runs in the Mac app hold no quiet lease, since `livetree` grants none on the Mac
/// (docs/machines.md); they lease the display alone, as `tools/speed-mac.sh` does.
pub fn take_runs(root: &Path, logs_folder: &Path, arguments: &Arguments) -> Result<(), String> {
    if arguments.in_the_mac_app {
        taking_in_the_mac_app::build_programs(root)?;
    } else {
        build_programs(root)?;
    }
    for scenario in &arguments.selected {
        measuring::empty_folder(&logs_folder.join(scenario.name))?;
    }
    let mut screen = None;
    let quiet = if arguments.in_the_mac_app {
        None
    } else {
        Some(QuietLease::acquire()?)
    };
    for scenario in &arguments.selected {
        for number in RUNS_EACH_WAY {
            for way in Way::BOTH {
                eprintln!("{}, layers {}, run {number}", scenario.name, way.name());
                let run = Run {
                    root,
                    logs_folder,
                    scenario,
                    switches: arguments.switches(scenario, way),
                    log: log_path(logs_folder, scenario, way, number),
                };
                if arguments.in_the_mac_app {
                    run.by_the_mac_app()?;
                    continue;
                }
                match scenario.run_by {
                    RunBy::MeasuringProgram => run.by_the_measuring_program()?,
                    RunBy::Program(steps) => {
                        let screen = match &mut screen {
                            Some(screen) => screen,
                            none => none.insert(VirtualScreen::start(root, logs_folder)?),
                        };
                        run.by_the_program(screen, steps)?;
                    }
                }
            }
        }
    }
    quiet.map_or(Ok(()), QuietLease::release)
}

fn build_programs(root: &Path) -> Result<(), String> {
    for (package, feature, programs) in [
        (
            "notebook-desktop",
            "layer-switches",
            &["notebook-desktop"][..],
        ),
        (
            "notebook-test-support",
            "graphics-card",
            &[
                "measure-layer-scenarios",
                "generate-library",
                "save-viewport-anchor",
            ],
        ),
    ] {
        measuring::run_to_end(
            Command::new("cargo")
                .args(["build", "--locked", "--release", "-p", package])
                .args(["--features", feature])
                .args(programs.iter().flat_map(|program| ["--bin", program]))
                .current_dir(root),
        )?;
    }
    Ok(())
}

pub(super) struct Run<'run> {
    pub(super) root: &'run Path,
    pub(super) logs_folder: &'run Path,
    pub(super) scenario: &'run Scenario,
    pub(super) switches: Vec<String>,
    pub(super) log: PathBuf,
}

impl Run<'_> {
    fn header(&self) -> String {
        format!("{RUN}: {SWITCHES}=\"{}\"", self.switches.join(" "))
    }

    pub(super) fn new_log(&self) -> Result<File, String> {
        File::create(&self.log)
            .and_then(|mut log| writeln!(log, "{}", self.header()).map(|()| log))
            .map_err(|error| format!("cannot write {}: {error}", self.log.display()))
    }

    pub(super) fn fresh_library(&self, in_the_long_note: bool) -> Result<PathBuf, String> {
        let library = self.logs_folder.join("library.sqlite");
        measuring::copy_large_library(self.root, &library, None)?;
        if in_the_long_note {
            measuring::save_viewport_anchor(self.root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
        }
        Ok(library)
    }

    fn by_the_measuring_program(&self) -> Result<(), String> {
        let library = self.fresh_library(false)?;
        let log = self.new_log()?;
        measuring::run_to_end(
            Command::new(self.root.join(MEASURING_PROGRAM))
                .arg(self.scenario.name)
                .arg(&library)
                .args(&self.switches)
                .stdout(log),
        )
    }

    fn by_the_program(
        &self,
        screen: &mut VirtualScreen,
        steps: ProgramSteps,
    ) -> Result<(), String> {
        let library = self.fresh_library(steps.opens_in_the_long_note)?;
        measuring::wait_before_launch();
        screen.end_input();
        screen.set_program_arguments(self.switches.clone());
        let program = screen.launch(self.root, &library, &self.log)?;
        program.write_to_log(&self.header())?;
        program
            .wait_for_first_frame()
            .map_err(|why| format!("{why}: see {}", self.log.display()))?;
        thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
        (steps.make_ready)(screen)?;
        (steps.drive_a_pass)(screen)?;
        thread::sleep(WAIT_AFTER_THE_LAST_INPUT);
        write_moment(&program, SCENARIO_STARTED)?;
        for _ in 0..steps.passes {
            (steps.drive_a_pass)(screen)?;
        }
        thread::sleep(WAIT_AFTER_THE_LAST_INPUT);
        write_moment(&program, SCENARIO_STOPPED)?;
        program.stop();
        Ok(())
    }
}

fn write_moment(program: &RunningProgram, moment: &str) -> Result<(), String> {
    program.write_to_log(&format!(
        "{moment}: {WALL_CLOCK}={:.3}",
        measuring::unix_milliseconds()
    ))
}
