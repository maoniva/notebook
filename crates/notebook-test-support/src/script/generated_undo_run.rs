use std::fmt;

use crate::script::caught;
use crate::script::generated_run::{shortest_failing, start_devices};
use crate::sync_harness::HarnessServer;
use acting::Acting;
use schedule::{Entry, LibraryShape, Schedule};

mod acting;
mod history;
mod schedule;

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

fn scene_text(library_shape: LibraryShape) -> String {
    let mut text = String::from("devices A B\n");
    for note in 1..=library_shape.notes {
        text.push_str("note\n");
        for line in BLOCK_LINES {
            text.push_str("  ");
            text.push_str(&line.replace("{n}", &note.to_string()));
            text.push('\n');
        }
    }
    let height = library_shape.app_area_height;
    format!(
        "{text}host linux desktop\napp area 1200 by {height}\nlaunched at 2026-11-19 09:00:00\nsidebars at first launch of the app\n"
    )
}

/// A generated run of what a person, the platform and another device do to a notebook, with Undo and Redo mixed in,
/// made from a seed (`docs/design/scripts.md`, "Generated undo runs").
///
/// Each Undo and Redo is checked as it is taken, and the run ends by undoing everything and redoing everything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedUndoRun {
    /// The seed the run is made from.
    pub seed: u64,
    /// How many entries the run has, each something done once, such as a word typed or a note deleted.
    pub length: usize,
    /// Steps taken once everything is undone and redone, such as one that fails, to see what a failing run says.
    pub last_steps: Vec<String>,
}

/// A generated undo run that failed: its seed, and the shortest run made from it that fails, as a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedUndoRunFailure {
    /// The seed.
    pub seed: u64,
    /// How many entries the shortest failing run kept of the seed's.
    pub entries: usize,
    /// What the shortest failing run found wrong.
    pub message: String,
    /// The steps of the shortest failing run up to where it failed, as a script.
    pub script: String,
}

impl fmt::Display for GeneratedUndoRunFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the generated undo run of seed {} fails, and its shortest failing run keeps {} entries: {}\nits steps:\n{}",
            self.seed, self.entries, self.message, self.script
        )
    }
}

impl std::error::Error for GeneratedUndoRunFailure {}

struct Failed {
    message: String,
    script: String,
}

impl GeneratedUndoRun {
    /// Runs the entries of the seed, and, when the run fails, shrinks it to the shortest that fails.
    ///
    /// # Errors
    ///
    /// Returns the seed, what is wrong and the steps of the shortest failing run.
    pub fn run(&self) -> Result<(), GeneratedUndoRunFailure> {
        let schedule = Schedule::of_seed(self.seed, self.length);
        let library_shape = schedule.library_shape;
        let Err(failed) = self.run_entries(library_shape, &schedule.entries) else {
            return Ok(());
        };
        let shortest = shortest_failing(&schedule.entries, |entries| {
            self.run_entries(library_shape, entries).is_err()
        });
        let failed = self
            .run_entries(library_shape, &shortest)
            .err()
            .unwrap_or(failed);
        Err(GeneratedUndoRunFailure {
            seed: self.seed,
            entries: shortest.len(),
            message: failed.message,
            script: failed.script,
        })
    }

    fn run_entries(&self, library_shape: LibraryShape, entries: &[Entry]) -> Result<(), Failed> {
        let scene = scene_text(library_shape);
        let first_line = scene.lines().count() + 1;
        let mut acting = None;
        let taken = caught(|| {
            let run = start_devices(&scene, HarnessServer::default())?;
            let acting = acting.insert(Acting::new(run, first_line, library_shape));
            acting.begin()?;
            for entry in entries {
                acting.act_out(*entry)?;
            }
            acting.undo_and_redo_everything()?;
            acting.take_last(&self.last_steps)
        });
        taken.map_err(|message| {
            let lines = acting.map(|acting| acting.lines).unwrap_or_default();
            Failed {
                message,
                script: format!("{scene}\n{}\n", lines.join("\n")),
            }
        })
    }
}
