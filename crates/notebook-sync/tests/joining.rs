use std::path::{Path, PathBuf};

use host_test::TestKeyStore;
use notebook_store::{RequestNumber, Save, Storage, StorageAnswer, StorageRequest};
use notebook_sync::{AccountRequest, RoundEnding, SyncPartWork};
use notebook_sync_contract::{KeyStore, KeyStoreRequest, SyncEngine, ToApp, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundDone, RoundEnd, answer_key_store_request,
    key_store_items, write_key_store_item,
};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{
    DeviceId, DeviceKey, ErrorReply, Generation, LibraryId, ServerFailure, SyncServer,
};
use sync_test_server::contract::ContractServer;

use crate::answered_by::AnsweredBy;
use crate::notes::library_of_notes;
use crate::opened_library::opened;
use crate::two_devices::engine_in_foreground;

const LIBRARY_STARTED_BY_DEVICE_1: &str = "01a3185c50017083992f59441ad30e9b";
const LIBRARY_STARTED_BY_DEVICE_2: &str = "01a3185c50027790a471fe0a2d88734b";
const LIBRARY_STARTED_BY_DEVICE_2_AFTER_SKIPPING_DEVICE_1S: &str =
    "01a3185c500270709c87b76bb40d24db";
const LIBRARY_HELD_BY_NO_SERVER_AND_OLDER_THAN_ANY: &str = "00000000000170008000000000000001";

const DEVICE_KEY_ITEM_OF_DEVICE_1: &str =
    "01524131a3846b6d43282ccb4ea6b78dd4754b792bf847d803c58d360b47a065d8";
const DEVICE_KEY_ITEM_OF_DEVICE_2: &str =
    "0183dab38eb8c07a50170d5bc4548cab33a8fe287c831fe222d5ca6ba477dc3f37";
const DEVICE_KEY_ITEM_OF_DEVICE_3: &str =
    "01c9129d8d2c310fbf4320792fd6e9aa4b2ddea6b979d15ac0b82fe2a16ddd5969";
const LIBRARY_KEY_ITEM_OF_DEVICE_1: &str = "016312e084e5d091aa89b62d23c6297b55";
const LIBRARY_KEY_ITEM_OF_DEVICE_2: &str = "0192138986587d5a3d617ab4579eaeb896";
const LIBRARY_KEY_ITEM_OF_DEVICE_2_AFTER_SKIPPING: &str = "01ac1c7dc499537c31d6c0840c3177b8a0";
const DEVICE_ID_OF_DEVICE_2: &str =
    "66a23acd4f24d2b2b89e783bbb3ebea641e45a7661e55d6205325fe654cbda48";

const SESSIONS_OF_THE_HARNESS_START_EXPIRE_AT: u64 = 1_800_604_800_000;
const MORE_THAN_A_DAY_BEFORE_THEY_EXPIRE: u64 = 1_800_518_399_999;
const _: () = assert!(SESSIONS_OF_THE_HARNESS_START_EXPIRE_AT > MORE_THAN_A_DAY_BEFORE_THEY_EXPIRE);
const A_DAY_BEFORE_THEY_EXPIRE: u64 = 1_800_518_400_000;

fn bytes_of(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digits"))
        .collect()
}

fn hex_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .map(|digit| char::from(b"0123456789abcdef"[usize::from(digit)]))
        .collect()
}

fn library(hex: &str) -> LibraryId {
    LibraryId::new(bytes_of(hex).try_into().expect("16 bytes"))
}

#[derive(Debug, PartialEq, Eq)]
enum Asked {
    Claim(LibraryId),
    ReadAdmissionCounter(LibraryId),
    Admit(LibraryId),
    Challenge(LibraryId),
    Session(LibraryId),
    Prepare(LibraryId),
    DeleteLibrary(LibraryId),
}

fn asked(done: &RoundDone) -> Vec<Asked> {
    done.account_requests
        .iter()
        .map(|request| match request {
            AccountRequest::Claim(library, _) => Asked::Claim(*library),
            AccountRequest::ReadAdmissionCounter(library) => Asked::ReadAdmissionCounter(*library),
            AccountRequest::Admit(library, _) => Asked::Admit(*library),
            AccountRequest::Challenge(library, _) => Asked::Challenge(*library),
            AccountRequest::Session(library, _) => Asked::Session(*library),
            AccountRequest::Prepare(signed) => Asked::Prepare(signed.library),
            AccountRequest::DeleteLibrary(signed) => Asked::DeleteLibrary(signed.library),
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum KeyStoreAsked {
    ReadEvery(KeyStore),
    Write(KeyStore, String, String),
    Delete(KeyStore, String),
}

fn key_store_asked(done: &RoundDone) -> Vec<KeyStoreAsked> {
    done.key_store_requests
        .iter()
        .map(|request| match request {
            KeyStoreRequest::ReadEvery(store) => KeyStoreAsked::ReadEvery(*store),
            KeyStoreRequest::Write {
                store,
                account,
                value,
            } => KeyStoreAsked::Write(*store, account.clone(), hex_of(&value.0)),
            KeyStoreRequest::Delete { store, account } => {
                KeyStoreAsked::Delete(*store, account.clone())
            }
        })
        .collect()
}

const fn read_device_key() -> KeyStoreAsked {
    KeyStoreAsked::ReadEvery(KeyStore::DeviceKey)
}

const fn read_library_keys() -> KeyStoreAsked {
    KeyStoreAsked::ReadEvery(KeyStore::LibraryKeys)
}

fn write_device_key(item: &str) -> KeyStoreAsked {
    KeyStoreAsked::Write(KeyStore::DeviceKey, "device".to_owned(), item.to_owned())
}

fn write_library_key(library_hex: &str, item: &str) -> KeyStoreAsked {
    KeyStoreAsked::Write(
        KeyStore::LibraryKeys,
        library(library_hex).to_text(),
        item.to_owned(),
    )
}

fn library_key_item(byte: u8) -> Vec<u8> {
    let mut value = vec![1];
    value.extend_from_slice(&[byte; 16]);
    value
}

struct LaunchedDevice {
    engine: DeviceEngine,
    storage: Storage,
    app_end: SyncEngine,
}

impl LaunchedDevice {
    fn on(library_file: &Path, seed: u8) -> Self {
        let (storage, part_work) = opened(library_file);
        let (engine, app_end) = engine_in_foreground(part_work, seed);
        Self {
            engine,
            storage,
            app_end,
        }
    }

    fn round(&mut self, server: &mut dyn ContractServer, keys: &mut TestKeyStore) -> RoundDone {
        self.round_until(server, keys, RoundEnd::AtRest)
    }

    fn round_until(
        &mut self,
        server: &mut dyn ContractServer,
        keys: &mut TestKeyStore,
        end: RoundEnd,
    ) -> RoundDone {
        self.engine
            .run_round(server, &mut AppSide::Storage(&self.storage, keys), end)
            .expect("the round runs")
    }

    fn close(self) {
        self.storage
            .send(RequestNumber(u64::MAX), StorageRequest::Close)
            .expect("the storage thread runs");
        assert!(matches!(
            self.storage.wait_for_reply().map(|reply| reply.answer),
            Some(Ok(StorageAnswer::Closed))
        ));
    }
}

fn empty_library_file(folder: &ScratchFolder, name: &str) -> PathBuf {
    let library_file = folder.path().join(name);
    make_library_file(Save::default(), &library_file).expect("a library file");
    library_file
}

fn started_alone(
    server: &mut HarnessServer,
    library_file: &Path,
    keys: &mut TestKeyStore,
    seed: u8,
) {
    let mut device = LaunchedDevice::on(library_file, seed);
    let done = device.round(server.contract(), keys);
    assert_eq!(done.endings, [RoundEnding::WithoutFailure]);
    device.close();
}

#[test]
fn a_device_with_an_empty_key_store_writes_its_device_key_and_a_library_key_in_the_items_form() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-key-items-written").expect("a folder");
    let mut keys = TestKeyStore::default();
    let mut device = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);

    let done = device.round(server.contract(), &mut keys);

    let started = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_1),
            read_library_keys(),
            write_library_key(LIBRARY_STARTED_BY_DEVICE_1, LIBRARY_KEY_ITEM_OF_DEVICE_1),
        ]
    );
    assert_eq!(
        asked(&done),
        [
            Asked::Claim(started),
            Asked::Challenge(started),
            Asked::Session(started),
        ]
    );
}

#[test]
fn a_device_key_under_another_account_is_not_the_devices_and_a_device_key_is_made() {
    let mut server = HarnessServer::default();
    let folder =
        ScratchFolder::new("tests/joining-device-key-of-another-account").expect("a folder");
    let mut keys = TestKeyStore::default();
    write_key_store_item(
        &mut keys,
        KeyStore::DeviceKey,
        "laptop",
        bytes_of(DEVICE_KEY_ITEM_OF_DEVICE_2),
    );
    let mut device = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);

    let done = device.round(server.contract(), &mut keys);

    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_1),
            read_library_keys(),
            write_library_key(LIBRARY_STARTED_BY_DEVICE_1, LIBRARY_KEY_ITEM_OF_DEVICE_1),
        ]
    );
}

#[test]
fn a_device_key_item_of_another_form_is_not_taken_and_the_round_fails_on_the_device() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-device-key-of-another-form").expect("a folder");
    let mut keys = TestKeyStore::default();
    let mut other_form = vec![2];
    other_form.extend_from_slice(&[7; 32]);
    write_key_store_item(&mut keys, KeyStore::DeviceKey, "device", other_form);
    let mut device = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);

    let done = device.round(server.contract(), &mut keys);

    assert_eq!(done.endings, [RoundEnding::DeviceFailed]);
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_1),
        ]
    );
    assert_eq!(asked(&done), []);
}

fn a_library_key_item_skipped_starts_a_library(folder_name: &str, item: Vec<u8>) {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new(folder_name).expect("a folder");
    let mut keys = TestKeyStore::default();
    write_key_store_item(
        &mut keys,
        KeyStore::LibraryKeys,
        &library(LIBRARY_HELD_BY_NO_SERVER_AND_OLDER_THAN_ANY).to_text(),
        item,
    );
    let mut device = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);

    let done = device.round(server.contract(), &mut keys);

    let started = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_1),
            read_library_keys(),
            write_library_key(LIBRARY_STARTED_BY_DEVICE_1, LIBRARY_KEY_ITEM_OF_DEVICE_1),
        ]
    );
    assert_eq!(
        asked(&done),
        [
            Asked::Claim(started),
            Asked::Challenge(started),
            Asked::Session(started),
        ]
    );
}

#[test]
fn a_library_key_of_another_form_is_skipped_and_the_device_starts_a_library() {
    let mut other_form = vec![2];
    other_form.extend_from_slice(&[7; 16]);
    a_library_key_item_skipped_starts_a_library(
        "tests/joining-key-item-of-another-form",
        other_form,
    );
}

#[test]
fn a_library_key_of_the_form_but_one_byte_short_is_skipped_and_the_device_starts_a_library() {
    let mut short = vec![1];
    short.extend_from_slice(&[7; 15]);
    a_library_key_item_skipped_starts_a_library("tests/joining-key-item-one-byte-short", short);
}

#[test]
fn a_device_relaunched_more_than_a_day_before_its_session_expires_reads_its_device_key_and_asks_the_server_nothing()
 {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-fresh-session").expect("a folder");
    let library_file = empty_library_file(&folder, "a.sqlite");
    let mut keys = TestKeyStore::default();
    started_alone(&mut server, &library_file, &mut keys, 1);
    let mut relaunched = LaunchedDevice::on(&library_file, 1);
    relaunched
        .engine
        .set_clock(MORE_THAN_A_DAY_BEFORE_THEY_EXPIRE);

    let done = relaunched.round(server.contract(), &mut keys);

    assert_eq!(
        relaunched.engine.library(),
        Some(library(LIBRARY_STARTED_BY_DEVICE_1))
    );
    assert_eq!(asked(&done), []);
    assert_eq!(
        key_store_asked(&done),
        [read_device_key(), read_library_keys()]
    );
}

#[test]
fn a_device_relaunched_a_day_before_its_session_expires_signs_in_again() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-session-renewed").expect("a folder");
    let library_file = empty_library_file(&folder, "a.sqlite");
    let mut keys = TestKeyStore::default();
    started_alone(&mut server, &library_file, &mut keys, 1);
    let mut relaunched = LaunchedDevice::on(&library_file, 1);
    relaunched.engine.set_clock(A_DAY_BEFORE_THEY_EXPIRE);

    let done = relaunched.round(server.contract(), &mut keys);

    let started = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(
        asked(&done),
        [Asked::Challenge(started), Asked::Session(started)]
    );
    assert_eq!(
        key_store_asked(&done),
        [read_device_key(), read_library_keys()]
    );
    assert!(
        done.part_work
            .iter()
            .any(|work| matches!(work, SyncPartWork::WriteSession(_)))
    );
}

fn admitting_others_first(server: &mut HarnessServer, refusals: u8) -> AnsweredBy<'_> {
    let mut refused = 0;
    AnsweredBy::new(server.memory().expect("the in-memory server")).admits(
        move |server, library, request| {
            if refused == refusals {
                return server.admit(library, request);
            }
            refused += 1;
            let other = DeviceKey::from_scalar([8 + refused; 32]).expect("a device key");
            let mut admitted = request.clone();
            admitted.device.device_id = other.device_id();
            admitted.device.sign_pub = other.sign_pub();
            server
                .admit(library, &admitted)
                .expect("the other device is admitted");
            Err(ServerFailure::Refused(ErrorReply::NotFound))
        },
    )
}

#[test]
fn an_admission_refused_as_another_device_is_admitted_reads_the_counter_again_and_admits() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-admission-tried-again").expect("a folder");
    let mut a_keys = TestKeyStore::default();
    started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        &mut a_keys,
        1,
    );
    let mut b_keys = a_keys.another_device();
    let mut b = LaunchedDevice::on(&empty_library_file(&folder, "b.sqlite"), 2);

    let done = b.round(&mut admitting_others_first(&mut server, 1), &mut b_keys);

    let joined = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(done.endings, [RoundEnding::WithoutFailure]);
    assert_eq!(b.engine.library(), Some(joined));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::ReadAdmissionCounter(joined),
            Asked::Admit(joined),
            Asked::ReadAdmissionCounter(joined),
            Asked::Admit(joined),
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::Prepare(joined),
        ]
    );
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_2),
            read_library_keys(),
        ]
    );
}

#[test]
fn an_admission_refused_twice_though_the_counter_moved_each_time_skips_the_library() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-admission-refused-twice").expect("a folder");
    let mut a_keys = TestKeyStore::default();
    started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        &mut a_keys,
        1,
    );
    let mut b_keys = a_keys.another_device();
    let mut b = LaunchedDevice::on(&empty_library_file(&folder, "b.sqlite"), 2);

    let done = b.round(&mut admitting_others_first(&mut server, 2), &mut b_keys);

    let refusing = library(LIBRARY_STARTED_BY_DEVICE_1);
    let started = library(LIBRARY_STARTED_BY_DEVICE_2_AFTER_SKIPPING_DEVICE_1S);
    assert_eq!(b.engine.library(), Some(started));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(refusing),
            Asked::Session(refusing),
            Asked::ReadAdmissionCounter(refusing),
            Asked::Admit(refusing),
            Asked::ReadAdmissionCounter(refusing),
            Asked::Admit(refusing),
            Asked::Claim(started),
            Asked::Challenge(started),
            Asked::Session(started),
        ]
    );
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_2),
            read_library_keys(),
            write_library_key(
                LIBRARY_STARTED_BY_DEVICE_2_AFTER_SKIPPING_DEVICE_1S,
                LIBRARY_KEY_ITEM_OF_DEVICE_2_AFTER_SKIPPING
            ),
        ]
    );
}

#[test]
fn a_key_whose_library_refuses_the_admission_is_skipped_for_the_next_oldest_and_kept() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-admission-refused").expect("a folder");
    started_alone(
        &mut server,
        &empty_library_file(&folder, "older.sqlite"),
        &mut TestKeyStore::default(),
        1,
    );
    let mut a_keys = TestKeyStore::default();
    started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        &mut a_keys,
        2,
    );
    let older = library(LIBRARY_STARTED_BY_DEVICE_1);
    let joined = library(LIBRARY_STARTED_BY_DEVICE_2);
    let mut b_keys = a_keys.another_device();
    write_key_store_item(
        &mut b_keys,
        KeyStore::LibraryKeys,
        &older.to_text(),
        library_key_item(3),
    );
    let mut b = LaunchedDevice::on(&empty_library_file(&folder, "b.sqlite"), 3);

    let done = b.round(server.contract(), &mut b_keys);

    assert_eq!(b.engine.library(), Some(joined));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(older),
            Asked::Session(older),
            Asked::ReadAdmissionCounter(older),
            Asked::Admit(older),
            Asked::ReadAdmissionCounter(older),
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::ReadAdmissionCounter(joined),
            Asked::Admit(joined),
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::Prepare(joined),
        ]
    );
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_3),
            read_library_keys(),
        ]
    );
    assert_eq!(
        key_store_items(&mut b_keys, KeyStore::LibraryKeys),
        [
            (older.to_text(), library_key_item(3)),
            (joined.to_text(), bytes_of(LIBRARY_KEY_ITEM_OF_DEVICE_2)),
        ]
    );
}

#[test]
fn a_claim_that_met_no_reply_is_made_again_at_the_next_round_for_the_same_library() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-claim-unanswered").expect("a folder");
    let mut keys = TestKeyStore::default();
    let mut device = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);
    let unanswered = device.round(
        &mut AnsweredBy::new(server.memory().expect("the in-memory server"))
            .claims(|_, _, _| Err(ServerFailure::NoReply)),
        &mut keys,
    );

    let done = device.round(server.contract(), &mut keys);

    let started = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(
        unanswered.endings,
        [RoundEnding::ServerFailed(ServerFailure::NoReply)]
    );
    assert_eq!(asked(&unanswered), [Asked::Claim(started)]);
    assert_eq!(
        asked(&done),
        [
            Asked::Claim(started),
            Asked::Challenge(started),
            Asked::Session(started),
        ]
    );
    assert_eq!(key_store_asked(&done), [read_library_keys()]);
    assert_eq!(device.engine.library(), Some(started));
}

fn round_with_a_key_written_first(
    device: &mut LaunchedDevice,
    server: &mut dyn ContractServer,
    keys: &mut TestKeyStore,
) -> RoundDone {
    let mut raced = false;
    let app_end = &device.app_end;
    let racing_keys = keys;
    let mut answer_with_a_race = || {
        while let Some(message) = app_end.try_receive() {
            let ToApp::AskKeyStore(request) = message else {
                continue;
            };
            if let KeyStoreRequest::Write {
                store: KeyStore::LibraryKeys,
                account,
                ..
            } = &request
                && !raced
            {
                raced = true;
                write_key_store_item(
                    racing_keys,
                    KeyStore::LibraryKeys,
                    account,
                    library_key_item(5),
                );
            }
            let answer = answer_key_store_request(racing_keys, request);
            app_end
                .send(ToEngine::KeyStoreAnswered(answer))
                .expect("the engine takes messages");
        }
    };
    device
        .engine
        .run_round(
            server,
            &mut AppSide::Woken(&mut answer_with_a_race),
            RoundEnd::AtRest,
        )
        .expect("A starts a library")
}

#[test]
fn a_library_key_another_device_wrote_first_is_claimed_with_and_kept() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-key-already-there").expect("a folder");
    let mut a_keys = TestKeyStore::default();
    let mut a = LaunchedDevice::on(&empty_library_file(&folder, "a.sqlite"), 1);
    let a_done = round_with_a_key_written_first(&mut a, server.contract(), &mut a_keys);
    let started = library(LIBRARY_STARTED_BY_DEVICE_1);
    let mut b_keys = a_keys.another_device();
    let mut b = LaunchedDevice::on(&empty_library_file(&folder, "b.sqlite"), 2);

    let done = b.round(server.contract(), &mut b_keys);

    assert_eq!(
        key_store_asked(&a_done),
        [
            read_device_key(),
            write_device_key(DEVICE_KEY_ITEM_OF_DEVICE_1),
            read_library_keys(),
            write_library_key(LIBRARY_STARTED_BY_DEVICE_1, LIBRARY_KEY_ITEM_OF_DEVICE_1),
        ]
    );
    assert_eq!(
        key_store_items(&mut a_keys, KeyStore::LibraryKeys),
        [(started.to_text(), library_key_item(5))]
    );
    assert_eq!(b.engine.library(), Some(started));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(started),
            Asked::Session(started),
            Asked::ReadAdmissionCounter(started),
            Asked::Admit(started),
            Asked::Challenge(started),
            Asked::Session(started),
            Asked::Prepare(started),
        ]
    );
}

fn started_apart_with_a_shared_key_store(
    server: &mut HarnessServer,
    folder: &ScratchFolder,
) -> (PathBuf, TestKeyStore) {
    let mut a_keys = TestKeyStore::default();
    started_alone(
        server,
        &empty_library_file(folder, "a.sqlite"),
        &mut a_keys,
        1,
    );
    let b_library = empty_library_file(folder, "b.sqlite");
    let mut b_keys = TestKeyStore::default();
    started_alone(server, &b_library, &mut b_keys, 2);
    b_keys.share_items_with(&a_keys);
    (b_library, b_keys)
}

#[test]
fn a_device_that_crashed_after_joining_leaves_its_younger_library_at_the_next_launch() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-crash-before-leaving").expect("a folder");
    let (b_library, mut b_keys) = started_apart_with_a_shared_key_store(&mut server, &folder);
    let mut b = LaunchedDevice::on(&b_library, 2);
    let crashed = b.round_until(
        server.contract(),
        &mut b_keys,
        RoundEnd::CrashBeforePartWork("ReadCursor"),
    );
    drop(b);
    let mut relaunched = LaunchedDevice::on(&b_library, 2);

    let done = relaunched.round(server.contract(), &mut b_keys);

    let older = library(LIBRARY_STARTED_BY_DEVICE_1);
    let younger = library(LIBRARY_STARTED_BY_DEVICE_2);
    assert!(crashed.crashed);
    assert_eq!(
        asked(&crashed),
        [
            Asked::Challenge(older),
            Asked::Session(older),
            Asked::ReadAdmissionCounter(older),
            Asked::Admit(older),
            Asked::Challenge(older),
            Asked::Session(older),
            Asked::Prepare(older),
        ]
    );
    assert_eq!(relaunched.engine.library(), Some(older));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(younger),
            Asked::Session(younger),
            Asked::DeleteLibrary(younger),
        ]
    );
    assert_eq!(
        key_store_asked(&done),
        [
            read_device_key(),
            read_library_keys(),
            KeyStoreAsked::Delete(KeyStore::LibraryKeys, younger.to_text()),
        ]
    );
    assert!(matches!(
        done.part_work.last(),
        Some(SyncPartWork::ForgetLeftLibrary)
    ));
    assert_eq!(
        server
            .memory()
            .expect("the in-memory server")
            .active_libraries(),
        [older]
    );
}

#[test]
fn a_library_file_copied_from_another_device_is_joined_as_a_new_device() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-copied-library-file").expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    make_library_file(library_of_notes(&[2]), &a_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    started_alone(&mut server, &a_library, &mut a_keys, 1);
    let b_library = folder.path().join("b.sqlite");
    std::fs::copy(&a_library, &b_library).expect("A's library file is copied");
    let mut b_keys = a_keys.another_device();
    let mut b = LaunchedDevice::on(&b_library, 2);

    let done = b.round(server.contract(), &mut b_keys);

    let joined = library(LIBRARY_STARTED_BY_DEVICE_1);
    assert_eq!(b.engine.library(), Some(joined));
    assert_eq!(
        asked(&done),
        [
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::ReadAdmissionCounter(joined),
            Asked::Admit(joined),
            Asked::Challenge(joined),
            Asked::Session(joined),
            Asked::Prepare(joined),
        ]
    );
    let joined_as: Vec<_> = (done.part_work.iter())
        .filter_map(|work| match work {
            SyncPartWork::JoinLibrary(joined) => Some((
                joined.library,
                joined.device,
                joined.generation,
                joined.left_library,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        joined_as,
        [(
            joined,
            DeviceId::new(
                bytes_of(DEVICE_ID_OF_DEVICE_2)
                    .try_into()
                    .expect("32 bytes")
            ),
            Generation::SMALLEST,
            None
        )]
    );
}
