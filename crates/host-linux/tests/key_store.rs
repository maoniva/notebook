use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use host_contract::{
    HostEventKind, HostRequest, HostTime, RequestId, Secret, SecretBytes, SecretStore,
    ServiceFailure, ServiceRequest, ServiceResult,
};
use host_linux::{FileKeyStore, SurfaceSize, WindowHost};

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const AT_ONE: HostTime = HostTime(Duration::from_millis(1));

const SURFACE: SurfaceSize = SurfaceSize {
    width: 400,
    height: 300,
    scale_factor: 1.0,
};

const LIBRARY_ID: &str = "AZOTZ2mV2fxH5ykN8ihf6Q";

fn empty_data_folder(test: &str) -> PathBuf {
    let folder = Path::new("/var/tmp/notebook-rust/host-linux-key-store")
        .join(format!("{test}-{}", std::process::id()));
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn library_keys() -> SecretStore {
    SecretStore {
        service: "com.maoniva.notebook.test-library-key".to_owned(),
        shared: true,
    }
}

fn device_keys() -> SecretStore {
    SecretStore {
        service: "com.maoniva.notebook.test-device-key".to_owned(),
        shared: false,
    }
}

fn write(store: SecretStore, account: &str, bytes: &[u8]) -> ServiceRequest {
    ServiceRequest::WriteSecret {
        store,
        account: account.to_owned(),
        bytes: SecretBytes(bytes.to_vec()),
    }
}

fn answered_at_start(data_folder: &Path, services: Vec<ServiceRequest>) -> Vec<ServiceResult> {
    let count = services.len();
    let mut services = Some(services);
    let mut host = WindowHost::new(
        RecordingApp::responding(move |kind| match kind {
            HostEventKind::Started(_) => services
                .take()
                .unwrap_or_default()
                .into_iter()
                .zip(1..)
                .map(|(service, id)| HostRequest::Service {
                    id: RequestId(id),
                    service,
                })
                .collect(),
            _ => Vec::new(),
        }),
        SURFACE,
        AT_START,
    );
    host.use_key_store(Box::new(FileKeyStore::in_data_folder(
        data_folder.to_owned(),
    )));

    host.end_turn(AT_ONE);

    let results: Vec<ServiceResult> = host
        .app()
        .event_kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            HostEventKind::ServiceReply { result, .. } => Some(result),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), count);
    results
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_secret_is_written_once_to_a_file_only_the_user_can_read_read_back_and_deleted() {
    let data_folder = empty_data_folder("written-read-deleted");

    let results = answered_at_start(
        &data_folder,
        vec![
            write(library_keys(), LIBRARY_ID, &[1, 10, 11]),
            write(library_keys(), LIBRARY_ID, &[1, 20, 21]),
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
        ],
    );

    assert_eq!(
        results,
        [
            ServiceResult::SecretWritten,
            ServiceResult::SecretAlreadyThere(SecretBytes(vec![1, 10, 11])),
            ServiceResult::SecretsRead(vec![Secret {
                account: LIBRARY_ID.to_owned(),
                bytes: SecretBytes(vec![1, 10, 11]),
            }]),
        ]
    );
    let folder = data_folder.join("test-library-keys");
    let file = folder.join(LIBRARY_ID);
    assert_eq!(fs::read(&file).unwrap(), [1, 10, 11]);
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&file), 0o600);
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        1,
        "no file is left beside the secret"
    );

    let after_delete = answered_at_start(
        &data_folder,
        vec![
            ServiceRequest::DeleteSecret {
                store: library_keys(),
                account: LIBRARY_ID.to_owned(),
            },
            ServiceRequest::DeleteSecret {
                store: library_keys(),
                account: LIBRARY_ID.to_owned(),
            },
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
        ],
    );

    assert_eq!(
        after_delete,
        [
            ServiceResult::SecretDeleted,
            ServiceResult::SecretDeleted,
            ServiceResult::SecretsRead(Vec::new()),
        ]
    );
    assert!(!file.exists());
}

#[test]
fn each_store_is_a_folder_of_its_own_named_by_the_service_s_last_part() {
    let data_folder = empty_data_folder("folder-per-store");

    let results = answered_at_start(
        &data_folder,
        vec![
            write(device_keys(), "device", &[7, 7]),
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
            ServiceRequest::ReadSecrets {
                store: device_keys(),
            },
        ],
    );

    assert_eq!(
        results,
        [
            ServiceResult::SecretWritten,
            ServiceResult::SecretsRead(Vec::new()),
            ServiceResult::SecretsRead(vec![Secret {
                account: "device".to_owned(),
                bytes: SecretBytes(vec![7, 7]),
            }]),
        ]
    );
    let file = data_folder.join("test-device-keys").join("device");
    assert_eq!(fs::read(&file).unwrap(), [7, 7]);
    assert_eq!(mode(&file), 0o600);
}

#[test]
fn a_folder_made_readable_by_others_is_made_the_user_s_alone_again_at_a_write() {
    let data_folder = empty_data_folder("folder-mode-repaired");
    let folder = data_folder.join("test-library-keys");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();

    answered_at_start(
        &data_folder,
        vec![write(library_keys(), LIBRARY_ID, &[1, 10])],
    );

    assert_eq!(mode(&folder), 0o700);
}

#[test]
fn an_account_that_is_not_a_plain_file_name_is_refused_and_nothing_is_written() {
    let data_folder = empty_data_folder("account-refused");

    let results = answered_at_start(
        &data_folder,
        vec![
            write(library_keys(), "../escape", &[1]),
            write(library_keys(), ".hidden", &[1]),
            write(library_keys(), "", &[1]),
            ServiceRequest::DeleteSecret {
                store: library_keys(),
                account: "../escape".to_owned(),
            },
        ],
    );

    assert_eq!(
        results,
        [const { ServiceResult::Failed(ServiceFailure::Refused) }; 4]
    );
    assert!(!data_folder.join("escape").exists());
    assert!(
        !data_folder
            .join("test-library-keys")
            .join(".hidden")
            .exists()
    );
}

#[test]
fn the_key_store_check_writes_reads_back_and_deletes_a_throwaway_key_and_shows_each_answer() {
    let data_folder = empty_data_folder("key-store-check");
    let mut key_store = FileKeyStore::in_data_folder(data_folder.clone());

    let check = host_shared::check_key_store(&mut key_store, &library_keys());

    assert!(check.passed);
    assert_eq!(
        check.lines(),
        [
            "DeleteSecret key-store-check: SecretDeleted",
            "WriteSecret key-store-check: SecretWritten",
            "WriteSecret key-store-check again: SecretAlreadyThere(SecretBytes(17 bytes))",
            "ReadSecrets: key-store-check of 17 bytes, the bytes written",
            "DeleteSecret key-store-check: SecretDeleted",
            "ReadSecrets: no key-store-check",
        ]
    );
    assert_eq!(
        fs::read_dir(data_folder.join("test-library-keys"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn the_desktop_key_store_check_keeps_its_throwaway_key_in_the_test_library_keys_of_the_data_folder()
{
    let data_folder = empty_data_folder("desktop-key-store-check");

    let check = host_linux::check_key_store(Some(&data_folder), &library_keys());

    assert!(check.passed);
    assert_eq!(
        check.lines()[1],
        "WriteSecret key-store-check: SecretWritten"
    );
    assert_eq!(
        fs::read_dir(data_folder.join("test-library-keys"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn the_desktop_key_store_check_fails_with_no_data_folder() {
    let check = host_linux::check_key_store(None, &library_keys());

    assert!(!check.passed);
    assert_eq!(
        check.lines()[1],
        "WriteSecret key-store-check: Failed(Unavailable)"
    );
}
