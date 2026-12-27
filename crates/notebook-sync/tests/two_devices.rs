use std::path::PathBuf;

use host_test::TestKeyStore;
use notebook_settings::{SettingsDeviceFacts, SettingsPlatform};
use notebook_store::Save;
use notebook_sync::RoundEnding;
use notebook_sync_contract::{SyncEngine, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundDone, RoundEnd, sync_library_file,
};
use notebook_test_support::{ScratchFolder, make_library_file};

use crate::opened_library::{opened, rows_of};

pub const MAC: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("macos"),
    body_text_size: 13,
    replaces_misspelled_words: false,
    capitalizes_sentences: false,
};
pub const IPHONE: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("ios"),
    body_text_size: 17,
    replaces_misspelled_words: false,
    capitalizes_sentences: false,
};

/// Devices A and B, each with a library file of its own, both in the library A started.
pub struct TwoDevices {
    _folder: ScratchFolder,
    pub a_library: PathBuf,
    pub b_library: PathBuf,
    pub a_keys: TestKeyStore,
    pub b_keys: TestKeyStore,
}

impl TwoDevices {
    /// A holding `library` and B holding nothing, in the folder named `folder`, once both have synced.
    pub fn synced(server: &mut HarnessServer, folder: &str, library: Save) -> Self {
        let folder = ScratchFolder::new(folder).expect("a folder");
        let a_library = folder.path().join("a.sqlite");
        let b_library = folder.path().join("b.sqlite");
        make_library_file(library, &a_library).expect("A's library");
        make_library_file(Save::default(), &b_library).expect("B's library");
        let mut a_keys = TestKeyStore::default();
        let mut b_keys = a_keys.another_device();
        sync_library_file(&a_library, &mut a_keys, server.contract(), 1)
            .expect("A starts a library");
        sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B joins it");
        Self {
            _folder: folder,
            a_library,
            b_library,
            a_keys,
            b_keys,
        }
    }

    /// A holding `a_holds` and B holding `b_holds`, each with a library of its own on the server, once B has joined
    /// A's and crashed before it ran the first piece of part work of the kind `crash_before`.
    pub fn with_b_crashed_after_joining(
        server: &mut HarnessServer,
        folder: &str,
        a_holds: Save,
        b_holds: Save,
        crash_before: &'static str,
    ) -> Self {
        let folder = ScratchFolder::new(folder).expect("a folder");
        let a_library = folder.path().join("a.sqlite");
        let b_library = folder.path().join("b.sqlite");
        make_library_file(a_holds, &a_library).expect("A's library");
        make_library_file(b_holds, &b_library).expect("B's library");
        let mut devices = Self {
            _folder: folder,
            a_library,
            b_library,
            a_keys: TestKeyStore::default(),
            b_keys: TestKeyStore::default(),
        };
        devices.a_syncs(server);
        devices.b_syncs(server);
        devices.b_keys.share_items_with(&devices.a_keys);
        devices.b_crashes_before(server, crash_before);
        devices
    }

    /// Runs a round of B's that crashes before its first piece of part work of the kind `part_work`.
    pub fn b_crashes_before(&mut self, server: &mut HarnessServer, part_work: &'static str) {
        let done = self.b_runs_a_round(server, RoundEnd::CrashBeforePartWork(part_work));
        assert!(done.crashed);
        assert_eq!(done.endings, [] as [RoundEnding; 0]);
    }

    /// Runs a round of B's until `end`, and gives what it did.
    pub fn b_runs_a_round(&mut self, server: &mut HarnessServer, end: RoundEnd) -> RoundDone {
        let (storage, part_work) = opened(&self.b_library);
        let (mut engine, _app_end) = engine_in_foreground(part_work, 2);
        engine
            .run_round(
                server.contract(),
                &mut AppSide::Storage(&storage, &mut self.b_keys),
                end,
            )
            .expect("B's round runs")
    }

    /// Holds that both library files have a note outside Recently Deleted with a block of `text`.
    pub fn assert_both_hold(&self, text: &str) {
        for library_file in [&self.a_library, &self.b_library] {
            assert!(rows_of(library_file).live_note_holds(text), "{text}");
        }
    }

    pub fn a_syncs(&mut self, server: &mut HarnessServer) {
        sync_library_file(&self.a_library, &mut self.a_keys, server.contract(), 1)
            .expect("A syncs");
    }

    pub fn b_syncs(&mut self, server: &mut HarnessServer) {
        sync_library_file(&self.b_library, &mut self.b_keys, server.contract(), 2)
            .expect("B syncs");
    }
}

/// An engine of the device numbered `seed` on the library file that `part_work` opened, in the foreground.
pub fn engine_in_foreground(
    part_work: notebook_store::PartWorkSender,
    seed: u8,
) -> (DeviceEngine, SyncEngine) {
    let (engine, app_end) = DeviceEngine::new(part_work, seed);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    (engine, app_end)
}

/// Saves `save` to the library file at `library_file`, as its app does after an edit.
pub fn save_to(library_file: &std::path::Path, save: Save) {
    let (storage, _part_work) = opened(library_file);
    crate::opened_library::save(&storage, save);
}
