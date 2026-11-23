use std::path::PathBuf;

use crate::script::run::{DeviceStart, DeviceSync, RunPlace, ScriptRun};
use crate::script::scene::Scene;
use crate::script::steps::Step;
use crate::script::sync_steps::{ServerStep, SyncStep};
use crate::script::{Failure, OpenScriptHost};
use crate::sync_harness::{HarnessServer, RoundEnd};
use host_test::TestKeyStore;
use sync_protocol::LibraryId;
use sync_test_server::ServerSettings;

const SYNC_ALL_TURNS: usize = 4;

struct DevicesRun {
    server: HarnessServer,
    devices: Vec<(String, ScriptRun)>,
    libraries_seen: Vec<LibraryId>,
}

/// Runs `steps` on the scene's devices under the host of `place`: the first device holds the scene's library, starts
/// a library and pushes it, and each other, whose key store holds the first one's library key, joins it and pulls
/// it into a library file of its own, before its app launches. Devices that start apart each hold the scene's
/// library and a key store of their own, and sync nothing before their apps launch.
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
        let mut server = HarnessServer::default();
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
                sync: DeviceSync {
                    seed: u8::try_from(index + 1).unwrap_or(u8::MAX),
                    key_store: Some(key_store),
                    engine: None,
                },
                server: &mut server.server,
                holds_the_library_first: index == 0,
                apart: scene.devices_apart,
            };
            let run = ScriptRun::start_device(scene, place, open_host, Some(device))?.ok_or_else(
                || Failure {
                    line,
                    message: "a script of several devices runs only on the test host".to_owned(),
                },
            )?;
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

    fn take(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        let taken = self.take_on_devices(line, text, step);
        self.note_libraries();
        taken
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
                let server = &mut self.server.server;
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
            Step::Sync(SyncStep::Server(server_step)) => self.take_server_step(*server_step),
            Step::Sync(SyncStep::KeysReachEveryDevice) => self.share_library_keys(),
            Step::Sync(SyncStep::ExpectEveryDeviceOnTheOldestLibrary) => {
                self.check_every_device_on_the_oldest_library()
            }
            Step::Sync(SyncStep::ServerDeletesEveryLibrary) => {
                for library in self.server.server.active_libraries() {
                    self.server.server.delete_library_by_hand(library);
                }
                Ok(())
            }
            Step::Sync(SyncStep::ExpectServerLibraries(expected)) => {
                let held = self.server.server.active_libraries().len();
                if held == *expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the server to hold {expected} libraries, but it holds {held}"
                    ))
                }
            }
            _ => Err(
                "a script of several devices takes each step on a device, as in \"on A: refresh\""
                    .to_owned(),
            ),
        }
    }

    fn take_server_step(&mut self, server_step: ServerStep) -> Result<(), String> {
        let server = &mut self.server.server;
        if server_step == ServerStep::LosesTheNextReply {
            server.lose_next_reply();
            return Ok(());
        }
        let library = self
            .devices
            .first()
            .and_then(|(_, run)| run.sync_library())
            .ok_or("the first device is signed in to no library")?;
        let bytes = match server_step {
            ServerStep::IsFull => ServerSettings::DEPLOYED.quota_bytes,
            ServerStep::HasRoom | ServerStep::LosesTheNextReply => 0,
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
                    .run_round(&mut self.server.server, RoundEnd::AtRest)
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
