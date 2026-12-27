use host_test::TestKeyStore;
use notebook_app::KeyStoreServices;
use notebook_model::NoteId;
use sync_protocol::LibraryId;
use sync_test_server::contract::ContractServer;

use std::path::Path;

use notebook_store::Save;
use notebook_sync_contract::ToApp;

use crate::generated_library::{copy_library_file, make_library_file};
use crate::script::Failure;
use crate::script::recorded_storage::LibraryWrite;
use crate::script::run::setting_checks::store_setting_lines;
use crate::script::run::{DeviceSync, ScriptRun};
use crate::script::scene::{HostKind, Scene};
use crate::script::scripted_sync::ScriptedSync;
use crate::script::steps::BlockName;
use crate::script::sync_steps::SyncStep;
use crate::sync_harness::{AppSide, RoundDone, RoundEnd};

impl ScriptRun {
    pub(super) fn remote_change_of_text(
        &mut self,
        block: BlockName,
        text: &str,
    ) -> Result<ToApp, String> {
        let block = self.names.block(block)?;
        self.scripted_sync
            .as_mut()
            .ok_or("the scene's app syncs through no scripted sync engine")?
            .change_of_block_text(block, text)
    }

    pub(super) fn send_remote_change(&mut self, change: ToApp) -> Result<(), String> {
        self.scripted_sync
            .as_ref()
            .ok_or("the scene's app syncs through no scripted sync engine")?
            .send(change);
        self.take_engine_message();
        Ok(())
    }

    fn scripted_engine(&self) -> Result<&ScriptedSync, String> {
        self.scripted_sync.as_ref().ok_or_else(|| {
            "the scene names no scripted sync engine, as in \"sync engine scripted\"".to_owned()
        })
    }

    fn take_engine_message(&mut self) {
        self.host.pass_thread_wakes();
        self.take_requests();
    }

    pub(super) fn take_sync_step(&mut self, step: &SyncStep) -> Result<(), String> {
        match step {
            SyncStep::ExpectSyncStatus(expected) => {
                let status = self.host.app().sync_status();
                if status == *expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the sync status {expected:?}, but it is {status:?}"
                    ))
                }
            }
            SyncStep::EngineSendsStatus(status) => {
                self.scripted_engine()?.send(ToApp::Status(*status));
                self.take_engine_message();
                Ok(())
            }
            SyncStep::ExpectSavesTold(expected) => {
                let told = self.scripted_engine()?.take_saves_told();
                if told == *expected {
                    Ok(())
                } else {
                    Err(format!(
                        "expected the sync engine to be told of {expected} saves, but it was told of {told}"
                    ))
                }
            }
            SyncStep::Server(_) => Err(
                "the server is the server of several devices, and the scene names none".to_owned(),
            ),
            SyncStep::ExpectLibraryWrites(expected) => self.check_library_writes(expected),
            SyncStep::RemoteChangePutsText { block, text } => {
                let change = self.remote_change_of_text(*block, text)?;
                self.send_remote_change(change)
            }
            SyncStep::ExpectLibraryKeys(expected) => self.check_library_keys(*expected),
            SyncStep::ExpectRoundStatuses(expected) => self.check_round_statuses(expected),
            SyncStep::Sync { .. }
            | SyncStep::KeysReachEveryDevice
            | SyncStep::ExpectServerLibraries(_)
            | SyncStep::ExpectEveryDeviceOnTheOldestLibrary
            | SyncStep::ServerDeletesEveryLibrary
            | SyncStep::ServerStartsNextGenerations
            | SyncStep::ServerLosesTheNextPullReply
            | SyncStep::ExpectSyncsTwiceWithNothingNew
            | SyncStep::ExpectSameRows
            | SyncStep::ExpectLiveNotesHoldBlocks
            | SyncStep::ExpectUniqueOrderKeysAndNotebookNames
            | SyncStep::ExpectTextInLiveNote(_)
            | SyncStep::ExpectWordIgnored(_) => {
                Err("the step is one of several devices, and the scene names no devices".to_owned())
            }
        }
    }

    fn check_library_writes(&self, expected: &[LibraryWrite]) -> Result<(), String> {
        let writes = self.storage.take_library_writes();
        if writes == expected {
            Ok(())
        } else {
            Err(format!(
                "expected the library writes {expected:?}, but they are {writes:?}"
            ))
        }
    }

    /// Runs a round of this device's engine on `server` until `end`, passing what the engine sends to the app; a
    /// device that crashes is launched again on its library file, with an engine that knows nothing of before.
    pub fn run_round(
        &mut self,
        server: &mut dyn ContractServer,
        end: RoundEnd,
    ) -> Result<RoundDone, String> {
        let engine = self
            .sync
            .as_mut()
            .and_then(|sync| sync.engine.as_mut())
            .ok_or("the scene names no devices, so no device syncs")?;
        let host = &mut self.host;
        let mut pass_wakes = || {
            host.pass_thread_wakes();
            host.answer_key_store_requests();
        };
        let done = engine.run_round(server, &mut AppSide::Woken(&mut pass_wakes), end)?;
        if let Some(sync) = self.sync.as_mut() {
            sync.last_round_statuses.clone_from(&done.statuses);
        }
        self.take_requests();
        if done.crashed {
            self.launch_again(None)?;
            self.take_requests();
        }
        let app = self.host.app();
        let notes: Vec<NoteId> = app.notes().iter().map(|summary| summary.id).collect();
        app.with_loaded_run(|run| self.names.follow(&notes, run));
        Ok(done)
    }

    fn check_round_statuses(
        &self,
        expected: &[notebook_sync_contract::SyncStatus],
    ) -> Result<(), String> {
        let told = &self
            .sync
            .as_ref()
            .ok_or("the scene names no devices, so no device syncs")?
            .last_round_statuses;
        if told == expected {
            Ok(())
        } else {
            Err(format!(
                "expected the last round to tell the statuses {expected:?}, but it told {told:?}"
            ))
        }
    }

    pub(super) fn hand_over_key_store(&mut self) -> Result<(), String> {
        match self.sync.as_mut().and_then(|sync| sync.key_store.take()) {
            Some(key_store) => self.host.use_key_store(key_store),
            None => Ok(()),
        }
    }

    fn check_library_keys(&mut self, expected: usize) -> Result<(), String> {
        let service = KeyStoreServices::of_tests().library_keys;
        let held = self
            .host
            .key_store()
            .ok_or("the app's host answers from no test key store")?
            .shared_accounts(&service)
            .len();
        if held == expected {
            Ok(())
        } else {
            Err(format!(
                "expected the key store to hold {expected} library keys, but it holds {held}"
            ))
        }
    }

    pub(in crate::script) fn app(&self) -> &notebook_app::NotebookApp {
        self.host.app()
    }

    /// Every notebook, note and block this device's library file holds.
    pub fn library_rows(&self) -> Result<crate::LibraryRows, String> {
        self.sync
            .as_ref()
            .and_then(|sync| sync.engine.as_ref())
            .ok_or("the scene names no devices, so no device syncs")?
            .read_library_rows()
    }

    /// The library this device's engine is signed in to, once it is.
    pub fn sync_library(&self) -> Option<LibraryId> {
        self.sync
            .as_ref()
            .and_then(|sync| sync.engine.as_ref())
            .and_then(crate::sync_harness::DeviceEngine::library)
    }

    /// A key store that holds this device's library keys, now and later, for another device to share them with.
    pub fn library_keys(&mut self) -> Option<TestKeyStore> {
        self.host
            .key_store()
            .map(|key_store| key_store.another_device())
    }

    /// Makes this device's key store share its library keys with `others` from now on, as when both devices are
    /// signed in to one account, and has its engine read the key store again at its next round.
    pub fn share_library_keys_with(&mut self, others: &TestKeyStore) -> Result<(), String> {
        self.host
            .key_store()
            .ok_or("the app's host answers from no test key store")?
            .share_items_with(others);
        if let Some(engine) = self.sync.as_mut().and_then(|sync| sync.engine.as_mut()) {
            engine.read_key_store_again();
        }
        Ok(())
    }
}

/// A device of a script of several devices, as its run starts: its name, its sync, the server, and whether it holds the
/// scene's library first or takes it from the server, or starts apart from the others.
pub struct DeviceStart<'a> {
    pub name: &'a str,
    pub sync: DeviceSync,
    pub server: &'a mut dyn ContractServer,
    pub holds_the_library_first: bool,
    pub apart: bool,
}

/// Makes the library file at `path` and stores in it the values the scene's `setting` lines give it.
///
/// The file is the scene's, `save`, for a run of one device, for the device that holds it first, which then starts a
/// library and pushes it, and for a device that starts apart, which syncs nothing before its app launches; it is a new
/// file, which joins the library and pulls it, for every other device. The scene's library is a copy of
/// `SceneLibrary::file_to_copy` when there is one: the saved file it names, or its recipe's made once for the run.
pub fn made_library(
    scene: &Scene,
    save: Save,
    path: &Path,
    host: HostKind,
    device: Option<DeviceStart<'_>>,
) -> Result<Option<DeviceSync>, Failure> {
    let device_name = device.as_ref().map(|device| device.name);
    let file_to_copy = scene.library.file_to_copy();
    let sync =
        prepared_library(save, file_to_copy.as_deref(), path, device).map_err(|message| {
            Failure {
                line: scene.first_step_line,
                message,
            }
        })?;
    store_setting_lines(scene, device_name, host, path)?;
    Ok(sync)
}

fn prepared_library(
    save: Save,
    file_to_copy: Option<&Path>,
    path: &Path,
    device: Option<DeviceStart<'_>>,
) -> Result<Option<DeviceSync>, String> {
    let made = |save| {
        file_to_copy
            .map_or_else(
                || make_library_file(save, path),
                |file| copy_library_file(file, path),
            )
            .map_err(|error| format!("the library cannot be made: {error}"))
    };
    let Some(DeviceStart {
        mut sync,
        server,
        holds_the_library_first,
        apart,
        ..
    }) = device
    else {
        made(save)?;
        return Ok(None);
    };
    if holds_the_library_first || apart {
        made(save)?;
    }
    if apart {
        return Ok(Some(sync));
    }
    let key_store = sync
        .key_store
        .as_mut()
        .ok_or("the device has no key store")?;
    crate::sync_harness::sync_library_file(path, key_store, server, sync.seed)
        .map_err(|error| format!("the device's library cannot sync: {error}"))?;
    Ok(Some(sync))
}
