use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Instant;

use drawing::FrameSize;
use drawing_skia::{GraphicsCardRenderer, Image, RendererPreparation};
use host_apple::LayerDrawing;
use host_contract::Frame;
use host_shared::FrameLog;

/// A renderer on the Mac's graphics card.
pub fn renderer() -> GraphicsCardRenderer {
    RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws")
}

/// A drawing onto a layer of its own, on the Mac's graphics card.
pub fn layer_drawing() -> LayerDrawing {
    LayerDrawing::new(renderer())
}

/// The pixels of `frame` drawn at `size` on a layer.
pub fn read_back(frame: &Frame, size: FrameSize) -> Image {
    let mut drawing = layer_drawing();
    drawing.keep_frames_readable();
    drawing.draw(frame, size).expect("the frame is presented");
    drawing.last_frame().expect("the frame is read back")
}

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

/// The lines `write` writes to a frame log, each without its times.
pub fn lines_without_times(write: impl FnOnce(&FrameLog)) -> Vec<String> {
    let written = WrittenLines::default();
    write(&FrameLog::writing_to(
        Instant::now(),
        Box::new(written.clone()),
    ));
    let text = String::from_utf8(written.0.borrow().clone()).expect("the log is text");
    text.lines()
        .map(|line| {
            let (happening, rest) = line
                .split_once(": since_start_ms=")
                .expect("the line has its times");
            let after_times = rest
                .split_once(" unix_ms=")
                .and_then(|(_, after)| after.split_once(' '));
            format!(
                "{happening}: {}",
                after_times.map_or("", |(_, details)| details)
            )
        })
        .collect()
}
