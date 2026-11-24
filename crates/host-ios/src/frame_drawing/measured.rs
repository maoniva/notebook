//! What the measuring build adds to the host's drawing: frames and textures kept for its test draws, and a test draw
//! asked for by the measuring pass and made in the layout pass, where the app's own frames are drawn and presented.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use drawing::{DisplayItem, DisplayList, FrameSize};
use drawing_vello::measuring::skia::SkiaDrawn;
use drawing_vello::measuring::skia_metal::{SkiaDraw, SkiaOnMetal};
use drawing_vello::measuring::{DrawnParts, KeptTexture, PlainComposing, note_drawn_parts};
use host_apple::{LayerDrawing, MovedLayers};
use host_contract::Frame;

use super::{FrameDrawing, fit_layer};
use crate::measuring::{TestMode, kept_frame_shown, note_cause, note_frame};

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
    static KEPT_TEXTURES: RefCell<Vec<KeptTexture>> = const { RefCell::new(Vec::new()) };
    static HELD_TEXTURES: RefCell<Vec<KeptTexture>> = const { RefCell::new(Vec::new()) };
    static PLAIN_COMPOSING: RefCell<Option<PlainComposing>> = const { RefCell::new(None) };
    static SKIA: RefCell<Option<SkiaOnMetal>> = const { RefCell::new(None) };
    static MOVED_LAYERS: RefCell<Option<MovedLayers>> = const { RefCell::new(None) };
    static REQUEST: Cell<Option<TestDraw>> = const { Cell::new(None) };
    static WHY_NOT_DRAWN: RefCell<Option<String>> = const { RefCell::new(None) };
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

/// Why the last test draw that failed did, once.
pub fn take_why_not_drawn() -> Option<String> {
    WHY_NOT_DRAWN.take()
}

/// Keeps `frame` for the test draws, after those kept before it.
pub fn keep_frame(frame: Frame) {
    KEPT_FRAMES.with_borrow_mut(|frames| frames.push(frame));
}

/// How many frames are kept.
pub fn kept_frame_count() -> usize {
    KEPT_FRAMES.with_borrow(Vec::len)
}

fn glyph_count(list: &DisplayList) -> usize {
    list.items()
        .iter()
        .map(|item| match item {
            DisplayItem::GlyphRun(run) => run.glyphs.len(),
            DisplayItem::Clip { items, .. }
            | DisplayItem::Faded { items, .. }
            | DisplayItem::Scaled { items, .. } => glyph_count(items),
            _ => 0,
        })
        .sum()
}

/// How many glyphs each kept frame's display list holds.
pub fn kept_frame_glyph_counts() -> Vec<usize> {
    KEPT_FRAMES.with_borrow(|frames| {
        frames
            .iter()
            .map(|frame| glyph_count(&frame.display_list))
            .collect()
    })
}

/// How many textures are kept or held.
pub fn texture_count() -> usize {
    KEPT_TEXTURES.with_borrow(Vec::len) + HELD_TEXTURES.with_borrow(Vec::len)
}

/// Lets go of every texture kept or held.
pub fn drop_textures() {
    KEPT_TEXTURES.with_borrow_mut(Vec::clear);
    HELD_TEXTURES.with_borrow_mut(Vec::clear);
    PLAIN_COMPOSING.set(None);
}

/// Whether what `mode` draws from was made.
pub fn is_ready_for(mode: TestMode) -> bool {
    match mode {
        TestMode::Redraw => kept_frame_count() > 0,
        TestMode::Compose | TestMode::PlainCompose => KEPT_TEXTURES.with_borrow(Vec::len) > 0,
        TestMode::SkiaRedraw => kept_frame_count() > 0 && SKIA.with_borrow(Option::is_some),
        TestMode::SkiaCompose => SKIA.with_borrow(|skia| {
            skia.as_ref()
                .is_some_and(|skia| skia.kept_image_count() > 0)
        }),
        TestMode::PlatformLayers => MOVED_LAYERS
            .with_borrow(|layers| layers.as_ref().is_some_and(|layers| !layers.is_empty())),
    }
}

/// Where each of three parts' left edges lies, in widths of the screen, when the parts lie `shift` widths right.
fn lefts(shift: f64, width: f64) -> [f64; 3] {
    [-1.0, 0.0, 1.0].map(|place: f64| ((place + shift) * width).round())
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

    /// Draws each kept frame into a full-screen texture of `size` device pixels, in place of the textures kept
    /// before, and says how long each took.
    pub fn keep_textures_of_kept_frames(
        &mut self,
        size: FrameSize,
    ) -> Result<Vec<Duration>, String> {
        let layer_drawing = self.ready_layer_drawing()?;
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
        let layer_drawing = self.ready_layer_drawing()?;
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

    /// Makes one layer of the platform's for each kept frame and draws the frame onto it once, at `size` device
    /// pixels.
    pub fn draw_platform_layers(&mut self, size: FrameSize) -> Result<usize, String> {
        let bounds = self.drawing_view.bounds();
        let layer_drawing = self.ready_layer_drawing()?;
        fit_layer(layer_drawing, bounds);
        let layers =
            KEPT_FRAMES.with_borrow(|frames| layer_drawing.layers_drawn_once(frames, size))?;
        let count = layers.len();
        MOVED_LAYERS.set(Some(layers));
        Ok(count)
    }

    /// Lets go of the platform's layers, and owes the app's frame.
    pub fn drop_platform_layers(&mut self) {
        MOVED_LAYERS.set(None);
        self.frame_owed = true;
    }

    /// Makes Skia's context and has Skia keep an image of each kept frame at `size` device pixels, and says how
    /// much of each frame Skia drew.
    pub fn start_skia(&mut self, size: FrameSize) -> Result<Vec<SkiaDrawn>, String> {
        let layer_drawing = self.ready_layer_drawing()?;
        let mut skia = layer_drawing.skia()?;
        let drawn = KEPT_FRAMES.with_borrow(|frames| {
            frames
                .iter()
                .map(|frame| {
                    skia.keep_image_of(&frame.display_list, frame.scale, size)?;
                    Ok(skia.last_drawn())
                })
                .collect::<Result<Vec<SkiaDrawn>, String>>()
        })?;
        SKIA.set(Some(skia));
        Ok(drawn)
    }

    /// Lets go of Skia's context and images, and sets the layer up as the renderer had it.
    pub fn end_skia(&mut self) {
        if SKIA.take().is_some()
            && let Some(layer_drawing) = self.layer_drawing.as_ref()
        {
            layer_drawing.end_skia();
        }
        self.frame_owed = true;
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
        let drawn = draw_test(layer_drawing, request, size, bounds.size.width);
        let presented = drawn.is_ok();
        if let Err(why) = drawn {
            WHY_NOT_DRAWN.set(Some(why));
        }
        note_frame(Duration::ZERO, presented);
        if presented && request.mode != TestMode::PlatformLayers {
            self.presents.note_presented();
        }
        self.last_presented = None;
        self.frame_owed = true;
        true
    }
}

fn with_kept_frame<R>(
    request: TestDraw,
    draw: impl FnOnce(&Frame) -> Result<R, String>,
) -> Result<R, String> {
    KEPT_FRAMES.with_borrow(|frames| {
        frames
            .get(kept_frame_shown(request.frame, frames.len()))
            .ok_or_else(|| "no frame is kept".to_owned())
            .and_then(draw)
    })
}

fn with_skia<R>(draw: impl FnOnce(&mut SkiaOnMetal) -> Result<R, String>) -> Result<R, String> {
    SKIA.with_borrow_mut(|skia| {
        skia.as_mut()
            .ok_or_else(|| "Skia was not started".to_owned())
            .and_then(draw)
    })
}

fn draw_test(
    layer_drawing: &mut LayerDrawing,
    request: TestDraw,
    size: FrameSize,
    width_in_points: f64,
) -> Result<(), String> {
    let pixel_lefts = lefts(request.shift, f64::from(size.width));
    match request.mode {
        TestMode::Redraw => {
            note_cause("redrawn whole");
            with_kept_frame(request, |frame| {
                layer_drawing
                    .draw(frame, size)
                    .map_err(|not_presented| not_presented.reason())
            })
        }
        TestMode::Compose | TestMode::PlainCompose => KEPT_TEXTURES.with_borrow(|kept| {
            let placed: Vec<(&KeptTexture, f64)> = kept.iter().zip(pixel_lefts).collect();
            let composed = if request.mode == TestMode::Compose {
                note_cause("composed kept textures");
                layer_drawing.compose_kept_textures(&placed, size)
            } else {
                note_cause("composed kept textures by a plain pass");
                PLAIN_COMPOSING.with_borrow_mut(|composing| {
                    let composing =
                        composing.get_or_insert_with(|| layer_drawing.plain_composing());
                    layer_drawing.compose_kept_textures_plainly(composing, &placed, size)
                })
            };
            composed.map_err(|not_presented| not_presented.reason())
        }),
        TestMode::SkiaRedraw => {
            note_cause("redrawn whole by Skia");
            with_kept_frame(request, |frame| {
                with_skia(|skia| {
                    let draw = SkiaDraw::DisplayList(&frame.display_list, frame.scale);
                    layer_drawing.draw_with_skia(skia, draw, size)
                })
            })
        }
        TestMode::SkiaCompose => {
            note_cause("composed kept images by Skia");
            with_skia(|skia| {
                layer_drawing.draw_with_skia(skia, SkiaDraw::KeptImages(&pixel_lefts), size)
            })
        }
        TestMode::PlatformLayers => {
            note_cause("platform layers moved");
            MOVED_LAYERS.with_borrow(|layers| {
                let layers = layers.as_ref().ok_or("no platform layer was made")?;
                let started = Instant::now();
                layers.place(&lefts(request.shift, width_in_points));
                note_drawn_parts(DrawnParts {
                    scene: started.elapsed(),
                    ..DrawnParts::default()
                });
                Ok(())
            })
        }
    }
}
