mod swapchain_failures;

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize};
use geometry::{Scale, whole_pixels_u16};
use skia_safe::gpu::{self, Budgeted, SurfaceOrigin};
use skia_safe::{Color, Surface};

use crate::display_list_drawing::draw_display_list;
use crate::typefaces::Typefaces;
use crate::vulkan::{
    AcquiredImage, GaneshContext, Swapchain, SwapchainFailure, SwapchainSettings, VulkanDevice,
    flush_for_presenting, graphics_card_context, surface_of_swapchain_image,
};
use crate::warm_up::CompiledProgram;
use crate::{Image, ImageSize};
use swapchain_failures::{make_again, not_presented_after};

pub use crate::not_presented::{
    FRAMES_MADE_AGAIN_BEFORE_GIVING_UP, FRAMES_REFUSED_BEFORE_GIVING_UP, NotPresented,
    NotPresentedInARow, SwapchainStatus,
};

pub use crate::vulkan::{Card, CardChoice, WindowHandles};

/// Why the graphics card cannot draw: Vulkan offers no device of the choice, or refused a device, a surface or a
/// swapchain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsCardUnavailable {
    /// What failed.
    pub reason: String,
}

impl std::fmt::Display for GraphicsCardUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the graphics card cannot draw: {}", self.reason)
    }
}

impl std::error::Error for GraphicsCardUnavailable {}

const fn unavailable(reason: String) -> GraphicsCardUnavailable {
    GraphicsCardUnavailable { reason }
}

/// How long making the graphics card ready took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Loading Vulkan and making the instance and the device, on a thread of their own.
    pub device: Duration,
    /// Making Skia's context on the device, which compiles no pipeline yet.
    pub context: Duration,
}

/// The graphics card being made ready on a thread of its own: Vulkan's instance and device, which Skia's context is
/// made on once [`RendererPreparation::finish`] is called.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<(VulkanDevice, Duration), String>>,
    pipeline_folder: Option<PathBuf>,
    names_programs: bool,
}

impl RendererPreparation {
    /// Starts making the device that `choice` picks ready. Pipelines are kept between launches in `pipeline_folder`
    /// when it is given: read from it when Skia would compile them, and written to it as Skia compiles them and
    /// with [`GraphicsCardRenderer::keep_pipelines`].
    #[must_use]
    pub fn start(choice: CardChoice, pipeline_folder: Option<PathBuf>) -> Self {
        Self {
            thread: std::thread::spawn(move || {
                let started = Instant::now();
                VulkanDevice::new(choice).map(|device| (device, started.elapsed()))
            }),
            pipeline_folder,
            names_programs: false,
        }
    }

    /// The same preparation, whose renderer names each program Skia compiles
    /// ([`GraphicsCardRenderer::take_compiled_programs`]) even where it keeps no pipelines, for a check of what a
    /// warm-up leaves to compile. It costs a description of each program, so a program that ships does not ask it.
    #[must_use]
    pub const fn naming_compiled_programs(mut self) -> Self {
        self.names_programs = true;
        self
    }

    /// Waits for the device, and makes Skia's context on it.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Vulkan offers no device of the choice, or Vulkan or Skia refused it.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        let (device, device_time) = self
            .thread
            .join()
            .unwrap_or_else(|_| Err("making the graphics card ready panicked".to_owned()))
            .map_err(unavailable)?;
        let started = Instant::now();
        let context = graphics_card_context(&device, self.pipeline_folder, self.names_programs)
            .map_err(unavailable)?;
        Ok(GraphicsCardRenderer {
            context,
            typefaces: Typefaces::default(),
            preparation_times: PreparationTimes {
                device: device_time,
                context: started.elapsed(),
            },
            device: Arc::new(device),
        })
    }
}

/// Draws display lists with Skia's Ganesh engine on Vulkan, onto a swapchain of our own on a window or onto a surface
/// off the screen, on a graphics card or on the software driver with the same code.
///
/// Each frame is drawn at the surface's size, and on a window presented when drawn.
pub struct GraphicsCardRenderer {
    context: GaneshContext,
    typefaces: Typefaces,
    preparation_times: PreparationTimes,
    device: Arc<VulkanDevice>,
}

impl std::fmt::Debug for GraphicsCardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardRenderer")
            .field("card", self.device.card())
            .finish_non_exhaustive()
    }
}

impl GraphicsCardRenderer {
    /// The device frames are drawn with.
    #[must_use]
    pub fn card(&self) -> &Card {
        self.device.card()
    }

    /// Writes Vulkan's pipeline cache to the folder pipelines are kept in, when one was given and Skia has compiled
    /// a pipeline since it was last written, which costs nothing otherwise. Skia writes the shaders it compiles as it
    /// compiles them.
    pub fn keep_pipelines(&mut self) {
        self.context.keep_pipelines();
    }

    /// Why each pipeline Skia compiled since the last call could not be written to the folder pipelines are kept in,
    /// where nothing of it is left: one line for each, for the frame log.
    #[must_use]
    pub fn take_pipelines_not_kept(&self) -> Vec<String> {
        self.context.take_pipelines_not_kept()
    }

    /// How many kept pipelines were read from the folder they are kept in, in place of compiling them.
    #[must_use]
    pub fn kept_pipelines_read(&self) -> usize {
        self.context.kept_pipelines_read()
    }

    /// Whether [`Self::take_compiled_programs`] names the programs Ganesh compiles: when pipelines are kept or the
    /// preparation asked it to name them ([`RendererPreparation::naming_compiled_programs`]), on x86-64.
    #[must_use]
    pub const fn names_compiled_programs(&self) -> bool {
        self.context.names_programs()
    }

    /// The programs Ganesh compiled since this was last asked, each named by its parts, for a check that a warm-up
    /// left none for a later frame to compile, while [`Self::names_compiled_programs`], and none otherwise.
    #[must_use]
    pub fn take_compiled_programs(&self) -> Vec<CompiledProgram> {
        crate::warm_up::compiled_programs(self.context.take_compiled_programs())
    }

    /// How long making the graphics card ready took.
    #[must_use]
    pub const fn preparation_times(&self) -> PreparationTimes {
        self.preparation_times
    }

    /// A swapchain on `window` whose images are `size` device pixels, or the window's own size where its window
    /// system sets it. The surface keeps the window alive. It presents without waiting for the screen's refresh
    /// where the window takes that without tearing (`MAILBOX`), since the window system paces the frames it asks
    /// for, and waits for the refresh otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Vulkan cannot make a surface of the window, the device cannot present
    /// to it, as a graphics card cannot on an X server with no way to share its memory with the card, or the window
    /// takes none of the formats Skia draws.
    pub fn surface_on_window(
        &self,
        window: impl WindowHandles + 'static,
        size: FrameSize,
    ) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
        let settings = swapchain_settings(size);
        let swapchain = Swapchain::new(Arc::clone(&self.device), Box::new(window), settings)
            .map(Box::new)
            .map_err(unavailable)?;
        Ok(GraphicsCardSurface {
            kind: SurfaceKind::Window {
                swapchain,
                made_for: settings,
                to_make_again: None,
            },
            size,
            readable: false,
            last_frame: None,
            not_presented_in_a_row: NotPresentedInARow::NONE,
        })
    }

    /// A surface off the screen of `size` device pixels, whose frames are kept to be read back with
    /// [`GraphicsCardSurface::last_frame`], for a check of the pixels the graphics card draws.
    #[must_use]
    pub const fn off_screen_surface(&self, size: FrameSize) -> GraphicsCardSurface {
        GraphicsCardSurface {
            kind: SurfaceKind::OffScreen,
            size,
            readable: true,
            last_frame: None,
            not_presented_in_a_row: NotPresentedInARow::NONE,
        }
    }

    fn draw_onto(&mut self, skia_surface: &mut Surface, display_list: &DisplayList, scale: Scale) {
        let canvas = skia_surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        draw_display_list(canvas, &mut self.typefaces, display_list, scale);
    }

    fn draw_off_screen(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Result<Image, NotPresented> {
        let mut skia_surface = gpu::surfaces::render_target(
            self.context.context(),
            Budgeted::Yes,
            &ImageSize::from(size).skia_info_of_premultiplied_rgba(),
            None,
            SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
        .ok_or_else(|| NotPresented::Refused("Skia made no surface off the screen".to_owned()))?;
        self.draw_onto(&mut skia_surface, display_list, scale);
        read_back(&mut skia_surface, size)
    }

    fn draw_on_window(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        surface: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        let settings = swapchain_settings(surface.size);
        let SurfaceKind::Window {
            swapchain,
            made_for,
            to_make_again,
        } = &mut surface.kind
        else {
            return Ok(());
        };
        let failure = to_make_again
            .take()
            .or_else(|| (*made_for != settings).then_some(SwapchainFailure::OutOfDate));
        if let Some(failure) = failure {
            make_again(swapchain, failure, settings, to_make_again)?;
            *made_for = settings;
        }
        let acquired = match swapchain.acquire() {
            Ok(acquired) => acquired,
            Err(failure) => {
                make_again(swapchain, failure, settings, to_make_again)?;
                swapchain.acquire().map_err(|failure| {
                    *to_make_again = Some(failure);
                    not_presented_after(failure)
                })?
            }
        };
        let drawn = surface_of_swapchain_image(self.context.context(), &acquired)
            .ok_or_else(|| {
                NotPresented::Refused("Skia cannot draw into the swapchain's images".to_owned())
            })
            .and_then(|mut skia_surface| {
                self.draw_onto(&mut skia_surface, display_list, scale);
                self.finish_swapchain_frame(&mut skia_surface, &acquired, surface.readable)
            });
        match drawn {
            Ok(Some(frame)) => surface.last_frame = Some(frame),
            Ok(None) => {}
            Err(not_drawn) => {
                if self.context.context().abandoned() {
                    *to_make_again = Some(SwapchainFailure::DeviceLost);
                    return Err(NotPresented::DeviceLost(format!(
                        "Skia's context is abandoned: {}",
                        not_drawn.reason()
                    )));
                }
                *to_make_again = Some(SwapchainFailure::OutOfDate);
                return Err(not_drawn);
            }
        }
        match swapchain.present(acquired) {
            Ok(make_again) => {
                *to_make_again = make_again.then_some(SwapchainFailure::OutOfDate);
                Ok(())
            }
            Err(failure) => {
                *to_make_again = Some(failure);
                Err(not_presented_after(failure))
            }
        }
    }

    fn finish_swapchain_frame(
        &mut self,
        skia_surface: &mut Surface,
        acquired: &AcquiredImage,
        readable: bool,
    ) -> Result<Option<Image>, NotPresented> {
        let frame_size = FrameSize {
            width: whole_pixels_u16(acquired.extent.width),
            height: whole_pixels_u16(acquired.extent.height),
        };
        let frame = if readable {
            Some(read_back(skia_surface, frame_size)?)
        } else {
            None
        };
        flush_for_presenting(
            self.context.context(),
            skia_surface,
            self.device.queue_family(),
        )
        .map_err(NotPresented::Refused)?;
        Ok(frame)
    }
}

impl FrameRenderer for GraphicsCardRenderer {
    type Target = GraphicsCardSurface;
    type NotDrawn = NotPresented;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        if matches!(target.kind, SurfaceKind::OffScreen) {
            target.last_frame = Some(self.draw_off_screen(display_list, scale, target.size)?);
            return Ok(());
        }
        match self.draw_on_window(display_list, scale, target) {
            Ok(()) => {
                target.not_presented_in_a_row = NotPresentedInARow::NONE;
                Ok(())
            }
            Err(not_presented) => {
                target.not_presented_in_a_row =
                    not_presented.in_a_row_after(target.not_presented_in_a_row);
                Err(not_presented.counted(target.not_presented_in_a_row))
            }
        }
    }

    fn warm_up(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        let format = match &target.kind {
            SurfaceKind::Window { swapchain, .. } => swapchain.format(),
            SurfaceKind::OffScreen => ash::vk::Format::R8G8B8A8_UNORM,
        };
        crate::warm_up::warm_up_like_swapchain(
            self.context.context(),
            &mut self.typefaces,
            &crate::warm_up::SwapchainFrame {
                display_list,
                scale,
                format,
                size: target.size(),
            },
        )
        .map_err(NotPresented::Refused)
    }
}

enum SurfaceKind {
    Window {
        swapchain: Box<Swapchain>,
        made_for: SwapchainSettings,
        to_make_again: Option<SwapchainFailure>,
    },
    OffScreen,
}

/// What frames are drawn onto on the graphics card: a swapchain on a window, which presents each frame there, or a
/// surface off the screen, which only keeps it to be read back.
pub struct GraphicsCardSurface {
    kind: SurfaceKind,
    size: FrameSize,
    readable: bool,
    last_frame: Option<Image>,
    not_presented_in_a_row: NotPresentedInARow,
}

impl std::fmt::Debug for GraphicsCardSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardSurface")
            .field("size", &self.size)
            .field("readable", &self.readable)
            .finish_non_exhaustive()
    }
}

impl GraphicsCardSurface {
    /// The size the next frame is drawn at, in device pixels, or on a window whose window system sets its size, the
    /// size the swapchain's images were last made at.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        match &self.kind {
            SurfaceKind::Window { swapchain, .. } => {
                let extent = swapchain.extent();
                FrameSize {
                    width: whole_pixels_u16(extent.width),
                    height: whole_pixels_u16(extent.height),
                }
            }
            SurfaceKind::OffScreen => self.size,
        }
    }

    /// Draws the next frames at `size`, in device pixels.
    pub fn set_size(&mut self, size: FrameSize) {
        self.size = FrameSize {
            width: size.width.max(1),
            height: size.height.max(1),
        };
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`]: for a driven window, which saves
    /// the frames it presents. Each frame then costs reading it back from the graphics card.
    pub const fn keep_frames_readable(&mut self) {
        self.readable = true;
    }

    /// The pixels of the last frame drawn, read back from the graphics card, once frames are kept readable.
    #[must_use]
    pub fn last_frame(&self) -> Option<Image> {
        self.last_frame.clone()
    }
}

fn swapchain_settings(size: FrameSize) -> SwapchainSettings {
    SwapchainSettings {
        extent: ash::vk::Extent2D {
            width: u32::from(size.width.max(1)),
            height: u32::from(size.height.max(1)),
        },
    }
}

fn read_back(skia_surface: &mut Surface, size: FrameSize) -> Result<Image, NotPresented> {
    Image::read_back_through_engine(ImageSize::from(size), |info, pixels, row_bytes| {
        skia_surface.read_pixels(info, pixels, row_bytes, (0, 0))
    })
    .ok_or_else(|| {
        NotPresented::Refused(
            "Skia could not read the frame back from the graphics card".to_owned(),
        )
    })
}
