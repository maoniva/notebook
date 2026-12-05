use ash::vk;

/// Why the swapchain gave no image, or did not present one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapchainFailure {
    /// The window changed, and the swapchain must be made again for it.
    OutOfDate,
    /// The window's surface was lost, and must be made again with the swapchain.
    SurfaceLost,
    /// The graphics card was lost, as when its driver was reset, and nothing more can be drawn on this device.
    DeviceLost,
    /// Vulkan failed otherwise.
    Failed(vk::Result),
}

impl SwapchainFailure {
    pub(super) const fn of(result: vk::Result) -> Self {
        match result {
            vk::Result::ERROR_OUT_OF_DATE_KHR | vk::Result::SUBOPTIMAL_KHR => Self::OutOfDate,
            vk::Result::ERROR_SURFACE_LOST_KHR => Self::SurfaceLost,
            vk::Result::ERROR_DEVICE_LOST => Self::DeviceLost,
            other => Self::Failed(other),
        }
    }

    /// The failure, as the frame log writes it.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::OutOfDate => "OutOfDate".to_owned(),
            Self::SurfaceLost => "SurfaceLost".to_owned(),
            Self::DeviceLost => "DeviceLost".to_owned(),
            Self::Failed(result) => format!("{result:?}"),
        }
    }
}

/// Why the swapchain was not made again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMadeAgain {
    /// The window has no area, as when it is minimised, so there is nothing to present until it has one.
    WindowHasNoArea,
    /// Vulkan or the window refused, for `reason`; `failure` is what the next frame makes the swapchain again after,
    /// [`SwapchainFailure::SurfaceLost`] when the surface was lost meanwhile, or
    /// [`SwapchainFailure::DeviceLost`] when the device was, after which nothing is made again.
    Refused {
        /// What to make the swapchain again after.
        failure: SwapchainFailure,
        /// What was refused, for the frame log.
        reason: String,
    },
}

impl NotMadeAgain {
    pub(super) const fn refused(reason: String) -> Self {
        Self::Refused {
            failure: SwapchainFailure::OutOfDate,
            reason,
        }
    }

    pub(super) fn of_vulkan(result: vk::Result, what: &str) -> Self {
        Self::Refused {
            failure: match SwapchainFailure::of(result) {
                lost @ (SwapchainFailure::SurfaceLost | SwapchainFailure::DeviceLost) => lost,
                SwapchainFailure::OutOfDate | SwapchainFailure::Failed(_) => {
                    SwapchainFailure::OutOfDate
                }
            },
            reason: format!("{what}: {result}"),
        }
    }

    /// What was not made, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::WindowHasNoArea => "the window has no area".to_owned(),
            Self::Refused { reason, .. } => reason.clone(),
        }
    }
}
