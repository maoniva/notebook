//! What the measuring build adds to the host's drawing: frames and textures kept for its test draws, and a test draw
//! asked for by the measuring pass and made in the layout pass, where the app's own frames are drawn and presented.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use drawing::FrameSize;
use drawing_vello::measuring::KeptTexture;
use host_contract::Frame;

use super::{FrameDrawing, fit_layer};
use crate::measuring::{note_cause, note_frame};

/// A frame the measuring pass draws in place of the app's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TestDraw {
    /// The kept textures side by side, moved right by `shift` widths of the screen, with no display list drawn.
    Compose {
        /// How far right, in widths: 0 shows the middle texture alone.
        shift: f64,
    },
    /// The kept frame at this place, drawn whole from its display lists.
    Redraw {
        /// Which kept frame, counted round.
        kept_frame: usize,
    },
}

thread_local! {
    static KEPT_FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    static KEPT_TEXTURES: RefCell<Vec<KeptTexture>> = const { RefCell::new(Vec::new()) };
    static HELD_TEXTURES: RefCell<Vec<KeptTexture>> = const { RefCell::new(Vec::new()) };
    static REQUEST: Cell<Option<TestDraw>> = const { Cell::new(None) };
}

/// Asks the next layout pass for `draw` in place of the app's frame.
pub fn request(draw: TestDraw) {
    REQUEST.set(Some(draw));
}

/// Whether a test draw waits for a layout pass.
pub fn request_waits() -> bool {
    let request = REQUEST.take();
    REQUEST.set(request);
    request.is_some()
}

/// Keeps `frame` for the test draws, after those kept before it.
pub fn keep_frame(frame: Frame) {
    KEPT_FRAMES.with_borrow_mut(|frames| frames.push(frame));
}

/// How many frames are kept.
pub fn kept_frame_count() -> usize {
    KEPT_FRAMES.with_borrow(Vec::len)
}

/// How many textures are kept or held.
pub fn texture_count() -> usize {
    KEPT_TEXTURES.with_borrow(Vec::len) + HELD_TEXTURES.with_borrow(Vec::len)
}

/// Lets go of every texture kept or held.
pub fn drop_textures() {
    KEPT_TEXTURES.with_borrow_mut(Vec::clear);
    HELD_TEXTURES.with_borrow_mut(Vec::clear);
}

impl FrameDrawing {
    /// The frame on screen, as the app last drew it.
    pub fn last_presented_frame(&self) -> Option<Frame> {
        self.last_presented.clone()
    }

    /// Draws each kept frame into a full-screen texture of `size` device pixels, in place of the textures kept
    /// before, and says how long each took.
    pub fn keep_textures_of_kept_frames(
        &mut self,
        size: FrameSize,
    ) -> Result<Vec<Duration>, String> {
        let layer_drawing = self
            .layer_drawing
            .as_mut()
            .ok_or("the graphics card is not ready")?;
        let mut textures = Vec::new();
        let mut times = Vec::new();
        KEPT_FRAMES.with_borrow(|frames| {
            for frame in frames {
                let started = Instant::now();
                let texture = layer_drawing
                    .keep_texture_of(frame, size)
                    .map_err(|not_drawn| not_drawn.reason())?;
                times.push(started.elapsed());
                textures.push(texture);
            }
            Ok::<(), String>(())
        })?;
        KEPT_TEXTURES.with_borrow_mut(|kept| *kept = textures);
        Ok(times)
    }

    /// Holds `count` full-screen textures in all, the kept ones among them, drawing the first kept frame into each
    /// new one and letting go of those past `count`.
    pub fn hold_textures(&mut self, count: usize, size: FrameSize) -> Result<(), String> {
        let layer_drawing = self
            .layer_drawing
            .as_mut()
            .ok_or("the graphics card is not ready")?;
        let extra = count.saturating_sub(KEPT_TEXTURES.with_borrow(Vec::len));
        HELD_TEXTURES.with_borrow_mut(|held| held.truncate(extra));
        while HELD_TEXTURES.with_borrow(Vec::len) < extra {
            let texture = KEPT_FRAMES.with_borrow(|frames| {
                let frame = frames.first().ok_or("no frame is kept")?;
                layer_drawing
                    .keep_texture_of(frame, size)
                    .map_err(|not_drawn| not_drawn.reason())
            })?;
            HELD_TEXTURES.with_borrow_mut(|held| held.push(texture));
        }
        Ok(())
    }

    /// Whether a test draw waits for a layout pass that could draw it.
    pub fn test_draw_waits(&self) -> bool {
        request_waits() && !self.holds_frames_back()
    }

    /// Makes the test draw the measuring pass asked for, if it asked for one, at `size` device pixels, and says
    /// whether it did. The app's own frame is owed afterwards.
    pub fn draw_for_measuring(&mut self, size: FrameSize) -> bool {
        if self.holds_frames_back() {
            return false;
        }
        let Some(request) = REQUEST.take() else {
            return false;
        };
        let bounds = self.drawing_view.bounds();
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            return false;
        };
        fit_layer(layer_drawing, bounds);
        let presented = match request {
            TestDraw::Compose { shift } => KEPT_TEXTURES.with_borrow(|kept| {
                let width = f64::from(size.width);
                let placed: Vec<(&KeptTexture, f64)> = kept
                    .iter()
                    .zip([-1.0, 0.0, 1.0])
                    .map(|(texture, place)| (texture, ((place + shift) * width).round()))
                    .collect();
                note_cause("composed kept textures");
                layer_drawing.compose_kept_textures(&placed, size).is_ok()
            }),
            TestDraw::Redraw { kept_frame } => KEPT_FRAMES.with_borrow(|frames| {
                note_cause("redrawn whole");
                frames
                    .get(kept_frame % frames.len().max(1))
                    .is_some_and(|frame| layer_drawing.draw(frame, size).is_ok())
            }),
        };
        note_frame(Duration::ZERO, presented);
        if presented {
            self.presents.note_presented();
        }
        self.last_presented = None;
        self.frame_owed = true;
        true
    }
}
