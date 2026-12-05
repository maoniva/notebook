use std::fmt;
use std::path::{Path, PathBuf};

use interface_kit::{DescribesControls, Role};
use stored_images::StoredImageUpdate;

use crate::random::SeededNumbers;
use crate::script::described_steps::HeldControl;
use crate::script::launch_time::utc_words;
use crate::script::run::ScriptRun;
use crate::script::run::described_checks::{held_words, states_of};
use crate::script::scene::{HostKind, SceneLines};
use crate::script::steps::read_step;
use crate::script::words::split_into_words;
use crate::script::{run_script, stored_images_of_script, test_host};

const BLOCK_LINES: [&str; 9] = [
    "large heading \"Heading {n}\"",
    "body \"Some text {n}\" bold 0 to 4",
    "bullet \"A bullet {n}\"",
    "bullet indent 1 \"A child bullet {n}\"",
    "numbered \"First step {n}\"",
    "numbered \"Second step {n}\"",
    "checkbox unchecked \"A task {n}\"",
    "checkbox checked indent 1 \"A task done {n}\" italic 2 to 6",
    "body \"Last words {n}\"",
];

const NOTES: usize = 6;

const HOST: &str = "host linux desktop
app area 1200 by 360
launched at 2026-11-19 09:00:00
sidebars at first launch of the app
";

/// The library the run starts from, written in the script: six notes of nine blocks of every kind, each
/// block's text ending in its note's number so that the note list tells them apart, and the host.
fn library_and_host() -> String {
    let mut text = String::new();
    for note in 1..=NOTES {
        text.push_str("note\n");
        for line in BLOCK_LINES {
            text.push_str(&format!("  {}\n", line.replace("{n}", &note.to_string())));
        }
    }
    text.push_str(HOST);
    text
}

const TALL_WINDOW: &str = "window placed 1200 by 900";

const EDITS: [&str; 14] = [
    "press key return",
    "press key backspace",
    "press keys for move up",
    "press keys for move down",
    "press keys for move to note start",
    "press keys for move to note end",
    "press keys for move word left",
    "press keys for move blocks up",
    "press keys for move blocks down",
    "press keys for indent",
    "press keys for outdent",
    "press keys for bold",
    "press keys for extend selection down",
    "press keys for extend selection up",
];

/// A generated run of edits through the app on the test host, with scrolls between that let blocks go, then Undo
/// until nothing is left and Redo until nothing is left, made from a seed.
///
/// The app is first run without the edits and with them, to learn what each note holds and when it was created
/// before and after them. The run is then a script with those as literals: after undoing everything, every note's
/// blocks and created time are the library's at the start, and after redoing everything they are those the edits
/// made, and the note list, read from the library file once the app is launched again, is the one the edits left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratedUndoRun {
    /// The seed the edits are made from.
    pub seed: u64,
    /// How many edits, scrolls and saves the run takes.
    pub length: usize,
}

/// A generated undo run that failed: its seed, where it failed, and the run as a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedUndoRunFailure {
    /// The seed.
    pub seed: u64,
    /// Where the run failed, and what differed.
    pub message: String,
    /// The run as a script, which fails the same way when run as a file.
    pub script: String,
}

impl fmt::Display for GeneratedUndoRunFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the generated undo run of seed {} fails: {}\nas a script:\n{}",
            self.seed, self.message, self.script
        )
    }
}

impl std::error::Error for GeneratedUndoRunFailure {}

impl GeneratedUndoRun {
    /// Runs the edits of the seed, and then the script that undoes and redoes them.
    ///
    /// # Errors
    ///
    /// Returns the seed, where the run failed and the run as a script.
    pub fn run(&self) -> Result<(), GeneratedUndoRunFailure> {
        let fail = |message: String, script: String| GeneratedUndoRunFailure {
            seed: self.seed,
            message,
            script,
        };
        let written = self
            .script()
            .map_err(|message| fail(message, String::new()))?;
        run_script(&script_place(), &written).map_err(|failure| {
            fail(
                format!("line {}: {}", failure.line, failure.message),
                written,
            )
        })
    }

    /// The script that takes the edits of the seed, undoes them all and redoes them all, with what the notes hold
    /// before and after the edits written in it, learned by running the edits once.
    ///
    /// # Errors
    ///
    /// Returns where running the edits to learn what the notes hold failed.
    pub fn script(&self) -> Result<String, String> {
        write_script(&self.steps())
    }

    fn steps(&self) -> Vec<String> {
        let mut numbers = SeededNumbers::new(self.seed);
        let mut steps = Vec::new();
        for typed in 1..=self.length {
            let step = match numbers.number_from(0, 11) {
                0..=2 => format!("type \" t{typed}.\""),
                3..=6 => {
                    let edit = numbers.number_from(0, u32::try_from(EDITS.len() - 1).unwrap_or(0));
                    EDITS[usize::try_from(edit).unwrap_or(0)].to_owned()
                }
                7 | 8 => {
                    let way = if numbers.chance(1, 2) { "up" } else { "down" };
                    let rounds = numbers.number_from(1, 8);
                    format!("repeat {rounds} times, scroll 10 lines {way}, refresh")
                }
                9 => "wait 800 ms".to_owned(),
                _ => {
                    let up = numbers.number_from(10, 40);
                    steps.push(format!("repeat {up} times, press keys for move up"));
                    let lines = numbers.number_from(4, 24);
                    steps.push(format!(
                        "repeat {lines} times, press keys for extend selection down"
                    ));
                    "press keys for delete backward".to_owned()
                }
            };
            steps.push(step);
            steps.push("refresh".to_owned());
        }
        steps
    }
}

fn script_place() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/generated-undo-run.script")
}

/// Runs the app once without `edits` and once with them, to read what every note holds before and after them, and
/// writes the script that takes them,
/// undoes them all and redoes them all, checking both.
fn write_script(edits: &[String]) -> Result<String, String> {
    let mut lines: Vec<String> = [
        "refresh",
        "refresh",
        "wait 300 ms",
        "refresh",
        "window gains focus",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut before_edits = Learning::start()?;
    before_edits.take_all(&lines)?;
    let before = before_edits.read_notes()?;
    let mut after_edits = Learning::start()?;
    after_edits.take_all(&lines)?;
    after_edits.take_all(edits)?;
    let after = after_edits.read_notes()?;
    lines.extend(edits.iter().cloned());
    let presses = edits.len() + 1;
    lines.push(format!(
        "repeat {presses} times, press keys for undo, refresh"
    ));
    lines.extend(before);
    lines.push(format!(
        "repeat {presses} times, press keys for redo, refresh"
    ));
    lines.extend(after);
    lines.extend(after_edits.read_note_list()?);
    lines.push("wait 400 ms".to_owned());
    lines.push("refresh".to_owned());
    Ok(format!("{}\n{}\n", library_and_host(), lines.join("\n")))
}

struct Learning {
    run: ScriptRun,
    line: usize,
}

impl Learning {
    fn start() -> Result<Self, String> {
        let mut scene_lines = SceneLines::default();
        let mut last_line = 0;
        for (line, text) in (1..).zip(library_and_host().lines()) {
            last_line = line;
            scene_lines.read(line, &split_into_words(text.trim())?)?;
        }
        let scene = scene_lines
            .complete(last_line + 1)
            .map_err(|failure| failure.message)?;
        let stored_images = stored_images_of_script(&script_place(), StoredImageUpdate::default());
        let run = ScriptRun::start(
            &scene,
            HostKind::LinuxDesktop,
            &stored_images,
            &mut |app, state, _, _| Ok(Some(test_host(app, state))),
        )
        .map_err(|failure| failure.message)?
        .ok_or("the test host passed over the run")?;
        Ok(Self {
            run,
            line: last_line,
        })
    }

    fn take(&mut self, text: &str) -> Result<(), String> {
        self.line += 1;
        let words = split_into_words(text)?;
        let step = read_step(&words).unwrap_or_else(|| Err(format!("\"{text}\" is not a step")))?;
        self.run
            .take(self.line, text, &step)
            .map_err(|message| format!("{text}: {message}"))
    }

    fn take_all(&mut self, steps: &[String]) -> Result<(), String> {
        steps.iter().try_for_each(|step| self.take(step))
    }

    /// Loads each note whole in turn, from the first, and gives the steps that do so, each followed by the
    /// expectation of what the note holds, and then the expectations of how many notes there are and when each was
    /// created.
    fn read_notes(&mut self) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        let notes = self.run.app().notes().len();
        for note in 1..=notes {
            let to_note: &[&str] = if note == 1 {
                &["press keys for move to notebook start"]
            } else {
                &["press keys for move right", "press keys for move right"]
            };
            for step in to_note
                .iter()
                .chain(&["refresh", "press keys for select all", "refresh"])
            {
                self.take(step)?;
                lines.push((*step).to_owned());
            }
            let blocks = self
                .run
                .note_block_lines(note)?
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("expect note {note} blocks {blocks}"));
        }
        lines.push(format!("expect note count {notes}"));
        for (note, summary) in (1..).zip(self.run.app().notes()) {
            lines.push(format!(
                "expect note {note} created at {}",
                utc_words(summary.created)
            ));
        }
        Ok(lines)
    }

    /// Saves, launches the app again so that the notes' summaries are read from the library file, grows the window
    /// until the note list shows every row, and gives the steps with the expectation of what it shows.
    fn read_note_list(&mut self) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        for step in [
            "wait 800 ms",
            "launch again",
            "refresh",
            "refresh",
            TALL_WINDOW,
            "refresh",
            "refresh",
        ] {
            self.take(step)?;
            lines.push(step.to_owned());
        }
        lines.push(format!(
            "expect list \"Note List\" holds {}",
            self.note_list_rows()
        ));
        Ok(lines)
    }

    fn note_list_rows(&self) -> String {
        let described = self.run.app().control_descriptions();
        let described = described.as_slice();
        let list = described
            .iter()
            .find(|control| control.role == Role::List && control.label == "Note List")
            .map(|control| control.id);
        let rows: Vec<HeldControl> = described
            .iter()
            .filter(|control| list.is_some() && control.parent == list)
            .map(|control| HeldControl {
                role: control.role,
                label: control.label.clone(),
                states: states_of(control),
            })
            .collect();
        held_words(&rows)
    }
}
