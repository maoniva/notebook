use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize};
use drawing_skia::{
    BandLength, CardChoice, GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable,
    Image, ImageSize, LayerGroupDrawing, NotPresented, ProcessorRenderer, ProgramsBuiltFromMemory,
    RendererPreparation,
};
use geometry::Scale;
use host_contract::Frame;
use winit::window::Window;

use super::RunError;
use host_shared::{FirstUse, FrameLog, FramesDrawnBy, GraphicsCardPreparation};

const KEPT_PIPELINES_FOLDER: &str = "pipelines";

/// How the renderer draws the layer groups of the app's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameLayerDrawing {
    /// Whether the frames are drawn straight through or from kept images, as the program people run draws them.
    pub layer_group_drawing: LayerGroupDrawing,
    /// How long each band of a layer larger than the frame is.
    pub band_length: BandLength,
}

#[cfg(feature = "layer-switches")]
impl FrameLayerDrawing {
    /// Every frame drawn straight through or not, with bands of `band_length` points, or of the renderer's own length
    /// when it is `None`.
    #[must_use]
    pub fn of_switches(straight_through: bool, band_length: Option<u16>) -> Self {
        Self {
            layer_group_drawing: if straight_through {
                LayerGroupDrawing::StraightThrough
            } else {
                LayerGroupDrawing::FromKeptImages
            },
            band_length: band_length
                .map_or_else(BandLength::default, |points| BandLength { points }),
        }
    }
}

impl Default for FrameLayerDrawing {
    fn default() -> Self {
        Self {
            layer_group_drawing: LayerGroupDrawing::FromKeptImages,
            band_length: BandLength::default(),
        }
    }
}

/// The app's frames drawn with Skia on the graphics card onto a swapchain of the window's, each presented when it is
/// drawn.
///
/// Where the graphics card cannot present to the window, as on an X server with no way to share the card's memory,
/// the frames are drawn with the software driver instead, through the same Vulkan code, and the frame log says so.
/// So they are when the graphics card is lost while the program runs, or refuses frame after frame.
///
/// Each frame is composed from the renderer's kept images, which outlive the swapchain but not the renderer.
pub struct WindowDrawing {
    surface: GraphicsCardSurface,
    renderer: GraphicsCardRenderer,
    layer_drawing: FrameLayerDrawing,
    window: Arc<dyn Window>,
    processor_frames: Option<ProcessorFrames>,
    frames_readable: bool,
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
    layer_drawing: FrameLayerDrawing,
    pipelines_cache_folder: Option<PathBuf>,
}

impl WindowDrawingPreparation {
    /// Starts making the graphics card ready, on a thread of its own, keeping its pipelines in `cache_folder` when
    /// `first_use` says to, and prepared for a warm-up when it warms up ([`RendererPreparation::for_warm_up`]).
    #[must_use]
    pub fn start(first_use: FirstUse, cache_folder: Option<&Path>) -> Self {
        let pipelines_cache_folder = cache_folder
            .filter(|_| first_use.keep_pipelines)
            .map(Path::to_owned);
        let preparation = RendererPreparation::start(
            CardChoice::GraphicsCard,
            pipeline_folder(pipelines_cache_folder.as_deref(), CardChoice::GraphicsCard),
        );
        Self {
            preparation: if first_use.warm_up {
                preparation.for_warm_up()
            } else {
                preparation
            },
            layer_drawing: FrameLayerDrawing::default(),
            pipelines_cache_folder,
        }
    }

    /// The same preparation, whose renderer draws layer groups as `layer_drawing` says.
    #[must_use]
    pub fn drawing_layers(self, layer_drawing: FrameLayerDrawing) -> Self {
        Self {
            layer_drawing,
            ..self
        }
    }

    /// The same preparation, whose renderer names in the frame log each program the graphics card compiles, for a
    /// check of what a warm-up leaves to compile, on the software driver too.
    #[must_use]
    pub fn naming_compiled_programs(self) -> Self {
        Self {
            preparation: self.preparation.naming_compiled_programs(),
            ..self
        }
    }
}

fn pipeline_folder(cache_folder: Option<&Path>, choice: CardChoice) -> Option<PathBuf> {
    let card_folder = match choice {
        CardChoice::GraphicsCard => "graphics-card",
        CardChoice::SoftwareDriver => "software-driver",
    };
    cache_folder.map(|folder| folder.join(KEPT_PIPELINES_FOLDER).join(card_folder))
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
        let settings = preparation.preparation.settings();
        let layer_drawing = preparation.layer_drawing;
        let on_graphics_card = ready_to_draw(preparation.preparation, layer_drawing, frame_log)
            .and_then(|renderer| {
                let surface = renderer.surface_on_window(Arc::clone(window), size)?;
                Ok((renderer, surface))
            });
        let (renderer, surface) = match on_graphics_card {
            Ok(drawing) => drawing,
            Err(unavailable) => {
                if let Some(frame_log) = frame_log {
                    frame_log.happening("drawing with the software driver", &unavailable.reason);
                }
                let software_driver = settings.start(
                    CardChoice::SoftwareDriver,
                    pipeline_folder(
                        preparation.pipelines_cache_folder.as_deref(),
                        CardChoice::SoftwareDriver,
                    ),
                );
                on_software_driver(window, size, frame_log, software_driver, layer_drawing)?
            }
        };
        Ok(Self {
            surface,
            renderer,
            layer_drawing,
            window: Arc::clone(window),
            processor_frames: None,
            frames_readable: false,
        })
    }

    /// Warms the renderer up with `display_list` at `scale`, as it would be drawn onto the window, and writes the
    /// pipelines it compiled to the folder they are kept in, when they are kept. Gives how long it took.
    ///
    /// # Errors
    ///
    /// Returns why it was not drawn.
    pub fn warm_up(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
    ) -> Result<Duration, String> {
        let started = Instant::now();
        let warmed_up = self.renderer.warm_up(display_list, scale, &self.surface);
        self.renderer.keep_pipelines();
        warmed_up
            .map(|()| started.elapsed())
            .map_err(|not_drawn| not_drawn.reason())
    }

    /// How many kept pipelines the renderer has read from the folder they are kept in.
    #[must_use]
    pub fn kept_pipelines_read(&self) -> usize {
        self.renderer.kept_pipelines_read()
    }

    /// Draws `frame` onto the window at `size` device pixels, and presents it, and then writes the pipelines the
    /// graphics card compiled for it to the folder they are kept in, when they are kept, so that the time it takes
    /// counts in the frame's.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the window, which keeps the last frame.
    pub fn draw(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        self.window.pre_present_notify();
        self.renderer
            .draw_frame(&frame.display_list, frame.scale, &mut self.surface)?;
        self.renderer.keep_pipelines();
        Ok(())
    }

    /// Writes to `frame_log` what the frame just presented did with the renderer's kept images.
    pub fn log_kept_images(&self, frame_log: &FrameLog) {
        if let Some(counts) = self.renderer.kept_image_counts() {
            frame_log.frame_kept_images(counts);
        }
    }

    /// Writes to the frame log each program the graphics card compiled since this was last called, which it can tell
    /// only while pipelines are kept or named, and forgets them otherwise; and the programs it built again from
    /// memory since, when it keeps them there ([`drawing_skia::ProgramsBuiltFromMemory`]).
    pub fn log_compiled_programs(&self, frame_log: Option<&FrameLog>) {
        let compiled = self.renderer.take_compiled_programs();
        let built_from_memory = self.renderer.take_programs_built_from_memory();
        let Some(frame_log) = frame_log else {
            return;
        };
        for program in compiled {
            frame_log.happening(
                "program compiled",
                &format!("name=\"{}\" key={:016x}", program.name, program.key),
            );
        }
        if let Some(built) = built_from_memory {
            frame_log.happening(ProgramsBuiltFromMemory::FRAME_LOG_NAME, &built.to_string());
        }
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

    /// Why each pipeline the graphics card compiled since the last call could not be kept, one line for each.
    #[must_use]
    pub fn take_pipelines_not_kept(&self) -> Vec<String> {
        self.renderer.take_pipelines_not_kept()
    }

    /// The size the last frame was drawn at, in device pixels.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        self.surface.size()
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`], as a driven window does.
    pub const fn keep_frames_readable(&mut self) {
        self.frames_readable = true;
        self.surface.keep_frames_readable();
    }

    /// Draws the next frames with the software driver, after the renderer drawing them stopped for good, as
    /// `not_presented` says: the graphics card was lost, or refused frame after frame.
    ///
    /// # Errors
    ///
    /// Returns an error when the frames were already drawn with the software driver, or it cannot draw onto the
    /// window.
    ///
    /// The window's swapchain and surface are let go before the software driver's are made, since a window takes one
    /// at a time: on Wayland a second would attach objects of its own to the same surface, which the compositor
    /// takes for a fault of the protocol, and elsewhere Vulkan may refuse it as a window in use.
    pub fn draw_with_software_driver(
        &mut self,
        not_presented: &NotPresented,
        frame_log: Option<&FrameLog>,
    ) -> Result<(), RunError> {
        if self.renderer.card().is_software_driver {
            return Err(RunError::from_platform(format!(
                "the software driver stopped drawing: {}",
                not_presented.reason()
            )));
        }
        eprintln!(
            "notebook: drawing with the software driver from now on: {}",
            not_presented.reason()
        );
        if let Some(frame_log) = frame_log {
            frame_log.happening("drawing with the software driver", &not_presented.reason());
        }
        let size = self.surface.size();
        self.surface = self.renderer.off_screen_surface(size);
        self.renderer.give_up_the_graphics_card();
        let software_driver = self
            .renderer
            .settings()
            .start(CardChoice::SoftwareDriver, None);
        let (renderer, mut surface) = on_software_driver(
            &self.window,
            size,
            frame_log,
            software_driver,
            self.layer_drawing,
        )?;
        if self.frames_readable {
            surface.keep_frames_readable();
        }
        self.renderer = renderer;
        self.surface = surface;
        Ok(())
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
    preparation: RendererPreparation,
    layer_drawing: FrameLayerDrawing,
) -> Result<(GraphicsCardRenderer, GraphicsCardSurface), RunError> {
    let renderer =
        ready_to_draw(preparation, layer_drawing, frame_log).map_err(RunError::from_platform)?;
    let surface = renderer
        .surface_on_window(Arc::clone(window), size)
        .map_err(RunError::from_platform)?;
    Ok((renderer, surface))
}

fn ready_to_draw(
    preparation: RendererPreparation,
    layer_drawing: FrameLayerDrawing,
    frame_log: Option<&FrameLog>,
) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
    let mut renderer = preparation.finish()?;
    renderer.set_layer_group_drawing(layer_drawing.layer_group_drawing);
    renderer.set_band_length(layer_drawing.band_length);
    note_ready(frame_log, &renderer);
    Ok(renderer)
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
    if renderer.names_compiled_programs() {
        frame_log.happening("compiled programs named", "");
    }
}
