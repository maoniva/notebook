use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use host_test::{TestHost, linux_desktop_state};
use notebook_app::{DriftLog, NotebookApp};
use notebook_test_support::{Recipe, make_generated_library, start_storage_that_answers_at_once};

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
        "frame paper in place of blocks: pixels=0\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\n\
         frame drift: pixels=0\nframe paper in place of blocks: pixels=0\n"
    );
}
