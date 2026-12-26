use drawing::FrameSize;
use geometry::whole_pixels_u16;

use crate::vulkan::{Swapchain, SwapchainFailure, SwapchainSettings};
use crate::{Image, NotPresentedInARow};

pub(super) enum SurfaceKind {
    Swapchain {
        swapchain: Box<Swapchain>,
        made_for: SwapchainSettings,
        to_make_again: Option<SwapchainFailure>,
    },
    OffScreen,
}

/// What frames are drawn onto on the graphics card.
///
/// It is a swapchain on a window, which presents each frame there, a swapchain on no window, whose frames nobody sees,
/// or a surface off the screen, which only keeps the frame to be read back.
pub struct GraphicsCardSurface {
    pub(super) kind: SurfaceKind,
    pub(super) size: FrameSize,
    pub(super) readable: bool,
    pub(super) last_frame: Option<Image>,
    pub(super) not_presented_in_a_row: NotPresentedInARow,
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
            SurfaceKind::Swapchain { swapchain, .. } => {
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

pub(super) fn swapchain_settings(size: FrameSize) -> SwapchainSettings {
    SwapchainSettings {
        extent: ash::vk::Extent2D {
            width: u32::from(size.width.max(1)),
            height: u32::from(size.height.max(1)),
        },
    }
}
