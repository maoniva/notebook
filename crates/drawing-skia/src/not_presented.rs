/// How many frames in a row the swapchain or Skia refuse, two seconds at 60 Hz, before drawing again at once stops:
/// the refusal that reaches this count is itself [`NotPresented::RefusedEveryTime`].
pub const FRAMES_REFUSED_BEFORE_GIVING_UP: u32 = 120;

/// How many frames in a row may find the swapchain out of date or its surface lost before drawing again stops.
///
/// It is ten seconds at 60 Hz, longer than a resize takes, and the frame that reaches it is itself
/// [`NotPresented::RefusedEveryTime`].
pub const FRAMES_MADE_AGAIN_BEFORE_GIVING_UP: u32 = 600;

/// How many frames in a row were not presented since the last that was, of two kinds counted apart.
///
/// The kinds are frames refused, and frames with the swapchain out of date or its surface lost, which is made again
/// for the next frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NotPresentedInARow {
    /// Frames the swapchain or Skia refused.
    pub refused: u32,
    /// Frames with the swapchain out of date or its surface lost.
    pub made_again: u32,
}

impl NotPresentedInARow {
    /// None of either kind, as after a frame presented.
    pub const NONE: Self = Self {
        refused: 0,
        made_again: 0,
    };
}

/// Why the swapchain gave no image to draw into, or did not present one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwapchainStatus {
    /// The window changed, as when its size did, and the swapchain is made again for it.
    OutOfDate,
    /// The window's surface was lost, and is made again with the swapchain.
    SurfaceLost,
    /// Vulkan failed otherwise, with the result named.
    Failed(String),
}

impl SwapchainStatus {
    /// The status, as the frame log writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::OutOfDate => "OutOfDate",
            Self::SurfaceLost => "SurfaceLost",
            Self::Failed(result) => result,
        }
    }
}

/// Why a frame did not reach the window, which keeps the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The swapchain gave no image to draw into, or did not present it, as the status says; it is made again for the
    /// next frame.
    NoSwapchainImage(SwapchainStatus),
    /// Skia or Vulkan refused the frame.
    Refused(String),
    /// The window has no area, as when it is minimised, so nothing is drawn until it has one again.
    WindowHasNoArea,
    /// The graphics card was lost, as when its driver was reset, for the reason named: this renderer draws nothing
    /// more, and the host draws with another.
    DeviceLost(String),
    /// The last [`FRAMES_REFUSED_BEFORE_GIVING_UP`] frames were each refused, or the last
    /// [`FRAMES_MADE_AGAIN_BEFORE_GIVING_UP`] each found the swapchain out of date or its surface lost, as the words
    /// say with how many: drawing again at once is not worth it, and the host draws with another renderer.
    RefusedEveryTime(String),
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoSwapchainImage(status) => {
                format!("reason=no_swapchain_image status={}", status.name())
            }
            Self::Refused(why) => format!("reason=refused {why}"),
            Self::WindowHasNoArea => "reason=window_has_no_area".to_owned(),
            Self::DeviceLost(why) => format!("reason=device_lost {why}"),
            Self::RefusedEveryTime(why) => format!("reason=refused_every_time {why}"),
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

    /// How many frames were not presented in a row with this one, when `before` were before it: one more made again
    /// for a swapchain out of date, as while the window is resized, or a lost surface; one more refused for any other
    /// failure worth drawing again at once; and none of either once the window has no area, which waits for a resize.
    #[must_use]
    pub const fn in_a_row_after(&self, before: NotPresentedInARow) -> NotPresentedInARow {
        match self {
            Self::WindowHasNoArea => NotPresentedInARow::NONE,
            Self::NoSwapchainImage(SwapchainStatus::OutOfDate | SwapchainStatus::SurfaceLost) => {
                NotPresentedInARow {
                    made_again: before.made_again.saturating_add(1),
                    ..before
                }
            }
            Self::NoSwapchainImage(SwapchainStatus::Failed(_))
            | Self::Refused(_)
            | Self::DeviceLost(_)
            | Self::RefusedEveryTime(_) => NotPresentedInARow {
                refused: before.refused.saturating_add(1),
                ..before
            },
        }
    }

    /// The failure, counted as `in_a_row` says: for a failure worth drawing again at once,
    /// [`Self::RefusedEveryTime`] once [`FRAMES_REFUSED_BEFORE_GIVING_UP`] were refused in a row or
    /// [`FRAMES_MADE_AGAIN_BEFORE_GIVING_UP`] made again, and itself otherwise.
    #[must_use]
    pub fn counted(self, in_a_row: NotPresentedInARow) -> Self {
        if !self.is_worth_drawing_again_at_once() {
            return self;
        }
        if in_a_row.refused >= FRAMES_REFUSED_BEFORE_GIVING_UP {
            Self::RefusedEveryTime(format!(
                "frames={FRAMES_REFUSED_BEFORE_GIVING_UP} {}",
                self.reason()
            ))
        } else if in_a_row.made_again >= FRAMES_MADE_AGAIN_BEFORE_GIVING_UP {
            Self::RefusedEveryTime(format!(
                "frames={FRAMES_MADE_AGAIN_BEFORE_GIVING_UP} {}",
                self.reason()
            ))
        } else {
            self
        }
    }
}
