use geometry::Size;
use host_contract::{
    HostEventKind, HostRequest, RequestId, Secret, SecretBytes, SecretStore, ServiceFailure,
    ServiceRequest, ServiceResult,
};
use host_test::{TestHost, TestKeyStore, ios_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(390.0, 844.0);

fn library_keys() -> SecretStore {
    SecretStore {
        service: "com.avinoam.notebook-rust.test-library-key".to_owned(),
        shared: true,
    }
}

fn device_keys() -> SecretStore {
    SecretStore {
        service: "com.avinoam.notebook-rust.test-device-key".to_owned(),
        shared: false,
    }
}

fn asking_at_start(services: Vec<ServiceRequest>) -> RecordingApp {
    let mut services = Some(services);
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
    })
}

fn write(store: SecretStore, account: &str, bytes: &[u8]) -> ServiceRequest {
    ServiceRequest::WriteSecret {
        store,
        account: account.to_owned(),
        bytes: SecretBytes(bytes.to_vec()),
    }
}

fn replies(host: &TestHost<RecordingApp>) -> Vec<(RequestId, ServiceResult)> {
    host.app()
        .event_kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            HostEventKind::ServiceReply { id, result } => Some((id, result)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_test_key_store_answers_each_call_in_the_order_asked_and_never_overwrites() {
    let mut host = TestHost::new(
        asking_at_start(vec![
            write(library_keys(), "AZOTZ2mV2fxH5ykN8ihf6Q", &[1, 10, 11]),
            write(library_keys(), "AZOTZ2mV2fxH5ykN8ihf6Q", &[1, 20, 21]),
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
            ServiceRequest::DeleteSecret {
                store: library_keys(),
                account: "AZOTZ2mV2fxH5ykN8ihf6Q".to_owned(),
            },
            ServiceRequest::DeleteSecret {
                store: library_keys(),
                account: "AZOTZ2mV2fxH5ykN8ihf6Q".to_owned(),
            },
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
        ]),
        ios_state(WINDOW),
    );
    host.use_key_store(TestKeyStore::default());
    let replies_before = replies(&host);

    host.answer_key_store_requests();

    assert_eq!(replies_before, []);
    assert_eq!(
        replies(&host),
        [
            (RequestId(1), ServiceResult::SecretWritten),
            (
                RequestId(2),
                ServiceResult::SecretAlreadyThere(SecretBytes(vec![1, 10, 11]))
            ),
            (
                RequestId(3),
                ServiceResult::SecretsRead(vec![Secret {
                    account: "AZOTZ2mV2fxH5ykN8ihf6Q".to_owned(),
                    bytes: SecretBytes(vec![1, 10, 11]),
                }])
            ),
            (RequestId(4), ServiceResult::SecretDeleted),
            (RequestId(5), ServiceResult::SecretDeleted),
            (RequestId(6), ServiceResult::SecretsRead(Vec::new())),
        ]
    );
    assert_eq!(host.unanswered_services(), []);
}

#[test]
fn a_shared_secret_reaches_another_device_s_test_key_store_and_a_device_only_one_does_not() {
    let this_device = TestKeyStore::default();
    let other_device = this_device.another_device();
    let mut host = TestHost::new(
        asking_at_start(vec![
            write(library_keys(), "AZOTZ2mV2fxH5ykN8ihf6Q", &[1, 10]),
            write(device_keys(), "device", &[7, 7]),
        ]),
        ios_state(WINDOW),
    );
    host.use_key_store(this_device);
    host.answer_key_store_requests();
    let mut other_host = TestHost::new(
        asking_at_start(vec![
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
            ServiceRequest::ReadSecrets {
                store: device_keys(),
            },
        ]),
        ios_state(WINDOW),
    );

    other_host.use_key_store(other_device);
    other_host.answer_key_store_requests();

    assert_eq!(
        replies(&other_host),
        [
            (
                RequestId(1),
                ServiceResult::SecretsRead(vec![Secret {
                    account: "AZOTZ2mV2fxH5ykN8ihf6Q".to_owned(),
                    bytes: SecretBytes(vec![1, 10]),
                }])
            ),
            (RequestId(2), ServiceResult::SecretsRead(Vec::new())),
        ]
    );
}

#[test]
fn a_key_store_request_without_a_test_key_store_is_unavailable_and_other_services_wait() {
    let mut host = TestHost::new(
        asking_at_start(vec![
            ServiceRequest::ReadClipboard {
                formats: Vec::new(),
            },
            ServiceRequest::ReadSecrets {
                store: library_keys(),
            },
        ]),
        ios_state(WINDOW),
    );

    host.answer_key_store_requests();

    assert_eq!(
        replies(&host),
        [(
            RequestId(2),
            ServiceResult::Failed(ServiceFailure::Unavailable)
        )]
    );
    assert_eq!(host.unanswered_services(), [RequestId(1)]);
}
