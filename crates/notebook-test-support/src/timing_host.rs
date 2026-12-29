use std::time::{Duration, Instant};

use geometry::{Point, Rect, Size};
use host_contract::{
    HostState, Key, KeyEvent, KeyState, ModifierKey, Modifiers, PointerButton, PointerEvent,
    PointerId, PointerKind, PointerPhase,
};
use host_test::{TestHost, linux_desktop_state};
use interface_kit::{ControlDescription, DescribesControls};
use notebook_app::{NotebookApp, wall_clock};
use notebook_store_sqlite::start_storage_thread;

pub const WINDOW: Size = Size::new(1200.0, 900.0);
pub const NOTES_SIDEBAR_KEY: &str = "1";
pub const INFO_SIDEBAR_KEY: &str = "2";
pub const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const WAIT_BEFORE_A_FRAME: Duration = Duration::from_millis(1);

pub fn open_app(
    library_file: std::path::PathBuf,
    random_seed: u64,
) -> Result<TestHost<NotebookApp>, String> {
    open_app_on(linux_desktop_state(WINDOW), library_file, random_seed)
}

pub fn open_app_on(
    state: HostState,
    library_file: std::path::PathBuf,
    random_seed: u64,
) -> Result<TestHost<NotebookApp>, String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), random_seed);
    Ok(TestHost::new(app, state))
}

pub fn control_rect(
    host: &TestHost<NotebookApp>,
    what: &str,
    is_it: impl Fn(&ControlDescription) -> bool,
) -> Result<Rect, String> {
    described_control(host, what, is_it).map(|description| description.rect)
}

pub fn described_control(
    host: &TestHost<NotebookApp>,
    what: &str,
    is_it: impl Fn(&ControlDescription) -> bool,
) -> Result<ControlDescription, String> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| is_it(description))
        .cloned()
        .ok_or_else(|| format!("no {what} shows"))
}

pub fn press_with_control(host: &mut TestHost<NotebookApp>, key: &str) {
    press_with(host, ModifierKey::Control, key);
}

pub fn press_with_command(host: &mut TestHost<NotebookApp>, key: &str) {
    press_with(host, ModifierKey::Command, key);
}

fn press_with(host: &mut TestHost<NotebookApp>, modifier: ModifierKey, key: &str) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Character(key.to_owned()),
            text: Some(key.to_owned()),
            state,
            repeat: false,
            modifiers: Modifiers::NONE.with(modifier),
        });
    }
}

pub fn send_mouse(host: &mut TestHost<NotebookApp>, phase: PointerPhase, position: Point) {
    send_primary(host, PointerKind::Mouse, phase, position);
}

pub fn send_finger(host: &mut TestHost<NotebookApp>, phase: PointerPhase, position: Point) {
    send_primary(host, PointerKind::Finger, phase, position);
}

fn send_primary(
    host: &mut TestHost<NotebookApp>,
    kind: PointerKind,
    phase: PointerPhase,
    position: Point,
) {
    host.send_pointer(PointerEvent {
        pointer: PointerId(0),
        kind,
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    });
}

pub fn click_at(host: &mut TestHost<NotebookApp>, position: Point) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        send_mouse(host, phase, position);
    }
}

pub fn click(host: &mut TestHost<NotebookApp>, rect: Rect) {
    click_at(
        host,
        Point::new(
            rect.origin.x + rect.size.width / 2.0,
            rect.origin.y + rect.size.height / 2.0,
        ),
    );
}

pub fn settle(host: &mut TestHost<NotebookApp>) {
    settle_until(host, |_| true);
}

pub fn settle_until(host: &mut TestHost<NotebookApp>, ready: impl Fn(&NotebookApp) -> bool) {
    settle_waiting_with(std::thread::sleep, host, ready);
}

pub fn settle_with_the_processor_busy(host: &mut TestHost<NotebookApp>) {
    settle_waiting_with(keep_the_processor_busy, host, |_| true);
}

fn keep_the_processor_busy(wait: Duration) {
    let started = Instant::now();
    while started.elapsed() < wait {
        std::hint::spin_loop();
    }
}

fn settle_waiting_with(
    wait: impl Fn(Duration),
    host: &mut TestHost<NotebookApp>,
    ready: impl Fn(&NotebookApp) -> bool,
) {
    for _ in 0..MOST_FRAMES_TO_SETTLE {
        wait(WAIT_BEFORE_A_FRAME);
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        if host.refresh().is_none() && ready(host.app()) {
            return;
        }
    }
}
