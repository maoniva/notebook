use notebook_store::Save;
use notebook_sync::{
    DEVICE_KEY_ACCOUNT, KEY_ITEM_FORM, RoundEnding, SESSION_RENEWED_BEFORE_MILLISECONDS,
};
use notebook_sync_contract::KeyStore;
use notebook_test_support::sync_harness::{HARNESS_START, HarnessServer};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{DeviceKey, ErrorReply, LibraryId, ServerFailure, SyncServer};

use crate::answered_by::AnsweredBy;
use crate::notes::library_of_notes;
use crate::stepped_device::{Asked, FakeKeyStore, SteppedDevice};

/// When the sessions the harness's server gives at its start expire: 7 days after it.
const SESSION_EXPIRES: u64 = HARNESS_START + 604_800_000;

/// A library id older than any the harness's devices make.
fn library_older_than_any() -> LibraryId {
    LibraryId::new([0, 0, 0, 0, 0, 1, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 1])
}

fn empty_library_file(folder: &ScratchFolder, name: &str) -> std::path::PathBuf {
    let library_file = folder.path().join(name);
    make_library_file(Save::default(), &library_file).expect("a library file");
    library_file
}

#[test]
fn a_device_with_an_empty_key_store_writes_its_device_key_and_a_library_key_in_the_items_form() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-key-items-written").expect("a folder");
    let mut device = SteppedDevice::launch(
        &empty_library_file(&folder, "a.sqlite"),
        FakeKeyStore::default(),
        1,
    );

    let ending = device.round(server.contract());

    let library = device.library().expect("the device started a library");
    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(
        device.key_store_requests(),
        [
            Asked::ReadEvery(KeyStore::DeviceKey),
            Asked::Write {
                store: KeyStore::DeviceKey,
                account: "device".to_owned(),
                form: 1,
                length: 33,
            },
            Asked::ReadEvery(KeyStore::LibraryKeys),
            Asked::Write {
                store: KeyStore::LibraryKeys,
                account: library.to_text(),
                form: 1,
                length: 17,
            },
        ]
    );
    assert_eq!(
        device.account_requests(),
        [
            Asked::Claim(library),
            Asked::Challenge(library),
            Asked::Session(library),
        ]
    );
    assert_eq!(DEVICE_KEY_ACCOUNT, "device");
    assert_eq!(KEY_ITEM_FORM, 1);
}

#[test]
fn a_library_key_of_another_form_is_skipped_and_the_device_starts_a_library() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-key-item-of-another-form").expect("a folder");
    let older = library_older_than_any();
    let mut key_store = FakeKeyStore::default();
    let mut other_form = vec![2];
    other_form.extend_from_slice(&[7; 16]);
    key_store.library_keys.insert(older.to_text(), other_form);
    let mut device =
        SteppedDevice::launch(&empty_library_file(&folder, "a.sqlite"), key_store, 1);

    device.round(server.contract());

    let library = device.library().expect("the device started a library");
    assert_ne!(library, older);
    assert!(!device.account_requests().contains(&Asked::Challenge(older)));
    assert_eq!(device.account_requests()[0], Asked::Claim(library));
}

fn device_started_alone(
    server: &mut HarnessServer,
    library_file: &std::path::Path,
    key_store: FakeKeyStore,
    seed: u8,
) -> (LibraryId, FakeKeyStore) {
    let mut device = SteppedDevice::launch(library_file, key_store, seed);
    assert_eq!(device.round(server.contract()), RoundEnding::WithoutFailure);
    let library = device.library().expect("the device started a library");
    (library, device.close())
}

#[test]
fn a_device_relaunched_more_than_a_day_before_its_session_expires_asks_the_server_nothing_to_sign_in()
{
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-fresh-session").expect("a folder");
    let library_file = empty_library_file(&folder, "a.sqlite");
    let (library, key_store) =
        device_started_alone(&mut server, &library_file, FakeKeyStore::default(), 1);
    let mut relaunched = SteppedDevice::launch(&library_file, key_store, 1);
    relaunched.set_clock(SESSION_EXPIRES - 86_400_000 - 1);

    relaunched.round(server.contract());

    assert_eq!(SESSION_RENEWED_BEFORE_MILLISECONDS, 86_400_000);
    assert_eq!(relaunched.library(), Some(library));
    assert_eq!(relaunched.account_requests(), []);
    assert_eq!(
        relaunched.key_store_requests(),
        [
            Asked::ReadEvery(KeyStore::DeviceKey),
            Asked::ReadEvery(KeyStore::LibraryKeys),
        ]
    );
}

#[test]
fn a_device_relaunched_a_day_before_its_session_expires_signs_in_again() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-session-renewed").expect("a folder");
    let library_file = empty_library_file(&folder, "a.sqlite");
    let (library, key_store) =
        device_started_alone(&mut server, &library_file, FakeKeyStore::default(), 1);
    let mut relaunched = SteppedDevice::launch(&library_file, key_store, 1);
    relaunched.set_clock(SESSION_EXPIRES - 86_400_000);

    relaunched.round(server.contract());

    assert_eq!(
        relaunched.account_requests(),
        [Asked::Challenge(library), Asked::Session(library)]
    );
    assert!(relaunched.asked.contains(&Asked::PartWork("WriteSession".to_owned())));
}

#[test]
fn an_admission_refused_as_another_device_is_admitted_reads_the_counter_again_once_and_admits() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-admission-tried-again").expect("a folder");
    let (library, a_keys) = device_started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        FakeKeyStore::default(),
        1,
    );
    let mut b = SteppedDevice::launch(
        &empty_library_file(&folder, "b.sqlite"),
        a_keys.another_device(),
        2,
    );
    let third_device = DeviceKey::from_scalar([9; 32]).expect("a device key");
    let mut admitted_first = false;
    let mut racing = AnsweredBy::new(server.memory().expect("the in-memory server")).admits(
        |server, library, request| {
            if admitted_first {
                return server.admit(library, request);
            }
            admitted_first = true;
            let mut third = request.clone();
            third.device.device_id = third_device.device_id();
            third.device.sign_pub = third_device.sign_pub();
            server.admit(library, &third).expect("the third device is admitted");
            Err(ServerFailure::Refused(ErrorReply::NotFound))
        },
    );

    let ending = b.round(&mut racing);

    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(b.library(), Some(library));
    assert_eq!(
        b.account_requests(),
        [
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::ReadAdmissionCounter(library),
            Asked::Admit(library),
            Asked::ReadAdmissionCounter(library),
            Asked::Admit(library),
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::Prepare(library),
        ]
    );
}

#[test]
fn a_key_whose_library_refuses_the_admission_is_skipped_for_the_next_oldest_and_kept() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-admission-refused").expect("a folder");
    let (older, _older_keys) = device_started_alone(
        &mut server,
        &empty_library_file(&folder, "older.sqlite"),
        FakeKeyStore::default(),
        1,
    );
    let (library, a_keys) = device_started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        FakeKeyStore::default(),
        2,
    );
    let mut b_keys = a_keys.another_device();
    let mut wrong_key = vec![KEY_ITEM_FORM];
    wrong_key.extend_from_slice(&[3; 16]);
    b_keys.library_keys.insert(older.to_text(), wrong_key.clone());
    let mut b = SteppedDevice::launch(&empty_library_file(&folder, "b.sqlite"), b_keys, 3);

    let ending = b.round(server.contract());

    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(b.library(), Some(library));
    assert_eq!(
        b.account_requests(),
        [
            Asked::Challenge(older),
            Asked::Session(older),
            Asked::ReadAdmissionCounter(older),
            Asked::Admit(older),
            Asked::ReadAdmissionCounter(older),
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::ReadAdmissionCounter(library),
            Asked::Admit(library),
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::Prepare(library),
        ]
    );
    assert_eq!(b.key_store.library_keys.get(&older.to_text()), Some(&wrong_key));
}

#[test]
fn a_claim_that_met_no_reply_is_made_again_at_the_next_round_for_the_same_library() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-claim-unanswered").expect("a folder");
    let mut device = SteppedDevice::launch(
        &empty_library_file(&folder, "a.sqlite"),
        FakeKeyStore::default(),
        1,
    );
    let first = device.round(
        &mut AnsweredBy::new(server.memory().expect("the in-memory server"))
            .claims(|_, _, _| Err(ServerFailure::NoReply)),
    );
    let claimed = device.account_requests();
    device.asked.clear();

    let ending = device.round(server.contract());

    let library = device.library().expect("the device is signed in");
    assert_eq!(first, RoundEnding::ServerFailed(ServerFailure::NoReply));
    assert_eq!(claimed, [Asked::Claim(library)]);
    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(
        device.account_requests(),
        [
            Asked::Claim(library),
            Asked::Challenge(library),
            Asked::Session(library),
        ]
    );
    assert_eq!(device.key_store.library_keys.len(), 1);
}

#[test]
fn a_library_key_another_device_wrote_first_is_claimed_with_and_kept() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-key-already-there").expect("a folder");
    let mut theirs = vec![KEY_ITEM_FORM];
    theirs.extend_from_slice(&[5; 16]);
    let a_keys = FakeKeyStore {
        written_first_by_another: Some(theirs.clone()),
        ..FakeKeyStore::default()
    };
    let (library, a_keys) = device_started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        a_keys,
        1,
    );
    let b_keys = FakeKeyStore {
        library_keys: [(library.to_text(), theirs.clone())].into(),
        ..FakeKeyStore::default()
    };
    let mut b = SteppedDevice::launch(&empty_library_file(&folder, "b.sqlite"), b_keys, 2);

    b.round(server.contract());

    assert_eq!(
        a_keys.library_keys,
        [(library.to_text(), theirs)].into()
    );
    assert_eq!(b.library(), Some(library));
    assert_eq!(
        b.account_requests()
            .iter()
            .filter(|asked| **asked == Asked::Admit(library))
            .count(),
        1
    );
}

#[test]
fn a_device_that_crashed_after_joining_leaves_its_younger_library_at_the_next_launch() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-crash-before-leaving").expect("a folder");
    let (older, a_keys) = device_started_alone(
        &mut server,
        &empty_library_file(&folder, "a.sqlite"),
        FakeKeyStore::default(),
        1,
    );
    let b_library = empty_library_file(&folder, "b.sqlite");
    let (younger, mut b_keys) =
        device_started_alone(&mut server, &b_library, FakeKeyStore::default(), 2);
    b_keys.library_keys.extend(a_keys.library_keys);
    let mut b = SteppedDevice::launch(&b_library, b_keys, 2);
    let stopped = b.round_until(server.contract(), |asked| *asked == Asked::Challenge(younger));
    assert!(stopped);
    assert_eq!(b.library(), Some(older));
    let b_keys = b.crash();
    let mut relaunched = SteppedDevice::launch(&b_library, b_keys, 2);

    let ending = relaunched.round(server.contract());

    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(relaunched.library(), Some(older));
    assert_eq!(
        relaunched
            .asked
            .iter()
            .skip_while(|asked| **asked != Asked::Challenge(younger))
            .cloned()
            .collect::<Vec<_>>(),
        [
            Asked::Challenge(younger),
            Asked::Session(younger),
            Asked::DeleteLibrary(younger),
            Asked::Delete {
                store: KeyStore::LibraryKeys,
                account: younger.to_text(),
            },
            Asked::PartWork("ForgetLeftLibrary".to_owned()),
        ]
    );
    assert_eq!(
        server.memory().expect("the in-memory server").active_libraries(),
        [older]
    );
}

#[test]
fn a_library_file_copied_from_another_device_is_joined_as_a_new_device() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/joining-copied-library-file").expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    make_library_file(library_of_notes(&[2]), &a_library).expect("A's library");
    let (library, a_keys) =
        device_started_alone(&mut server, &a_library, FakeKeyStore::default(), 1);
    let b_library = folder.path().join("b.sqlite");
    std::fs::copy(&a_library, &b_library).expect("A's library file is copied");
    let mut b = SteppedDevice::launch(&b_library, a_keys.another_device(), 2);

    let ending = b.round(server.contract());

    assert_eq!(ending, RoundEnding::WithoutFailure);
    assert_eq!(b.library(), Some(library));
    assert_eq!(
        b.account_requests(),
        [
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::ReadAdmissionCounter(library),
            Asked::Admit(library),
            Asked::Challenge(library),
            Asked::Session(library),
            Asked::Prepare(library),
        ]
    );
    assert!(b.asked.contains(&Asked::PartWork("JoinLibrary".to_owned())));
}
