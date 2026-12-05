use std::path::PathBuf;
use std::sync::Arc;

use drawing::{FrameRenderer, FrameSize};
use drawing_skia::{
    CardChoice, GraphicsCardRenderer, GraphicsCardSurface, Image, ImageSize, NotPresented,
    ProcessorRenderer, RendererPreparation,
};
use host_contract::Frame;
use winit::window::Window;

use super::RunError;
use host_shared::{FrameLog, FramesDrawnBy, GraphicsCardPreparation};

/// The app's frames drawn with Skia on the graphics card onto a swapchain of the window's, each presented when it is
/// drawn.
///
/// Where the graphics card cannot present to the window, as on an X server with no way to share the card's memory,
/// the frames are drawn with the software driver instead, through the same Vulkan code, and the frame log says so.
pub struct WindowDrawing {
    surface: GraphicsCardSurface,
    renderer: GraphicsCardRenderer,
    window: Arc<dyn Window>,
    processor_frames: Option<ProcessorFrames>,
}

impl std::fmt::Debug for WindowDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowDrawing")
            .field("renderer", &self.renderer)
            .field("surface", &self.surface)
            .finish_non_exhaustive()
    }
}

/// The graphics card being made ready, on a thread of its own, for a window that is not open yet.
#[derive(Debug)]
pub struct WindowDrawingPreparation {
    preparation: RendererPreparation,
}

impl WindowDrawingPreparation {
    /// Starts making the graphics card ready, on a thread of its own.
    #[must_use]
    pub fn start() -> Self {
        Self {
            preparation: RendererPreparation::start(CardChoice::GraphicsCard),
        }
    }
}

impl WindowDrawing {
    /// Waits for `preparation`, and draws with its renderer onto a swapchain of `window` at `size` device pixels, or
    /// with the software driver where the graphics card cannot present to it, or where there is no graphics card.
    ///
    /// # Errors
    ///
    /// Returns an error when neither the graphics card nor the software driver can draw onto the window.
    pub fn new(
        preparation: WindowDrawingPreparation,
        window: &Arc<dyn Window>,
        size: FrameSize,
        frame_log: Option<&FrameLog>,
    ) -> Result<Self, RunError> {
        let on_graphics_card = preparation.preparation.finish().and_then(|renderer| {
            note_ready(frame_log, &renderer);
            let surface = renderer.surface_on_window(Arc::clone(window), size)?;
            Ok((renderer, surface))
        });
        let (renderer, surface) = match on_graphics_card {
            Ok(drawing) => drawing,
            Err(unavailable) => {
                if let Some(frame_log) = frame_log {
                    frame_log.happening("drawing with the software driver", &unavailable.reason);
                }
                on_software_driver(window, size, frame_log)?
            }
        };
        Ok(Self {
            surface,
            renderer,
            window: Arc::clone(window),
            processor_frames: None,
        })
    }

    /// Draws `frame` onto the window at `size` device pixels, and presents it.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the window, which keeps the last frame.
    pub fn draw(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        self.window.pre_present_notify();
        self.renderer
            .draw_frame(&frame.display_list, frame.scale, &mut self.surface)
    }

    /// Draws `frame`, just presented, again on the processor and writes it, once [`Self::write_processor_frames_to`]
    /// named a file, and does nothing otherwise.
    ///
    /// # Errors
    ///
    /// Returns what failed when the frame could not be drawn or written; the file is then removed, so that no check
    /// reads the frame before as this one.
    pub fn write_processor_frame(&mut self, frame: &Frame) -> Result<(), String> {
        let size = self.surface.size();
        let Some(processor_frames) = &mut self.processor_frames else {
            return Ok(());
        };
        processor_frames.write(frame, size).inspect_err(|_| {
            let _already_gone = std::fs::remove_file(&processor_frames.file);
        })
    }

    /// The size the last frame was drawn at, in device pixels.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        self.surface.size()
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`], as a driven window does.
    pub const fn keep_frames_readable(&mut self) {
        self.surface.keep_frames_readable();
    }

    /// The pixels of the last frame presented, read back from the graphics card, once frames are kept readable.
    #[must_use]
    pub fn last_frame(&self) -> Option<Image> {
        self.surface.last_frame()
    }

    /// Draws each frame presented from now on on the processor too, with the renderer that draws stored images, and
    /// writes it as a PNG to `file` in place of the one before, for a check of the real program to store as its
    /// stored image, through [`Self::write_processor_frame`].
    pub fn write_processor_frames_to(&mut self, file: PathBuf) {
        self.processor_frames = Some(ProcessorFrames {
            renderer: ProcessorRenderer::new(),
            file,
        });
    }
}

struct ProcessorFrames {
    renderer: ProcessorRenderer,
    file: PathBuf,
}

impl ProcessorFrames {
    fn write(&mut self, frame: &Frame, size: FrameSize) -> Result<(), String> {
        let mut image = Image::blank(ImageSize::from(size));
        self.renderer
            .draw_frame(&frame.display_list, frame.scale, &mut image)
            .map_err(|not_drawn| format!("the processor did not draw the frame: {not_drawn:?}"))?;
        let written = self.file.with_extension("png.part");
        std::fs::write(&written, image.into_png())
            .and_then(|()| std::fs::rename(&written, &self.file))
            .map_err(|error| format!("{} is not written: {error}", self.file.display()))
    }
}

fn on_software_driver(
    window: &Arc<dyn Window>,
    size: FrameSize,
    frame_log: Option<&FrameLog>,
) -> Result<(GraphicsCardRenderer, GraphicsCardSurface), RunError> {
    let renderer = RendererPreparation::start(CardChoice::SoftwareDriver)
        .finish()
        .map_err(RunError::from_platform)?;
    note_ready(frame_log, &renderer);
    let surface = renderer
        .surface_on_window(Arc::clone(window), size)
        .map_err(RunError::from_platform)?;
    Ok((renderer, surface))
}

fn note_ready(frame_log: Option<&FrameLog>, renderer: &GraphicsCardRenderer) {
    let Some(frame_log) = frame_log else {
        return;
    };
    let card = renderer.card();
    let times = renderer.preparation_times();
    frame_log.graphics_card_ready(
        GraphicsCardPreparation {
            drawn_by: FramesDrawnBy::adapter(card.is_software_driver),
            device: times.device,
            renderer: times.context,
        },
        &format!("card=\"{}\" driver=\"{}\"", card.name, card.driver),
    );
}
