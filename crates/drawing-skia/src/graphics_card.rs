mod preparation;
mod swapchain_failures;

use std::sync::Arc;

use drawing::{DisplayList, FrameRenderer, FrameSize, KeptImageCounts, KeptImagesToLetGo};
use geometry::{Scale, whole_pixels_u16};
use skia_safe::gpu::{self, Budgeted, PurgeResourceOptions, SurfaceOrigin};
use skia_safe::{Color, Surface};

use crate::frame_drawing::FrameDrawing;
use crate::vulkan::{
    AcquiredImage, GaneshContext, PresentedOn, ProgramsBuiltFromMemory, ProgramsInMemory,
    Swapchain, SwapchainFailure, SwapchainSettings, VulkanDevice, flush_for_presenting,
    surface_of_swapchain_image,
};
use crate::warm_up::CompiledProgram;
use crate::{Image, ImageSize, LayerGroupDrawing};
use swapchain_failures::{make_again, not_presented_after};

pub use preparation::{PreparationTimes, RendererPreparation, RendererSettings};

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

/// Draws display lists with Skia's Ganesh engine on Vulkan, onto a swapchain of our own on a window or onto a surface
/// off the screen, on a graphics card or on the software driver with the same code.
///
/// Each frame is drawn at the surface's size, and on a window presented when drawn.
pub struct GraphicsCardRenderer {
    frame_drawing: FrameDrawing,
    context: GaneshContext,
    preparation_times: PreparationTimes,
    device: Arc<VulkanDevice>,
    settings: RendererSettings,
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

    /// Draws the frames from now on straight through or from kept images. Until it is called they are drawn straight
    /// through. What is kept stays kept either way.
    pub const fn set_layer_group_drawing(&mut self, layer_group_drawing: LayerGroupDrawing) {
        self.frame_drawing
            .set_layer_group_drawing(layer_group_drawing);
    }

    /// What the last frame did with its kept images, over all its stretches, and the bytes kept now, for the frame log,
    /// or none while frames are drawn straight through.
    #[must_use]
    pub fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        self.frame_drawing.kept_image_counts()
    }

    /// Lets go of every kept image and gives up Skia's context with all it holds on the graphics card, for a host that
    /// draws with another renderer from now on. Each frame drawn after it is [`NotPresented::DeviceLost`].
    pub fn give_up_the_graphics_card(&mut self) {
        self.let_go_of_all_kept_images();
        self.context.context().release_resources_and_abandon();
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
    pub fn names_compiled_programs(&self) -> bool {
        self.context.names_programs()
    }

    /// The programs Ganesh compiled since this was last asked, each named by its parts, for a check that a warm-up
    /// left none for a later frame to compile, while [`Self::names_compiled_programs`], and none otherwise.
    #[must_use]
    pub fn take_compiled_programs(&self) -> Vec<CompiledProgram> {
        crate::warm_up::compiled_programs(self.context.take_compiled_programs())
    }

    /// The programs kept in memory for the session, while the preparation asked to keep them
    /// ([`RendererPreparation::for_warm_up`]), and none otherwise.
    #[must_use]
    pub fn programs_in_memory(&self) -> ProgramsInMemory {
        self.context.programs_in_memory()
    }

    /// The programs built from memory since this was last asked, with how many are kept and their bytes, for the
    /// frame log, when any were built or kept since, and none otherwise or when they are not kept in memory.
    #[must_use]
    pub fn take_programs_built_from_memory(&self) -> Option<ProgramsBuiltFromMemory> {
        self.context.take_programs_built_from_memory()
    }

    /// What the renderer was prepared with besides its device and its pipeline folder, to prepare another alike.
    #[must_use]
    pub const fn settings(&self) -> RendererSettings {
        self.settings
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
        self.surface_presented_on(PresentedOn::Window(Box::new(window)), size)
    }

    fn surface_presented_on(
        &self,
        presented_on: PresentedOn,
        size: FrameSize,
    ) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
        let settings = swapchain_settings(size);
        let swapchain = Swapchain::new(Arc::clone(&self.device), presented_on, settings)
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

    /// A swapchain that presents to no window, where Vulkan offers one (`VK_EXT_headless_surface`), whose images are
    /// `size` device pixels: for a check of what a renderer keeps as a swapchain is made again, with no screen.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Vulkan offers no such surface or the device cannot present to it.
    pub fn surface_on_no_window(
        &self,
        size: FrameSize,
    ) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
        self.surface_presented_on(PresentedOn::NoWindow, size)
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
        self.frame_drawing.draw(canvas, display_list, scale);
    }

    fn let_go_of_all_kept_images(&mut self) {
        self.frame_drawing
            .let_go_of_kept_images(KeptImagesToLetGo::All);
    }

    fn not_drawn(&mut self, not_drawn: NotPresented) -> NotPresented {
        self.let_go_of_all_kept_images();
        if self.context.context().abandoned() {
            NotPresented::DeviceLost(format!(
                "Skia's context is abandoned: {}",
                not_drawn.reason()
            ))
        } else {
            not_drawn
        }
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
                let not_drawn = self.not_drawn(not_drawn);
                *to_make_again = Some(match not_drawn {
                    NotPresented::DeviceLost(_) => SwapchainFailure::DeviceLost,
                    _ => SwapchainFailure::OutOfDate,
                });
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
            let drawn = self.draw_off_screen(display_list, scale, target.size);
            target.last_frame = Some(drawn.map_err(|not_drawn| self.not_drawn(not_drawn))?);
            return Ok(());
        }
        match self.draw_on_window(display_list, scale, target) {
            Ok(()) => {
                target.not_presented_in_a_row = NotPresentedInARow::NONE;
                Ok(())
            }
            Err(not_presented) => {
                if matches!(not_presented, NotPresented::DeviceLost(_)) {
                    self.let_go_of_all_kept_images();
                }
                target.not_presented_in_a_row =
                    not_presented.in_a_row_after(target.not_presented_in_a_row);
                Err(not_presented.counted(target.not_presented_in_a_row))
            }
        }
    }

    fn start_frame_in_stretches(&mut self, stretches: usize) {
        self.frame_drawing.start_frame_in_stretches(stretches);
    }

    fn let_go_of_kept_images(&mut self, which: KeptImagesToLetGo) {
        self.frame_drawing.let_go_of_kept_images(which);
        self.context
            .context()
            .purge_unlocked_resources(PurgeResourceOptions::ScratchResourcesOnly);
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
            &mut self.frame_drawing,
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
