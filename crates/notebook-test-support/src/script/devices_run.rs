use std::path::PathBuf;

use crate::LibraryRows;
use crate::script::run::{DeviceStart, DeviceSync, RunPlace, ScriptRun};
use crate::script::scene::Scene;
use crate::script::spelling_steps::UnderlinedWord;
use crate::script::steps::{InputStep, Step};
use crate::script::sync_steps::{ServerStep, SyncStep};
use crate::script::{Failure, OpenScriptHost};
use crate::sync_harness::{HARNESS_START, HarnessServer, RoundEnd};
use host_test::TestKeyStore;
use sync_protocol::{LibraryId, Timestamp};
use sync_test_server::{MemoryServer, ServerSettings};

const SYNC_ALL_TURNS: usize = 8;
const MILLISECONDS_IN_A_DAY: u64 = 86_400_000;

pub(in crate::script) struct DevicesRun {
    server: HarnessServer,
    devices: Vec<(String, ScriptRun)>,
    libraries_seen: Vec<LibraryId>,
}

/// Runs `steps` on the scene's devices, each under its own host or else the one of `place`: the first device holds the
/// scene's library, starts a library and pushes it, and each other, whose key store holds the first one's library key,
/// joins it and pulls it into a library file of its own, before its app launches. Devices that start apart each hold
/// the scene's library and a key store of their own, and sync nothing before their apps launch.
pub fn take_steps_on_devices(
    scene: &Scene,
    place: RunPlace<'_>,
    open_host: &mut OpenScriptHost<'_>,
    steps: &[(usize, &Step, &str)],
) -> Result<(), (Failure, Option<PathBuf>)> {
    let mut run = DevicesRun::start(scene, place, open_host).map_err(|failure| (failure, None))?;
    let mut last_line = scene.first_step_line;
    for &(line, step, text) in steps {
        last_line = line;
        if let Err(message) = run.take(line, text, step) {
            return Err((Failure { line, message }, run.keep_library()));
        }
    }
    for (name, device) in &mut run.devices {
        if let Err(message) = device.finish() {
            let failure = Failure {
                line: last_line,
                message: format!("after the last step, on {name}: {message}"),
            };
            return Err((failure, run.keep_library()));
        }
    }
    Ok(())
}

impl DevicesRun {
    fn start(
        scene: &Scene,
        place: RunPlace<'_>,
        open_host: &mut OpenScriptHost<'_>,
    ) -> Result<Self, Failure> {
        Self::start_on(scene, place, open_host, HarnessServer::default())
    }

    pub(in crate::script) fn start_on(
        scene: &Scene,
        place: RunPlace<'_>,
        open_host: &mut OpenScriptHost<'_>,
        mut server: HarnessServer,
    ) -> Result<Self, Failure> {
        let mut devices = Vec::new();
        let shared_keys = TestKeyStore::default();
        for (index, name) in scene.devices.iter().enumerate() {
            let line = scene.first_step_line;
            let key_store = if scene.devices_apart {
                TestKeyStore::default()
            } else {
                shared_keys.another_device()
            };
            let device = DeviceStart {
                name,
                sync: DeviceSync {
                    seed: u8::try_from(index + 1).unwrap_or(u8::MAX),
                    key_store: Some(key_store),
                    engine: None,
                    last_round_statuses: Vec::new(),
                },
                server: server.contract(),
                holds_the_library_first: index == 0,
                apart: scene.devices_apart,
            };
            let own_place = RunPlace {
                host: scene.host_of_device(name, place.host),
                ..place
            };
            let run = ScriptRun::start_device(
                &scene.of_device(name),
                own_place,
                open_host,
                Some(device),
            )?
            .ok_or_else(|| Failure {
                line,
                message: "a script of several devices runs only on the test host".to_owned(),
            })?;
            devices.push((name.clone(), run));
        }
        let mut run = Self {
            server,
            devices,
            libraries_seen: Vec::new(),
        };
        run.note_libraries();
        Ok(run)
    }

    pub(in crate::script) fn take(
        &mut self,
        line: usize,
        text: &str,
        step: &Step,
    ) -> Result<(), String> {
        let taken = self.take_on_devices(line, text, step);
        self.note_libraries();
        taken
    }

    pub(in crate::script) fn device_app(&self, device: usize) -> &notebook_app::NotebookApp {
        self.devices[device].1.app()
    }

    pub(in crate::script) fn device_rows(&self, device: usize) -> Result<LibraryRows, String> {
        self.devices[device].1.library_rows()
    }

    pub(in crate::script) fn device_underlined_words(&self, device: usize) -> Vec<UnderlinedWord> {
        self.devices[device].1.underlined_words()
    }

    pub(in crate::script) fn device_handled_input(&self, device: usize) -> bool {
        self.devices[device].1.handled_last_input()
    }

    pub(in crate::script) fn finish(&mut self) -> Result<(), String> {
        for (name, device) in &mut self.devices {
            device
                .finish()
                .map_err(|message| format!("after the last step, on {name}: {message}"))?;
        }
        Ok(())
    }

    fn note_libraries(&mut self) {
        for (_, run) in &self.devices {
            if let Some(library) = run.sync_library()
                && !self.libraries_seen.contains(&library)
            {
                self.libraries_seen.push(library);
            }
        }
    }

    fn check_every_device_on_the_oldest_library(&self) -> Result<(), String> {
        let oldest = self.libraries_seen.iter().min();
        for (name, run) in &self.devices {
            let library = run.sync_library();
            if library.is_none() || library.as_ref() != oldest {
                return Err(format!(
                    "expected {name} on the oldest library, {oldest:?}, but it is on {library:?}"
                ));
            }
        }
        Ok(())
    }

    fn take_on_devices(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        match step {
            Step::On { device, step } => self
                .device(device)?
                .take(line, text, step)
                .map_err(|message| format!("on {device}: {message}")),
            Step::Sync(SyncStep::Sync {
                device: Some(device),
                end,
            }) => {
                let server = self.server.contract();
                let run = self
                    .devices
                    .iter_mut()
                    .find(|(name, _)| name == device)
                    .map(|(_, run)| run)
                    .ok_or_else(|| format!("the scene names no device {device}"))?;
                run.run_round(server, *end)
                    .map(|_| ())
                    .map_err(|message| format!("on {device}: {message}"))
            }
            Step::Sync(SyncStep::Sync { device: None, .. }) => self.sync_all(),
            Step::Input(InputStep::TimeZone(_)) => self.take_on_every_device(line, text, step),
            Step::Sync(SyncStep::Server(server_step)) => self.take_server_step(*server_step),
            Step::Sync(SyncStep::KeysReachEveryDevice) => self.share_library_keys(),
            Step::Sync(SyncStep::ExpectEveryDeviceOnTheOldestLibrary) => {
                self.check_every_device_on_the_oldest_library()
            }
            Step::Sync(
                step @ (SyncStep::ServerDeletesEveryLibrary
                | SyncStep::ServerLosesTheNextPullReply
                | SyncStep::ServerStartsNextGenerations),
            ) => self.take_memory_server_step(step),
            Step::Sync(SyncStep::ExpectServerLibraries(expected)) => {
                let held = self.memory_server()?.active_libraries().len();
                if held == *expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the server to hold {expected} libraries, but it holds {held}"
                    ))
                }
            }
            Step::Sync(check) if Self::is_check_of_every_library(check) => {
                self.check_libraries(check)
            }
            _ => Err(
                "a script of several devices takes each step on a device, as in \"on A: refresh\""
                    .to_owned(),
            ),
        }
    }

    fn take_on_every_device(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        for (name, run) in &mut self.devices {
            run.take(line, text, step)
                .map_err(|message| format!("on {name}: {message}"))?;
        }
        Ok(())
    }

    fn take_memory_server_step(&mut self, step: &SyncStep) -> Result<(), String> {
        let server = self.memory_server()?;
        match step {
            SyncStep::ServerLosesTheNextPullReply => server.lose_next_pull_reply(),
            SyncStep::ServerStartsNextGenerations => {
                for library in server.active_libraries() {
                    server.start_next_generation_by_hand(library);
                }
            }
            _ => {
                for library in server.active_libraries() {
                    server.delete_library_by_hand(library);
                }
            }
        }
        Ok(())
    }

    fn memory_server(&mut self) -> Result<&mut MemoryServer, String> {
        self.server
            .memory()
            .ok_or_else(|| "the step needs the in-memory server".to_owned())
    }

    fn take_server_step(&mut self, server_step: ServerStep) -> Result<(), String> {
        let server = self.server.contract();
        match server_step {
            ServerStep::LosesTheNextReply => {
                server.lose_next_reply();
                return Ok(());
            }
            ServerStep::ClockDaysOn(days) => {
                let now = Timestamp::new(HARNESS_START + u64::from(days) * MILLISECONDS_IN_A_DAY)
                    .ok_or("the server's clock is out of range")?;
                server.set_clock(now);
                return Ok(());
            }
            ServerStep::IsFull | ServerStep::HasRoom => {}
        }
        let library = self
            .devices
            .first()
            .and_then(|(_, run)| run.sync_library())
            .ok_or("the first device is signed in to no library")?;
        let bytes = match server_step {
            ServerStep::IsFull => ServerSettings::DEPLOYED.quota_bytes,
            ServerStep::HasRoom | ServerStep::LosesTheNextReply | ServerStep::ClockDaysOn(_) => 0,
        };
        server.set_used_bytes(library, bytes);
        Ok(())
    }

    fn share_library_keys(&mut self) -> Result<(), String> {
        let Some(((_, first), others)) = self.devices.split_first_mut() else {
            return Ok(());
        };
        let shared = first
            .library_keys()
            .ok_or("the first device's host answers from no test key store")?;
        first.share_library_keys_with(&shared)?;
        for (name, run) in others {
            run.share_library_keys_with(&shared)
                .map_err(|message| format!("on {name}: {message}"))?;
        }
        Ok(())
    }

    fn sync_all(&mut self) -> Result<(), String> {
        for _ in 0..SYNC_ALL_TURNS {
            let mut changed = false;
            for (name, run) in &mut self.devices {
                let done = run
                    .run_round(self.server.contract(), RoundEnd::AtRest)
                    .map_err(|message| format!("on {name}: {message}"))?;
                changed |= done.changed_anything();
            }
            if !changed {
                return Ok(());
            }
        }
        Err(format!(
            "expected every device to sync with nothing new within {SYNC_ALL_TURNS} turns, but each turn changed something"
        ))
    }

    const fn is_check_of_every_library(step: &SyncStep) -> bool {
        matches!(
            step,
            SyncStep::ExpectSyncsTwiceWithNothingNew
                | SyncStep::ExpectSameRows
                | SyncStep::ExpectLiveNotesHoldBlocks
                | SyncStep::ExpectUniqueOrderKeysAndNotebookNames
                | SyncStep::ExpectTextInLiveNote(_)
                | SyncStep::ExpectWordIgnored(_)
        )
    }

    fn check_libraries(&mut self, step: &SyncStep) -> Result<(), String> {
        match step {
            SyncStep::ExpectSyncsTwiceWithNothingNew => self.check_settled(),
            SyncStep::ExpectSameRows => self.check_same_rows(),
            SyncStep::ExpectLiveNotesHoldBlocks => self.check_every_library(|rows| {
                rows.live_note_without_a_block()
                    .map(|note| format!("the live note {note} holds no block"))
            }),
            SyncStep::ExpectUniqueOrderKeysAndNotebookNames => {
                self.check_every_library(LibraryRows::repeated_order_key_or_name)
            }
            SyncStep::ExpectTextInLiveNote(text) => self.check_every_library(|rows| {
                (!rows.live_note_holds(text))
                    .then(|| format!("no live note holds the text \"{text}\""))
            }),
            SyncStep::ExpectWordIgnored(word) => self.check_every_library(|rows| {
                (!rows.ignored_words.holds(word)).then(|| format!("\"{word}\" is not ignored"))
            }),
            _ => Ok(()),
        }
    }

    fn check_settled(&mut self) -> Result<(), String> {
        for turn in ["first", "second"] {
            for (name, run) in &mut self.devices {
                let done = run
                    .run_round(self.server.contract(), RoundEnd::AtRest)
                    .map_err(|message| format!("on {name}: {message}"))?;
                if done.changed_anything() {
                    return Err(format!(
                        "expected every device to sync twice with nothing new, but {name}'s {turn} round took in \
                         {} remote changes and pushed {} records",
                        done.remote_changes.len(),
                        done.records_pushed
                    ));
                }
            }
        }
        Ok(())
    }

    fn every_library(&self) -> Result<Vec<(&str, LibraryRows)>, String> {
        self.devices
            .iter()
            .map(|(name, run)| {
                run.library_rows()
                    .map(|rows| (name.as_str(), rows))
                    .map_err(|message| format!("on {name}: {message}"))
            })
            .collect()
    }

    fn check_same_rows(&self) -> Result<(), String> {
        let libraries = self.every_library()?;
        let Some(((first, first_rows), others)) = libraries.split_first() else {
            return Ok(());
        };
        for (name, rows) in others {
            if let Some(difference) = first_rows.difference_from(rows) {
                return Err(format!(
                    "expected every library to hold the same rows, but {first} and {name} differ: {difference}"
                ));
            }
        }
        Ok(())
    }

    fn check_every_library(
        &self,
        problem: impl Fn(&LibraryRows) -> Option<String>,
    ) -> Result<(), String> {
        for (name, rows) in self.every_library()? {
            if let Some(problem) = problem(&rows) {
                return Err(format!("on {name}: {problem}"));
            }
        }
        Ok(())
    }

    fn device(&mut self, device: &str) -> Result<&mut ScriptRun, String> {
        self.devices
            .iter_mut()
            .find(|(name, _)| name == device)
            .map(|(_, run)| run)
            .ok_or_else(|| format!("the scene names no device {device}"))
    }

    fn keep_library(self) -> Option<PathBuf> {
        let mut kept = None;
        for (_, run) in self.devices {
            let library = run.keep_library();
            kept.get_or_insert(library);
        }
        kept
    }
}
