use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use geometry::Point;
use host_contract::{
    Key, KeyEvent, KeyState, ModifierKey, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};
use host_test::{TestHost, linux_desktop_state};
use notebook_app::{DriftLog, NotebookApp};
use notebook_sync_contract::{
    EngineWake, SyncEngine, SyncEngineEnded, SyncEngineLink, SyncStatus, ToApp, ToEngine,
};
use notebook_test_support::{
    Recipe, make_generated_library, make_library_file, notes_of_lines,
    start_storage_that_answers_at_once,
};

use crate::support::{LAUNCH_TIME, WINDOW, new_test_folder, wheel};

#[derive(Clone, Default)]
struct WrittenLines(Rc<RefCell<Vec<u8>>>);

impl Write for WrittenLines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_drift_log_writes_no_drift_after_the_first_frame_and_no_paper_in_place_of_blocks_while_scrolling()
 {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let written = WrittenLines::default();
    let app = DriftLog::new(
        NotebookApp::new(storage, path, LAUNCH_TIME, 0)
            .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default()),
        Box::new(written.clone()),
    );
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.refresh();
    for _ in 0..3 {
        host.send_scroll(wheel(-3.0));
        host.refresh();
    }

    assert_eq!(
        String::from_utf8(written.0.borrow().clone()).expect("the lines are text"),
        "frame paper in place of blocks: pixels=0\nviewport offset: pixels=4128\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\nviewport offset: pixels=3948\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\nviewport offset: pixels=3768\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\nviewport offset: pixels=3613\n"
    );
}

#[derive(Debug, Clone, Default)]
struct StatusesHandedOn(std::sync::Arc<std::sync::Mutex<(Vec<SyncStatus>, Option<EngineWake>)>>);

impl StatusesHandedOn {
    fn hand_on(&self, status: SyncStatus) {
        let mut handed = self.0.lock().expect("the statuses");
        handed.0.push(status);
        if let Some(wake) = &handed.1 {
            wake.wake();
        }
    }
}

impl SyncEngineLink for StatusesHandedOn {
    fn send(&self, _message: ToEngine) -> Result<(), SyncEngineEnded> {
        Ok(())
    }

    fn try_receive(&self) -> Option<ToApp> {
        self.0
            .lock()
            .expect("the statuses")
            .0
            .pop()
            .map(ToApp::Status)
    }

    fn wake_on_message(&self, wake: EngineWake) {
        wake.wake();
        self.0.lock().expect("the statuses").1 = Some(wake);
    }
}

#[test]
fn the_drift_log_writes_the_sync_status_line_each_time_it_changes() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let written = WrittenLines::default();
    let statuses = StatusesHandedOn::default();
    let engine = SyncEngine::over(statuses.clone());
    let app = DriftLog::new(
        NotebookApp::new(storage, path, LAUNCH_TIME, 0).with_sync_engine(engine),
        Box::new(written.clone()),
    );
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    host.use_key_store(host_test::TestKeyStore::default());

    host.refresh();
    for status in [
        SyncStatus::Syncing,
        SyncStatus::Syncing,
        SyncStatus::Offline,
    ] {
        statuses.hand_on(status);
        host.pass_thread_wakes();
        host.refresh();
    }

    let lines = String::from_utf8(written.0.borrow().clone()).expect("the lines are text");
    let statuses: Vec<&str> = lines
        .lines()
        .filter(|line| line.starts_with("sync status"))
        .collect();
    assert_eq!(
        statuses,
        [
            "sync status: Syncing\u{2026}",
            "sync status: Offline \u{2013} changes will sync when you\u{2019}re connected"
        ]
    );
}

#[test]
fn logging_controls_writes_each_controls_place_after_a_frame_that_moved_one() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let written = WrittenLines::default();
    let app = DriftLog::new(
        NotebookApp::new(storage, path, LAUNCH_TIME, 0)
            .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default()),
        Box::new(written.clone()),
    )
    .logging_controls();
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.refresh();
    host.force_frame();

    let written = String::from_utf8(written.0.borrow().clone()).expect("the lines are text");
    let control_lines: Vec<&str> = written
        .lines()
        .filter(|line| line.starts_with("control"))
        .collect();
    assert_eq!(
        control_lines,
        vec![
            "controls:",
            "control TextArea \"Notebook\" at 0 0 480 by 360",
            "control Button \"Show Notes Sidebar\" at 12 12 28 by 26",
            "control Button \"Show Info Sidebar\" at 440 12 28 by 26",
        ]
    );
}

const MARKER_X: f32 = 34.0;
const BREAD_MIDDLE_Y: f32 = 147.0;

fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(x, y),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

fn press_make_bullets(host: &mut TestHost<DriftLog>) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Character("8".to_owned()),
            state,
            repeat: false,
            modifiers: Modifiers::NONE
                .with(ModifierKey::Control)
                .with(ModifierKey::Shift),
            text: None,
        });
    }
}

#[test]
fn the_drift_log_writes_where_the_lifted_item_is_drawn_while_a_list_drag_lifts_one() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_library_file(notes_of_lines(&["Shopping\nApples\nBread"]), &path)
        .expect("the library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let written = WrittenLines::default();
    let app = DriftLog::new(
        NotebookApp::new(storage, path, LAUNCH_TIME, 0)
            .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default()),
        Box::new(written.clone()),
    );
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    host.set_window_focus(true);
    host.refresh();
    press_make_bullets(&mut host);
    host.refresh();

    host.send_pointer(mouse(PointerPhase::Down, MARKER_X, BREAD_MIDDLE_Y));
    host.send_pointer(mouse(PointerPhase::Move, MARKER_X, BREAD_MIDDLE_Y - 60.0));
    host.refresh();
    host.send_pointer(mouse(PointerPhase::Up, MARKER_X, BREAD_MIDDLE_Y - 60.0));
    host.refresh();

    let lines = String::from_utf8(written.0.borrow().clone()).expect("the lines are text");
    let lifted_item_lines: Vec<&str> = lines
        .lines()
        .filter(|line| line.contains("lifted item"))
        .collect();
    assert_eq!(
        lifted_item_lines,
        ["lifted item drawn at 24 74", "no lifted item"]
    );
}

#[test]
fn the_drift_log_writes_the_viewport_offset_of_each_frame_that_changed_it() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let written = WrittenLines::default();
    let app = DriftLog::new(
        NotebookApp::new(storage, path, LAUNCH_TIME, 0)
            .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default()),
        Box::new(written.clone()),
    );
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.refresh();
    host.refresh();
    for _ in 0..2 {
        host.send_scroll(wheel(-3.0));
        host.refresh();
    }

    let lines = String::from_utf8(written.0.borrow().clone()).expect("the lines are text");
    let offset_lines: Vec<&str> = lines
        .lines()
        .filter(|line| line.starts_with("viewport offset"))
        .collect();
    assert_eq!(
        offset_lines,
        [
            "viewport offset: pixels=4128",
            "viewport offset: pixels=3948",
            "viewport offset: pixels=3768"
        ]
    );
}
