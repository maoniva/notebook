use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use host_shared::{FrameLog, FramesDrawnBy, GraphicsCardPreparation};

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
