use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use host_shared::{
    FrameLog, FrameLogClocks, FramesDrawnBy, GraphicsCardPreparation, LayerDrawingParts,
};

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

impl WrittenLines {
    fn lines_without_times(&self) -> Vec<String> {
        String::from_utf8(self.0.borrow().clone())
            .expect("the log is text")
            .lines()
            .map(|line| {
                let (happening, after_times) = line
                    .split_once(": since_start_ms=")
                    .and_then(|(happening, rest)| {
                        let (_, after_unix) = rest.split_once(" unix_ms=")?;
                        Some((happening, after_unix.split_once(' ')?.1))
                    })
                    .expect("the line has its times");
                format!("{happening}: {after_times}")
            })
            .collect()
    }
}

fn graphics_card_ready_lines(drawn_by: FramesDrawnBy, details: &str) -> Vec<String> {
    let written = WrittenLines::default();
    let frame_log = FrameLog::writing_to(Instant::now(), Box::new(written.clone()));
    frame_log.graphics_card_ready(
        GraphicsCardPreparation {
            drawn_by,
            device: Duration::from_millis(12),
            renderer: Duration::from_micros(3_500),
        },
        details,
    );
    written.lines_without_times()
}

#[test]
fn graphics_card_ready_says_frames_are_drawn_on_the_graphics_card_right_after_its_times() {
    assert_eq!(
        graphics_card_ready_lines(FramesDrawnBy::GraphicsCard, "adapter=\"Intel(R) Graphics\""),
        [
            "graphics card ready: software_driver=false adapter=\"Intel(R) Graphics\" device_ms=12.000 \
             renderer_ms=3.500"
        ]
    );
}

#[test]
fn graphics_card_ready_says_frames_are_drawn_on_the_software_driver_with_no_details() {
    assert_eq!(
        graphics_card_ready_lines(FramesDrawnBy::SoftwareDriver, ""),
        ["graphics card ready: software_driver=true device_ms=12.000 renderer_ms=3.500"]
    );
}

fn presented_lines(drawn_by: Option<FramesDrawnBy>) -> Vec<String> {
    let written = WrittenLines::default();
    let mut frame_log = FrameLog::writing_to(Instant::now(), Box::new(written.clone()));
    if let Some(drawn_by) = drawn_by {
        frame_log.graphics_card_ready(
            GraphicsCardPreparation {
                drawn_by,
                device: Duration::from_millis(12),
                renderer: Duration::from_micros(3_500),
            },
            "",
        );
    }
    let now = Instant::now();
    frame_log.frame_presented(now, now);
    written
        .lines_without_times()
        .into_iter()
        .filter(|line| line.starts_with("frame "))
        .map(|line| {
            let (happening, after_times) = line.split_once(": ").expect("the line has a colon");
            let (_, rest) = after_times
                .split_once(" draw_ms=")
                .expect("the line has its drawing time");
            format!(
                "{happening}: {}",
                rest.split_once(' ').map_or("", |(_, rest)| rest)
            )
        })
        .collect()
}

#[test]
fn each_frame_presented_says_whether_the_software_driver_drew_it() {
    assert_eq!(
        presented_lines(Some(FramesDrawnBy::GraphicsCard)),
        ["frame 1 presented: software_driver=false"]
    );
    assert_eq!(
        presented_lines(Some(FramesDrawnBy::SoftwareDriver)),
        ["frame 1 presented: software_driver=true"]
    );
}

#[test]
fn a_frame_presented_before_any_graphics_card_was_made_ready_names_none() {
    assert_eq!(presented_lines(None), ["frame 1 presented: "]);
}

#[test]
fn a_frame_drawn_in_stretches_says_how_many_after_its_presented_line() {
    let written = WrittenLines::default();
    let mut frame_log = FrameLog::writing_to(Instant::now(), Box::new(written.clone()));
    let now = Instant::now();

    for (stretches, splitting) in [
        (2, Duration::from_micros(125)),
        (1, Duration::from_micros(8)),
    ] {
        frame_log.frame_presented(now, now);
        frame_log.frame_stretches(stretches, splitting);
    }

    let log = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    let stretches_lines: Vec<&str> = log
        .lines()
        .filter(|line| line.contains(" stretches: "))
        .collect();
    assert_eq!(
        stretches_lines,
        [
            "frame 1 stretches: drawn=2 split_ms=0.125",
            "frame 2 stretches: drawn=1 split_ms=0.008"
        ]
    );
}

#[test]
fn a_frame_drawn_onto_a_layer_says_how_long_each_part_of_its_drawing_took() {
    let written = WrittenLines::default();
    let mut frame_log = FrameLog::writing_to(Instant::now(), Box::new(written.clone()));
    let now = Instant::now();

    frame_log.frame_presented(now, now);
    frame_log.frame_drawing_parts(LayerDrawingParts {
        waiting_for_drawables: Duration::from_micros(305_250),
        drawing_commands: Duration::from_micros(1_500),
        waiting_until_scheduled: Duration::from_micros(125),
    });

    let log = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    assert_eq!(
        log.lines().last(),
        Some("frame 1 drawing: drawables_ms=305.250 commands_ms=1.500 scheduled_ms=0.125")
    );
}

#[derive(Clone)]
struct HandMovedClocks {
    monotonic: Rc<RefCell<Instant>>,
    since_unix_epoch: Rc<RefCell<Duration>>,
}

impl HandMovedClocks {
    fn move_on(&self, monotonic: Duration, wall: Duration) {
        *self.monotonic.borrow_mut() += monotonic;
        *self.since_unix_epoch.borrow_mut() += wall;
    }
}

impl FrameLogClocks for HandMovedClocks {
    fn now(&self) -> Instant {
        *self.monotonic.borrow()
    }

    fn since_unix_epoch(&self) -> Option<Duration> {
        Some(*self.since_unix_epoch.borrow())
    }
}

fn frame_log_on_hand_moved_clocks(written: &WrittenLines) -> (FrameLog, HandMovedClocks) {
    let program_started = Instant::now();
    let clocks = HandMovedClocks {
        monotonic: Rc::new(RefCell::new(program_started)),
        since_unix_epoch: Rc::new(RefCell::new(Duration::from_secs(1_000))),
    };
    let frame_log = FrameLog::writing_on_clocks(
        program_started,
        Box::new(written.clone()),
        Box::new(clocks.clone()),
    );
    (frame_log, clocks)
}

#[test]
fn a_key_is_timed_on_the_wall_clock_even_when_the_monotonic_clock_has_fallen_behind_it() {
    let written = WrittenLines::default();
    let (frame_log, clocks) = frame_log_on_hand_moved_clocks(&written);
    clocks.move_on(Duration::from_secs(10), Duration::from_micros(10_000_500));
    let arrived = clocks.now();
    clocks.move_on(Duration::from_micros(200), Duration::from_micros(200));
    frame_log.key_pressed(arrived, clocks.now());
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    assert_eq!(
        text,
        "key pressed: since_start_ms=10000.000 unix_ms=1010000.500 handled_ms=0.200\n"
    );
}

#[cfg(not(feature = "part-timing"))]
#[test]
fn a_frame_presented_with_part_timing_switched_off_writes_no_parts_line() {
    let written = WrittenLines::default();
    let (mut frame_log, clocks) = frame_log_on_hand_moved_clocks(&written);
    part_timing::time_part("stamp_values", || {});
    frame_log.frame_presented(clocks.now(), clocks.now());
    frame_log.frame_parts_timed();
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    assert_eq!(
        text,
        "frame 1 presented: since_start_ms=0.000 unix_ms=1000000.000 app_ms=0.000 draw_ms=0.000\n"
    );
}

#[cfg(feature = "part-timing")]
#[test]
fn a_frames_parts_are_written_in_start_order_each_run_apart_with_their_place() {
    use part_timing::time_part;
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);
    let written = WrittenLines::default();
    let (mut frame_log, clocks) = frame_log_on_hand_moved_clocks(&written);
    frame_log.frame_presented(clocks.now(), clocks.now());
    frame_log.frame_parts_timed();
    time_part("stamp_values", || time_part("notebook_view", || {}));
    time_part("stamp_values", || {});
    clocks.move_on(Duration::from_millis(40), Duration::from_millis(40));
    frame_log.frame_presented(clocks.now(), clocks.now());
    frame_log.frame_parts_timed();
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    assert_eq!(
        text,
        "frame 1 presented: since_start_ms=0.000 unix_ms=1000000.000 app_ms=0.000 draw_ms=0.000\n\
         frame 2 presented: since_start_ms=40.000 unix_ms=1000040.000 app_ms=0.000 draw_ms=0.000\n\
         frame 2 parts: since_start_ms=40.000 unix_ms=1000040.000 stamp_values_ms=3.000 \
         stamp_values/notebook_view_ms=1.000 stamp_values_ms=1.000\n"
    );
}

#[cfg(feature = "part-timing")]
#[test]
fn a_part_named_in_words_apart_is_written_with_its_words_joined_by_underscores() {
    use part_timing::{time_part_and_its_steps, time_step};
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);
    let written = WrittenLines::default();
    let (mut frame_log, clocks) = frame_log_on_hand_moved_clocks(&written);
    time_part_and_its_steps("list", || {
        time_step("list rows", || time_step("list row", || {}));
    });
    frame_log.frame_presented(clocks.now(), clocks.now());
    frame_log.frame_parts_timed();
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    assert_eq!(
        text,
        "frame 1 presented: since_start_ms=0.000 unix_ms=1000000.000 app_ms=0.000 draw_ms=0.000\n\
         frame 1 parts: since_start_ms=0.000 unix_ms=1000000.000 list_ms=5.000 list/list_rows_ms=3.000 \
         list_rows/list_row_ms=1.000\n"
    );
}
