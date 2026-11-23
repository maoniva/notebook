use notebook_model::NoteId;
use sync_test_server::MemoryServer;

use std::path::Path;

use notebook_store::Save;
use notebook_sync_contract::ToApp;

use crate::generated_library::make_library_file;
use crate::script::run::{DeviceSync, ScriptRun};
use crate::script::sync_steps::SyncStep;
use crate::sync_harness::{AppSide, RoundDone, RoundEnd};

impl ScriptRun {
    pub(super) fn take_sync_step(&mut self, step: &SyncStep) -> Result<(), String> {
        match step {
            SyncStep::ExpectSyncStatus(expected) => {
                let line = self.host.app().sync_status_line();
                if line == expected.as_deref() {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the sync status line {expected:?}, but it is {line:?}"
                    ))
                }
            }
            SyncStep::EngineSendsStatus(status) => {
                let engine = self.scripted_sync.as_ref().ok_or(
                    "the scene names no scripted sync engine, as in \"sync engine scripted\"",
                )?;
                engine.send(ToApp::Status(*status));
                self.host.pass_thread_wakes();
                self.take_requests();
                Ok(())
            }
            SyncStep::Server(_) => Err(
                "the server is the server of several devices, and the scene names none".to_owned(),
            ),
            SyncStep::ExpectLibraryWrites(expected) => {
                let writes = self.storage.take_library_writes();
                if writes == *expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the library writes {expected:?}, but they are {writes:?}"
                    ))
                }
            }
            SyncStep::RemoteChangePutsText { block, text } => {
                let block = self.names.block(*block)?;
                self.scripted_sync
                    .as_mut()
                    .ok_or("the scene's app syncs through no scripted sync engine")?
                    .put_block_text(block, text)?;
                self.host.pass_thread_wakes();
                self.take_requests();
                Ok(())
            }
            SyncStep::Sync { .. } => {
                Err("a round syncs a device, and the scene names no devices".to_owned())
            }
        }
    }

    /// Runs a round of this device's engine on `server` until `end`, passing what the engine sends to the app; a
    /// device that crashes is launched again on its library file, with an engine that knows nothing of before.
    pub fn run_round(
        &mut self,
        server: &mut MemoryServer,
        end: RoundEnd,
    ) -> Result<RoundDone, String> {
        let engine = self
            .sync
            .as_mut()
            .and_then(|sync| sync.engine.as_mut())
            .ok_or("the scene names no devices, so no device syncs")?;
        let host = &mut self.host;
        let mut pass_wakes = || host.pass_thread_wakes();
        let done = engine.run_round(server, &mut AppSide::Woken(&mut pass_wakes), end)?;
        self.take_requests();
        if done.crashed {
            self.launch_again(None)?;
            self.take_requests();
        }
        let app = self.host.app();
        let notes: Vec<NoteId> = app.notes().iter().map(|summary| summary.id).collect();
        self.names.follow(&notes, app.loaded_run());
        Ok(done)
    }
}

/// A device of a script of several devices, as its run starts: its sync, the server, and whether it holds the
/// scene's library first or takes it from the server.
pub struct DeviceStart<'a> {
    pub sync: DeviceSync,
    pub server: &'a mut MemoryServer,
    pub holds_the_library_first: bool,
}

/// Makes the library file at `path`: the scene's, `save`, for a run of one device or for the device that holds it
/// first, which then pushes it; a new file, which pulls it, for every other device.
pub fn prepared_library(
    save: Save,
    path: &Path,
    device: Option<DeviceStart<'_>>,
) -> Result<Option<DeviceSync>, String> {
    let made = |save| {
        make_library_file(save, path)
            .map_err(|error| format!("the library cannot be made: {error}"))
    };
    let Some(DeviceStart {
        sync,
        server,
        holds_the_library_first,
    }) = device
    else {
        made(save)?;
        return Ok(None);
    };
    if holds_the_library_first {
        made(save)?;
    }
    crate::sync_harness::sync_library_file(path, sync.access.clone(), server, sync.seed)
        .map_err(|error| format!("the device's library cannot sync: {error}"))?;
    Ok(Some(sync))
}
