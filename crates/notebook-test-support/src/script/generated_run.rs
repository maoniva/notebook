use std::fmt;
use std::path::Path;
use stored_images::StoredImageUpdate;

use crate::script::devices_run::DevicesRun;
use crate::script::run::RunPlace;
use crate::script::scene::SceneLines;
use crate::script::words::split_into_words;
use crate::script::{caught, stored_images_of_script, test_host};
use crate::sync_harness::HarnessServer;
use acting::{Acting, DEVICE_NAMES};
use schedule::{Entry, Schedule};
use sync_test_server::contract::ContractServer;

pub use schedule::shortest_failing;

mod acting;
mod owed_text;
mod schedule;

const LIBRARY_AND_HOST: &str = "notebook \"Journal\"
note
  body \"Groceries\"
note
  body \"Plan the launch\"
  body \"Book the hall\"
host linux desktop with a spell checker
app area 1200 by 800
launched at 2026-11-19 09:00:00
sidebars at first launch of the app
";

const CLOCK_OFFSET_MS: usize = 7;

/// A generated multi-device run, made from a seed.
///
/// Its schedule mixes edits on two to four devices with syncs, lost replies and crashes, on the in-memory server, after
/// which every device syncs until nothing is new and every library is checked (`docs/design/sync.md`, "Generated
/// multi-device runs").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedRun {
    /// The seed the schedule is made from.
    pub seed: u64,
    /// How many entries the schedule has, each an edit, a sync, a lost reply or a crash on one device.
    pub length: usize,
    /// Script lines taken after the checks of every library, before the devices come to rest.
    pub last_steps: Vec<String>,
}

/// A generated run that failed: its seed, and the shortest schedule made from it that fails, as a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedRunFailure {
    /// The seed.
    pub seed: u64,
    /// How many entries the shortest failing schedule kept of the seed's.
    pub entries: usize,
    /// Where the shortest failing schedule failed, and what differed.
    pub message: String,
    /// The shortest failing schedule as a script, which fails the same way when run as a file.
    pub script: String,
}

impl fmt::Display for GeneratedRunFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the generated run of seed {} fails, and its shortest failing schedule keeps {} entries: {}\nas a script:\n{}",
            self.seed, self.entries, self.message, self.script
        )
    }
}

impl std::error::Error for GeneratedRunFailure {}

struct Failed {
    message: String,
    script: String,
}

impl GeneratedRun {
    /// Runs the schedule of the seed, and, when it fails, shrinks it to the shortest that fails.
    ///
    /// # Errors
    ///
    /// Returns the seed and the shortest failing schedule as a script.
    pub fn run(&self) -> Result<(), GeneratedRunFailure> {
        if self.run_unshrunk().is_ok() {
            return Ok(());
        }
        let schedule = Schedule::of_seed(self.seed, self.length);
        let shortest = shortest_failing(&schedule.entries, |entries| {
            self.run_entries(schedule.devices, entries, HarnessServer::default())
                .is_err()
        });
        let failed = self
            .run_entries(schedule.devices, &shortest, HarnessServer::default())
            .err()
            .unwrap_or_else(|| Failed {
                message: "the shortest failing schedule passed when run again".to_owned(),
                script: String::new(),
            });
        Err(GeneratedRunFailure {
            seed: self.seed,
            entries: shortest.len(),
            message: failed.message,
            script: failed.script,
        })
    }

    /// Runs the schedule of the seed once on the in-memory server, without shrinking it when it fails.
    ///
    /// # Errors
    ///
    /// Returns the seed and the whole schedule as a script.
    pub fn run_unshrunk(&self) -> Result<(), GeneratedRunFailure> {
        let schedule = Schedule::of_seed(self.seed, self.length);
        self.run_entries(
            schedule.devices,
            &schedule.entries,
            HarnessServer::default(),
        )
        .map_err(|failed| GeneratedRunFailure {
            seed: self.seed,
            entries: schedule.entries.len(),
            message: failed.message,
            script: failed.script,
        })
    }

    /// Runs the schedule of the seed once on `server`, such as the Worker's test build through the network client,
    /// whose clock it sets to the harness's time first. A failure is not shrunk: the server keeps what each run did,
    /// so the schedule cannot be run again on it.
    ///
    /// # Errors
    ///
    /// Returns the seed and the whole schedule as a script.
    pub fn run_once_on(
        &self,
        mut server: Box<dyn ContractServer>,
    ) -> Result<(), GeneratedRunFailure> {
        let schedule = Schedule::of_seed(self.seed, self.length);
        server.set_clock(
            sync_protocol::Timestamp::new(crate::sync_harness::HARNESS_START).unwrap_or_default(),
        );
        self.run_entries(
            schedule.devices,
            &schedule.entries,
            HarnessServer::Other(server),
        )
        .map_err(|failed| GeneratedRunFailure {
            seed: self.seed,
            entries: schedule.entries.len(),
            message: failed.message,
            script: failed.script,
        })
    }

    fn run_entries(
        &self,
        devices: usize,
        entries: &[Entry],
        server: HarnessServer,
    ) -> Result<(), Failed> {
        let scene = format!(
            "devices {}\n{LIBRARY_AND_HOST}",
            DEVICE_NAMES[..devices].join(" ")
        );
        let first_line = scene.lines().count() + 1;
        let mut acting = None;
        let taken = caught(|| {
            let run = start_devices(&scene, server)?;
            let acting = acting.insert(Acting::new(run, first_line));
            for (device, name) in DEVICE_NAMES[..devices].iter().enumerate() {
                acting.take(&format!("on {name}: refresh"))?;
                acting.take(&format!(
                    "on {name}: wait {} ms",
                    CLOCK_OFFSET_MS * (device + 1)
                ))?;
            }
            for entry in entries {
                acting.act(*entry)?;
            }
            acting.settle_and_check(devices, &self.last_steps)
        });
        taken.map_err(|message| {
            let lines = acting.map(|acting| acting.lines).unwrap_or_default();
            Failed {
                message: format!("line {}: {message}", first_line + lines.len()),
                script: format!("{scene}\n{}\n", lines.join("\n")),
            }
        })
    }
}

pub(in crate::script) fn start_devices(
    scene_text: &str,
    server: HarnessServer,
) -> Result<DevicesRun, String> {
    let mut scene_lines = SceneLines::default();
    let mut last_line = 0;
    for (line, text) in (1..).zip(scene_text.lines()) {
        last_line = line;
        scene_lines.read(line, &split_into_words(text.trim())?)?;
    }
    let scene = scene_lines
        .complete(last_line + 1)
        .map_err(|failure| failure.message)?;
    let stored_images = stored_images_of_script(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/generated-run.script"
        )),
        StoredImageUpdate::default(),
    );
    let place = RunPlace {
        host: *(scene.hosts.first()).ok_or("the scene names no host")?,
        stored_images: &stored_images,
    };
    DevicesRun::start_on(
        &scene,
        place,
        &mut |app, state, _, _| Ok(Some(test_host(app, state))),
        server,
    )
    .map_err(|failure| failure.message)
}
