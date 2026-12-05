use std::time::Duration;

use notebook_sync_contract::{SyncStatus, ToEngine};
use sync_protocol::{ErrorReply, LibraryAction};

use crate::devices::{SharedLibraryKeys, TestDevice};
use crate::scripted_server::ScriptedServer;
use crate::test_clock::TestClock;

const SECOND: Duration = Duration::from_secs(1);

/// A device on `clock` that has started a library on `server` and opened its socket.
fn device_up_to_date(server: &ScriptedServer, clock: &TestClock) -> TestDevice {
    let mut device = TestDevice::start_on_clock(
        &server.address(),
        &SharedLibraryKeys::default(),
        clock.clone(),
    );
    device.wait_until("up to date on a library it started", |device| {
        device.status == Some(SyncStatus::UpToDate) && server.open_sockets() == 1
    });
    device
}

fn wait_for_next_wait(device: &mut TestDevice, clock: &TestClock, wait: Duration) {
    device.wait_until(&format!("a wait of {wait:?}"), |_| {
        clock.next_wait() == Some(wait)
    });
}

#[test]
fn a_socket_that_keeps_closing_is_opened_again_after_2_s_then_4_s() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);

    server.drop_sockets_before_ready(true);
    server.drop_sockets();
    wait_for_next_wait(&mut device, &clock, 2 * SECOND);
    assert_eq!(server.requests_of("socket"), 1);
    clock.advance(2 * SECOND);
    server.wait_until("a second socket", |server| {
        server.requests_of("socket") == 2
    });

    wait_for_next_wait(&mut device, &clock, 4 * SECOND);
    clock.advance(4 * SECOND);
    server.wait_until("a third socket", |server| server.requests_of("socket") == 3);
}

#[test]
fn foreground_retries_a_failed_round_at_once_and_starts_the_doublings_again() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    let pulls = server.requests_of("pull");

    server.refuse(LibraryAction::Pull, ErrorReply::Internal);
    device.save_block(1, "Saved while the server fails");
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("pull"), pulls + 1);
    clock.advance(30 * SECOND);
    wait_for_next_wait(&mut device, &clock, 60 * SECOND);
    assert_eq!(server.requests_of("pull"), pulls + 2);

    device.tell(ToEngine::Foreground);
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("pull"), pulls + 3);
}

#[test]
fn close_shuts_the_socket_and_ends_the_sync_thread() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);

    device.tell(ToEngine::Close);
    server.wait_until("the socket shut", |server| server.open_sockets() == 0);
    device.wait_until("the sync thread ended", |device| {
        !device.try_tell(ToEngine::Saved)
    });
}

#[test]
fn dropping_the_engine_shuts_the_socket() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);

    device.drop_engine();
    server.wait_until("the socket shut", |server| server.open_sockets() == 0);
}

/// Takes in what the engine sends for a while, in which nothing the test waits for should come.
fn let_a_moment_pass(device: &mut TestDevice) {
    for _ in 0..30 {
        device.take_in();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn background_shuts_the_socket_forgets_the_retry_and_finishes_the_round_under_way() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    let pushes = server.requests_of("push");

    server.refuse(LibraryAction::Push, ErrorReply::Internal);
    device.save_block(1, "Saved while pushes fail");
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("push"), pushes + 1);
    server.stop_refusing();

    device.tell(ToEngine::Background);
    device.wait_until("the socket shut", |_| server.open_sockets() == 0);
    clock.advance(15 * 60 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(server.requests_of("push"), pushes + 1);

    server.hold(LibraryAction::Pull);
    server.hold(LibraryAction::Socket);
    let pulls = server.requests_of("pull");
    device.tell(ToEngine::Foreground);
    device.wait_until("the round's pull", |_| {
        server.requests_of("pull") == pulls + 1
    });
    device.tell(ToEngine::Background);
    server.release();
    device.wait_until("the round's push", |_| {
        server.requests_of("push") == pushes + 2
    });
    device.wait_until("the socket shut", |_| server.open_sockets() == 0);
    clock.advance(15 * 60 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(server.requests_of("pull"), pulls + 1);

    device.save_block(2, "Saved in the background");
    device.wait_until("the save's push", |_| {
        server.requests_of("push") == pushes + 3
    });
}
