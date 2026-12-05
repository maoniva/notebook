use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use drawing::{Colour, FrameSize};
use drawing_skia::{KeptImage, PlacedImage};
use host_apple::{ComposedImages, LayerDrawing};
use host_contract::Frame;

use super::{FrameDrawing, fit_layer};
use crate::measuring::{
    FrameTimes, TestMode, kept_frame_shown, note_cause, note_finished_frames, note_frame,
};

const COMPOSED_BACKGROUND: Colour = Colour {
    red: 255,
    green: 255,
    blue: 255,
    alpha: 255,
};

/// A frame the measuring pass draws in place of the app's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestDraw {
    /// What is drawn.
    pub mode: TestMode,
    /// Which frame of its section this is, from 0.
    pub frame: u32,
    /// For a mode that slides the three parts: how far right they lie, in widths of the screen, where 0 shows the
    /// middle one alone.
    pub shift: f64,
}

thread_local! {
    static KEPT_FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    static KEPT_IMAGES: RefCell<Vec<KeptImage>> = const { RefCell::new(Vec::new()) };
    static REQUEST: Cell<Option<TestDraw>> = const { Cell::new(None) };
    static WHY_NOT_DRAWN: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Asks the next layout pass for `draw` in place of the app's frame.
pub fn request(draw: TestDraw) {
    REQUEST.set(Some(draw));
}

/// Whether a test draw waits for a layout pass.
pub fn request_waits() -> bool {
    let request = REQUEST.get();
    request.is_some()
}

/// Why the last test draw that failed did, once.
pub fn take_why_not_drawn() -> Option<String> {
    WHY_NOT_DRAWN.take()
}

/// Keeps `frame` for the test draws, after those kept before it.
pub fn keep_frame(frame: Frame) {
    KEPT_FRAMES.with_borrow_mut(|frames| frames.push(frame));
}

/// Whether what `mode` draws from was made.
pub fn is_ready_for(mode: TestMode) -> bool {
    match mode {
        TestMode::Redraw => KEPT_FRAMES.with_borrow(|frames| !frames.is_empty()),
        TestMode::Compose => KEPT_IMAGES.with_borrow(|images| !images.is_empty()),
    }
}

/// Lets go of every image Skia keeps.
pub fn drop_images() {
    KEPT_IMAGES.with_borrow_mut(Vec::clear);
}

fn lefts(shift: f64, width: f64) -> [f32; 3] {
    [-1.0, 0.0, 1.0].map(|place: f64| {
        geometry::pixels_from_whole(geometry::whole_pixels_nearest((place + shift) * width))
    })
}

impl FrameDrawing {
    /// The frame on screen, as the app last drew it.
    pub fn last_presented_frame(&self) -> Option<Frame> {
        self.last_presented.clone()
    }

    fn ready_layer_drawing(&mut self) -> Result<&mut LayerDrawing, String> {
        self.layer_drawing
            .as_mut()
            .ok_or_else(|| "the graphics card is not ready".to_owned())
    }

    /// Has Skia keep an image of each kept frame at `size` device pixels, in place of those kept before, and says
    /// how long each took.
    pub fn keep_images(&mut self, size: FrameSize) -> Result<Vec<Duration>, String> {
        let layer_drawing = self.ready_layer_drawing()?;
        let frames = KEPT_FRAMES.with_borrow(Clone::clone);
        let mut images = Vec::with_capacity(frames.len());
        let mut times = Vec::with_capacity(frames.len());
        for frame in &frames {
            let started = Instant::now();
            let image = layer_drawing
                .keep_image(frame, size)
                .ok_or_else(|| "Skia made no surface for a kept image".to_owned())?;
            times.push(started.elapsed());
            images.push(image);
        }
        KEPT_IMAGES.with_borrow_mut(|kept| *kept = images);
        Ok(times)
    }

    /// Has each frame wait for the graphics card to finish it, or stops.
    pub const fn wait_for_the_graphics_card(&mut self, waits: bool) {
        if let Some(layer_drawing) = self.layer_drawing.as_mut() {
            layer_drawing.wait_for_the_graphics_card(waits);
        }
    }

    /// Passes the recorder what the graphics card reported of the frames presented.
    pub fn note_finished_frames(&mut self) {
        if let Some(layer_drawing) = self.layer_drawing.as_mut() {
            let reported = layer_drawing.finished_frames();
            note_finished_frames(
                reported.finished.iter().map(|frame| frame.drawing),
                reported.lost,
            );
        }
    }

    /// Makes the test draw the measuring pass asked for, if it asked, at `size` device pixels, in place of the app's
    /// frame, and says whether it made one.
    pub fn draw_for_measuring(&mut self, size: FrameSize) -> bool {
        let Some(draw) = REQUEST.take() else {
            return false;
        };
        let bounds = self.drawing_view.bounds();
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            WHY_NOT_DRAWN.set(Some("the graphics card is not ready".to_owned()));
            return true;
        };
        fit_layer(layer_drawing, bounds);
        note_cause("test draw");
        let started = Instant::now();
        let drawn = match draw.mode {
            TestMode::Redraw => KEPT_FRAMES.with_borrow(|frames| {
                frames
                    .get(kept_frame_shown(draw.frame, frames.len()))
                    .map_or(Ok(()), |frame| {
                        layer_drawing.draw(frame, size).map_err(|not| not.reason())
                    })
            }),
            TestMode::Compose => KEPT_IMAGES.with_borrow(|images| {
                let scale =
                    KEPT_FRAMES.with_borrow(|frames| frames.first().map(|frame| frame.scale));
                let lefts = lefts(draw.shift, f64::from(size.width));
                let placed: Vec<PlacedImage<'_>> = images
                    .iter()
                    .zip(lefts)
                    .map(|(image, left)| PlacedImage { image, left })
                    .collect();
                layer_drawing
                    .draw_kept_images(
                        &ComposedImages {
                            placed: &placed,
                            background: COMPOSED_BACKGROUND,
                            scale: scale.unwrap_or(geometry::Scale(1.0)),
                        },
                        size,
                    )
                    .map_err(|not| not.reason())
            }),
        };
        let presented = drawn.is_ok();
        if let Err(why) = drawn {
            WHY_NOT_DRAWN.set(Some(why));
        }
        note_frame(
            FrameTimes {
                app_part: Duration::ZERO,
                drawing_on_main_thread: started.elapsed(),
            },
            presented,
        );
        self.note_finished_frames();
        if presented {
            self.presents.note_presented();
        }
        self.last_presented = None;
        true
    }
}
