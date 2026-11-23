use std::time::{Duration, Instant};

use notebook_sync_contract::SyncStatus;

use crate::real_worker::devices::{SharedLibraryKeys, TestDevice};
use crate::real_worker::network::CuttableNetwork;
use crate::real_worker::worker_address;

fn worker_host_and_port() -> String {
    worker_address()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

#[test]
fn an_edit_reaches_the_other_device_through_the_socket_within_seconds() {
    let library_keys = SharedLibraryKeys::default();
    let mut writing = TestDevice::start(&worker_address(), &library_keys);
    writing.wait_until("up to date on a library it started", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    let mut reading = TestDevice::start(&worker_address(), &library_keys);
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
fn a_device_whose_network_is_cut_mid_push_catches_up_keeping_both_versions_of_the_block_it_edited_away()
 {
    let library_keys = SharedLibraryKeys::default();
    let network = CuttableNetwork::to(&worker_host_and_port());
    let mut cut_off = TestDevice::start(&network.address(), &library_keys);
    cut_off.wait_until("up to date on a library it started", |device| {
        device.status == Some(SyncStatus::UpToDate)
    });
    let mut other = TestDevice::start(&worker_address(), &library_keys);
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
    let kept_both = [
        "Pushed as the network went",
        "Written while the first was away",
        "Pushed as the network went, then edited offline",
    ];
    cut_off.wait_until("all three blocks, up to date", |device| {
        device.status == Some(SyncStatus::UpToDate) && device.note_texts() == kept_both
    });
    other.wait_until("the offline edit beside the pushed text", |device| {
        device.note_texts() == kept_both
    });
}
