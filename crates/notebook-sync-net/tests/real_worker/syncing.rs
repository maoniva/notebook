use std::time::{Duration, Instant};

use notebook_sync_contract::SyncStatus;
use notebook_sync_net::DevelopmentAccess;
use notebook_test_support::make_sync_access;

use crate::real_worker::devices::TestDevice;
use crate::real_worker::network::CuttableNetwork;
use crate::real_worker::worker_address;

fn two_accesses(folder: &str) -> (DevelopmentAccess, DevelopmentAccess) {
    let files = make_sync_access(&worker_address(), std::path::Path::new(folder), 2)
        .expect("two devices join a new library");
    let read = |index: usize| DevelopmentAccess::read(&files[index]).expect("the access reads");
    let accesses = (read(0), read(1));
    let _ignored = std::fs::remove_dir_all(folder);
    accesses
}

fn worker_host_and_port() -> String {
    worker_address()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

#[test]
fn an_edit_reaches_the_other_device_through_the_socket_within_seconds() {
    let (first, second) = two_accesses(&format!(
        "/var/tmp/notebook-rust/tests/notebook-sync-net/access-{}-a",
        std::process::id()
    ));
    let mut writing = TestDevice::start(&worker_address(), &first);
    let mut reading = TestDevice::start(&worker_address(), &second);
    writing.wait_until("up to date", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    reading.wait_until("up to date", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    let saved = Instant::now();
    writing.save_block(1, "Written on the first device");
    reading.wait_until("the first device's block", |device| {
        device.take_in();
        device.note_texts() == ["Written on the first device"]
    });
    assert!(
        saved.elapsed() < Duration::from_secs(5),
        "the edit took {:?}",
        saved.elapsed()
    );
}

#[test]
fn a_device_whose_network_is_cut_mid_push_catches_up_when_it_returns() {
    let (first, second) = two_accesses(&format!(
        "/var/tmp/notebook-rust/tests/notebook-sync-net/access-{}-b",
        std::process::id()
    ));
    let network = CuttableNetwork::to(&worker_host_and_port());
    let mut cut_off = TestDevice::start(&network.address(), &first);
    let mut other = TestDevice::start(&worker_address(), &second);
    cut_off.wait_until("up to date", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    other.wait_until("up to date", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });

    network.cut_after_next_push();
    cut_off.save_block(1, "Pushed as the network went");
    cut_off.wait_until("offline", |device| {
        device.status == Some(SyncStatus::Offline)
    });
    assert!(!network.is_up());

    other.wait_until("the pushed block", |device| {
        device.note_texts() == ["Pushed as the network went"]
    });
    other.save_block(2, "Written while the first was away");
    other.wait_until("up to date after its push", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    cut_off.save_block(1, "Pushed as the network went, then edited offline");

    network.bring_back();
    cut_off.wait_until("both blocks, up to date", |device| {
        device.status == Some(SyncStatus::UpToDate)
            && device.note_texts()
                == [
                    "Pushed as the network went, then edited offline",
                    "Written while the first was away",
                ]
    });
    other.wait_until("the offline edit", |device| {
        device.note_texts()
            == [
                "Pushed as the network went, then edited offline",
                "Written while the first was away",
            ]
    });
}
