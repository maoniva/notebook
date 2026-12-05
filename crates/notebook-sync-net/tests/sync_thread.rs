use std::time::Duration;

use notebook_sync_contract::{SyncStatus, ToEngine};
use sync_protocol::{ErrorReply, LibraryAction, ServerFrame};

use crate::devices::{SharedLibraryKeys, TestDevice};
use crate::scripted_server::ScriptedServer;
use crate::test_clock::TestClock;

const SECOND: Duration = Duration::from_secs(1);

fn device_up_to_date(server: &ScriptedServer, clock: &TestClock) -> TestDevice {
    let mut device = TestDevice::start_on_clock(
        &server.address(),
        &SharedLibraryKeys::default(),
        clock.clone(),
    );
    device.wait_until(
        "up to date, and the round its socket's ready asked for",
        |device| {
            let pulled_after_the_socket = server
                .log()
                .requests
                .iter()
                .skip_while(|request| *request != "socket")
                .skip(1)
                .any(|request| request == "pull");
            device.status == Some(SyncStatus::UpToDate)
                && server.open_sockets() == 1
                && pulled_after_the_socket
        },
    );
    let looked = clock.times_looked();
    device.wait_until("the round to end", |_| clock.times_looked() > looked + 1);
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
    assert_eq!(server.requests_of("pull"), 2);

    server.refuse(LibraryAction::Pull, ErrorReply::Internal);
    device.save_block(1, "Saved while the server fails");
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("pull"), 3);
    clock.advance(30 * SECOND);
    wait_for_next_wait(&mut device, &clock, 60 * SECOND);
    assert_eq!(server.requests_of("pull"), 4);

    device.tell(ToEngine::Foreground);
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("pull"), 5);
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
    assert_eq!(server.requests_of("push"), 0);

    server.refuse(LibraryAction::Push, ErrorReply::Internal);
    device.save_block(1, "Saved while pushes fail");
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("push"), 1);
    server.stop_refusing();

    device.tell(ToEngine::Background);
    device.wait_until("the socket shut", |_| server.open_sockets() == 0);
    clock.advance(15 * 60 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(server.requests_of("push"), 1);

    server.hold(LibraryAction::Pull);
    server.hold(LibraryAction::Socket);
    assert_eq!(server.requests_of("pull"), 3);
    device.tell(ToEngine::Foreground);
    device.wait_until("the round's pull", |_| server.requests_of("pull") == 4);
    device.tell(ToEngine::Background);
    server.release();
    device.wait_until("the round's push", |_| server.requests_of("push") == 2);
    device.wait_until("the socket shut", |_| server.open_sockets() == 0);
    clock.advance(15 * 60 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(server.requests_of("pull"), 4);

    device.save_block(2, "Saved in the background");
    device.wait_until("the save's push", |_| server.requests_of("push") == 3);
}

#[test]
fn a_socket_that_opens_after_background_gave_it_up_is_shut_by_the_device() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);

    server.hold(LibraryAction::Socket);
    server.drop_sockets();
    wait_for_next_wait(&mut device, &clock, 2 * SECOND);
    clock.advance(2 * SECOND);
    device.wait_until("the socket asked for again", |_| {
        server.requests_of("socket") == 2
    });
    device.tell(ToEngine::Background);
    let_a_moment_pass(&mut device);
    server.release();

    device.wait_until("the late socket shut", |_| {
        server.log().hellos.len() == 2 && server.log().sockets_ended == 2
    });
    let_a_moment_pass(&mut device);
    assert_eq!(server.open_sockets(), 0);
}

#[test]
fn a_socket_given_up_for_a_new_session_as_it_opens_is_shut_and_the_new_one_kept() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);

    server.hold(LibraryAction::Socket);
    server.drop_sockets();
    wait_for_next_wait(&mut device, &clock, 2 * SECOND);
    clock.advance(2 * SECOND);
    device.wait_until("the socket asked for again", |_| {
        server.requests_of("socket") == 2
    });
    server.refuse_once(LibraryAction::Pull, ErrorReply::Unauthorized);
    device.save_block(1, "Saved as the session is refused");
    device.wait_until("a socket for the new session asked for", |_| {
        server.requests_of("socket") == 3
    });
    server.release();

    device.wait_until("both sockets held to say hello", |_| {
        server.log().hellos.len() == 3
    });
    device.wait_until("one socket open, on the second session", |_| {
        server.open_socket_sessions() == [Some(1)]
    });
    let_a_moment_pass(&mut device);
    assert_eq!(server.open_socket_sessions(), [Some(1)]);
    assert_eq!(server.log().sessions.len(), 2);
}

#[test]
fn library_deleted_and_unauthorized_on_the_socket_each_ask_for_a_round() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    assert_eq!(server.requests_of("pull"), 2);

    server.send_frame(ServerFrame::LibraryDeleted);
    device.wait_until("a pull after libraryDeleted", |_| {
        server.requests_of("pull") == 3
    });
    server.send_frame(ServerFrame::Unauthorized);
    device.wait_until("a pull after unauthorized", |_| {
        server.requests_of("pull") == 4
    });
}

#[test]
fn a_device_signed_in_again_opens_its_socket_with_the_new_session() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    assert_eq!(server.hello_sessions(), [Some(0)]);

    server.set_clock_ahead(8 * 24 * 60 * 60 * SECOND);
    device.save_block(1, "Saved after the session ran out");
    device.wait_until("a second socket", |_| server.log().hellos.len() == 2);

    assert_eq!(server.hello_sessions(), [Some(0), Some(1)]);
    assert_eq!(server.log().sessions.len(), 2);
}

#[test]
fn the_library_keys_are_read_again_every_10_minutes_in_front_and_not_in_the_background() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    assert_eq!(device.library_key_reads, 1);

    wait_for_next_wait(&mut device, &clock, 600 * SECOND);
    clock.advance(600 * SECOND);
    device.wait_until("a second read of the library keys", |device| {
        device.library_key_reads == 2
    });
    wait_for_next_wait(&mut device, &clock, 600 * SECOND);

    device.tell(ToEngine::Background);
    device.wait_until("the socket shut", |_| server.open_sockets() == 0);
    clock.advance(600 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(device.library_key_reads, 2);
}

#[test]
fn a_round_that_succeeds_forgets_the_retry_a_failed_round_scheduled() {
    let server = ScriptedServer::start();
    let clock = TestClock::new();
    let mut device = device_up_to_date(&server, &clock);
    assert_eq!(server.requests_of("pull"), 2);

    server.refuse(LibraryAction::Pull, ErrorReply::Internal);
    device.save_block(1, "Saved while the server fails");
    wait_for_next_wait(&mut device, &clock, 30 * SECOND);
    assert_eq!(server.requests_of("pull"), 3);

    server.stop_refusing();
    device.save_block(2, "Saved once the server answers");
    device.wait_until("the save's push", |_| server.requests_of("push") == 1);
    let looked = clock.times_looked();
    device.wait_until("the round to end", |_| clock.times_looked() > looked + 1);
    clock.advance(30 * SECOND);
    let_a_moment_pass(&mut device);
    assert_eq!(server.requests_of("pull"), 4);
}
