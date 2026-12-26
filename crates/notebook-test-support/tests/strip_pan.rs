use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Instant;

use geometry::Scale;
use host_shared::FrameLog;
use notebook_test_support::{
    Recipe, SCENARIO_STARTED, SCENARIO_STOPPED, draw_strip_pans, make_generated_library,
};

use crate::support::new_test_folder;

#[derive(Clone, Default)]
struct SharedLog(Rc<RefCell<Vec<u8>>>);

impl Write for SharedLog {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_strip_pans_to_each_sidebar_and_back_with_every_frame_drawn_and_logged() {
    let folder = new_test_folder();
    let library_file = folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &library_file).expect("the small library is made");
    let log = SharedLog::default();
    let mut frames_drawn = 0;

    draw_strip_pans(
        &library_file,
        1,
        &mut |display_list, scale, size| {
            assert_eq!(scale, Scale(3.0));
            assert_eq!((size.width, size.height), (1179, 2556));
            assert_ne!(display_list.items(), []);
            frames_drawn += 1;
            Ok(())
        },
        &mut FrameLog::writing_to(Instant::now(), Box::new(log.clone())),
    )
    .expect("the strip pans");

    let log = String::from_utf8(log.0.take()).expect("the log is words");
    let presented = |line: &&str| line.contains(" presented: ");
    let measured = log
        .lines()
        .skip_while(|line| !line.starts_with(SCENARIO_STARTED))
        .take_while(|line| !line.starts_with(SCENARIO_STOPPED))
        .filter(presented)
        .count();
    assert_eq!(measured, 250);
    assert_eq!(log.lines().filter(presented).count(), frames_drawn);
}

#[test]
fn a_frame_that_is_not_drawn_ends_the_pans_with_why() {
    let folder = new_test_folder();
    let library_file = folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &library_file).expect("the small library is made");

    let ended = draw_strip_pans(
        &library_file,
        1,
        &mut |_, _, _| Err("the graphics card is gone".to_owned()),
        &mut FrameLog::writing_to(Instant::now(), Box::new(std::io::sink())),
    );

    assert_eq!(ended, Err("the graphics card is gone".to_owned()));
}
