/// How many frames in a row the swapchain or Skia may refuse, two seconds at 60 Hz, before drawing again at once
/// stops: the frame after is [`NotPresented::RefusedEveryTime`].
pub const FRAMES_REFUSED_BEFORE_GIVING_UP: u32 = 120;

/// Why a frame did not reach the window, which keeps the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The swapchain gave no image to draw into, for the reason named, such as `OutOfDate` when the window changed
    /// size; it is made again for the next frame.
    NoSwapchainImage(String),
    /// Skia or Vulkan refused the frame.
    Refused(String),
    /// The window has no area, as when it is minimised, so nothing is drawn until it has one again.
    WindowHasNoArea,
    /// The graphics card was lost, as when its driver was reset, for the reason named: this renderer draws nothing
    /// more, and the host draws with another.
    DeviceLost(String),
    /// The last [`FRAMES_REFUSED_BEFORE_GIVING_UP`] frames were each refused, the last for the reason named: drawing
    /// again at once is not worth it, and the host draws with another renderer.
    RefusedEveryTime(String),
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoSwapchainImage(status) => {
                format!("reason=no_swapchain_image status={status}")
            }
            Self::Refused(why) => format!("reason=refused {why}"),
            Self::WindowHasNoArea => "reason=window_has_no_area".to_owned(),
            Self::DeviceLost(why) => format!("reason=device_lost {why}"),
            Self::RefusedEveryTime(why) => {
                format!("reason=refused_every_time frames={FRAMES_REFUSED_BEFORE_GIVING_UP} {why}")
            }
        }
    }

    /// Whether the frame should be drawn again at once with the same renderer: after a swapchain image that was not
    /// given or a refusal, but not while the window has no area, which it gets back with a resize that asks for a
    /// frame of its own, nor once [`Self::needs_another_renderer`].
    #[must_use]
    pub const fn is_worth_drawing_again_at_once(&self) -> bool {
        matches!(self, Self::NoSwapchainImage(_) | Self::Refused(_))
    }

    /// Whether this renderer will draw nothing more: the graphics card was lost, or refused frame after frame.
    #[must_use]
    pub const fn needs_another_renderer(&self) -> bool {
        matches!(self, Self::DeviceLost(_) | Self::RefusedEveryTime(_))
    }

    /// The failure, as the `refused_in_a_row`th frame refused in a row: [`Self::RefusedEveryTime`] from the
    /// [`FRAMES_REFUSED_BEFORE_GIVING_UP`]th on, for a failure worth drawing again at once, and itself otherwise.
    #[must_use]
    pub fn counted(self, refused_in_a_row: u32) -> Self {
        if self.is_worth_drawing_again_at_once()
            && refused_in_a_row >= FRAMES_REFUSED_BEFORE_GIVING_UP
        {
            Self::RefusedEveryTime(self.reason())
        } else {
            self
        }
    }
}
