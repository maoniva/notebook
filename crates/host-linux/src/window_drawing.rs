use std::path::PathBuf;
use std::sync::Arc;

use drawing::{FrameRenderer, FrameSize};
use drawing_vello::{
    GraphicsCardRenderer, GraphicsCardSurface, Image, NotPresented, PreparationSettings,
    RendererPreparation,
};
use host_contract::Frame;
use winit::window::Window;

use super::RunError;
use host_shared::{FrameLog, FramesDrawnBy, GraphicsCardPreparation};

/// The app's frames drawn on the graphics card onto a window's surface, each presented when it is drawn.
///
/// Where the graphics card cannot present to the window, as on an X server with no way to share the card's memory,
/// the frames are drawn with the software driver instead, through the same graphics library, and the frame log says
/// so.
pub struct WindowDrawing {
    renderer: GraphicsCardRenderer,
    surface: GraphicsCardSurface,
    window: Arc<dyn Window>,
}

impl std::fmt::Debug for WindowDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowDrawing")
            .field("renderer", &self.renderer)
            .field("surface", &self.surface)
            .finish_non_exhaustive()
    }
}

/// The graphics card being made ready for a window that is not open yet, keeping the pipelines it compiles in a
/// folder when one is given.
pub struct WindowDrawingPreparation {
    preparation: RendererPreparation,
    settings: PreparationSettings,
}

impl std::fmt::Debug for WindowDrawingPreparation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowDrawingPreparation")
            .finish_non_exhaustive()
    }
}

impl WindowDrawingPreparation {
    /// Starts making the graphics card ready, on a thread of its own.
    #[must_use]
    pub fn start(pipeline_cache_folder: Option<PathBuf>) -> Self {
        let settings = PreparationSettings {
            software_driver: false,
            pipeline_cache_folder,
        };
        Self {
            preparation: RendererPreparation::start_with(settings.clone()),
            settings,
        }
    }
}

impl WindowDrawing {
    /// Waits for `preparation`, and draws with its renderer onto a surface of `window` at `size` device pixels, or
    /// with the software driver where the graphics card cannot present to it.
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
        let renderer = preparation
            .preparation
            .finish()
            .map_err(RunError::from_platform)?;
        note_ready(frame_log, &renderer);
        let (renderer, surface) = match renderer.surface_on_window(Arc::clone(window), size) {
            Ok(surface) => (renderer, surface),
            Err(unavailable) if !renderer.adapter().is_software_driver => {
                drop(renderer);
                if let Some(frame_log) = frame_log {
                    frame_log.happening("drawing with the software driver", &unavailable.reason);
                }
                on_software_driver(preparation.settings, window, size, frame_log)?
            }
            Err(unavailable) => return Err(RunError::from_platform(unavailable)),
        };
        Ok(Self {
            renderer,
            surface,
            window: Arc::clone(window),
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

    /// The size the last frame was drawn at, in device pixels.
    pub fn size(&self) -> FrameSize {
        self.surface.size()
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`], as a driven window does.
    pub fn keep_frames_readable(&mut self) {
        self.surface.keep_frames_readable();
    }

    /// The pixels of the last frame presented, read back from the graphics card, once frames are kept readable.
    pub fn last_frame(&self) -> Option<Image> {
        self.surface.read_last_frame()
    }
}

fn on_software_driver(
    settings: PreparationSettings,
    window: &Arc<dyn Window>,
    size: FrameSize,
    frame_log: Option<&FrameLog>,
) -> Result<(GraphicsCardRenderer, GraphicsCardSurface), RunError> {
    let renderer = RendererPreparation::start_with(PreparationSettings {
        software_driver: true,
        ..settings
    })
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
    let adapter = renderer.adapter();
    let times = renderer.preparation_times();
    frame_log.graphics_card_ready(
        GraphicsCardPreparation {
            drawn_by: FramesDrawnBy::adapter(adapter.is_software_driver),
            device: times.device,
            renderer: times.shaders,
        },
        &format!(
            "adapter=\"{}\" driver=\"{}\" kept_pipelines={}",
            adapter.name,
            adapter.driver,
            renderer.kept_pipelines().name()
        ),
    );
}
