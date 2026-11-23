use std::path::PathBuf;

use crate::script::run::{DeviceStart, DeviceSync, RunPlace, ScriptRun};
use crate::script::scene::Scene;
use crate::script::steps::Step;
use crate::script::sync_steps::{ServerStep, SyncStep};
use crate::script::{Failure, OpenScriptHost};
use crate::sync_harness::{HARNESS_LIBRARY, HarnessServer, RoundEnd};
use sync_test_server::ServerSettings;

const SYNC_ALL_TURNS: usize = 4;

struct DevicesRun {
    server: HarnessServer,
    devices: Vec<(String, ScriptRun)>,
}

/// Runs `steps` on the scene's devices under the host of `place`: the first device holds the scene's library and pushes it, and
/// each other pulls it into a library of its own, before its app launches.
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
        for (index, name) in scene.devices.iter().enumerate() {
            let line = scene.first_step_line;
            let access = server
                .join_device()
                .map_err(|message| Failure { line, message })?;
            let device = DeviceStart {
                sync: DeviceSync {
                    access,
                    seed: u8::try_from(index + 1).unwrap_or(u8::MAX),
                    engine: None,
                },
                server: &mut server.server,
                holds_the_library_first: index == 0,
            };
            let run = ScriptRun::start_device(scene, place, open_host, Some(device))?.ok_or_else(
                || Failure {
                    line,
                    message: "a script of several devices runs only on the test host".to_owned(),
                },
            )?;
            devices.push((name.clone(), run));
        }
        Ok(Self { server, devices })
    }

    fn take(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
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
            Step::Sync(SyncStep::Server(server_step)) => {
                let server = &mut self.server.server;
                match server_step {
                    ServerStep::LosesTheNextReply => server.lose_next_reply(),
                    ServerStep::IsFull => {
                        server
                            .set_used_bytes(HARNESS_LIBRARY, ServerSettings::DEPLOYED.quota_bytes);
                    }
                    ServerStep::HasRoom => server.set_used_bytes(HARNESS_LIBRARY, 0),
                }
                Ok(())
            }
            _ => Err(
                "a script of several devices takes each step on a device, as in \"on A: refresh\""
                    .to_owned(),
            ),
        }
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
