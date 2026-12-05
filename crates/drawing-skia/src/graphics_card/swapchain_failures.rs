use crate::vulkan::{NotMadeAgain, Swapchain, SwapchainFailure, SwapchainSettings};
use crate::{NotPresented, SwapchainStatus};

pub(super) fn make_again(
    swapchain: &mut Swapchain,
    failure: SwapchainFailure,
    settings: SwapchainSettings,
    to_make_again: &mut Option<SwapchainFailure>,
) -> Result<(), NotPresented> {
    swapchain
        .make_again_after(failure, settings)
        .map_err(|not_made| match not_made {
            NotMadeAgain::WindowHasNoArea => {
                *to_make_again = Some(SwapchainFailure::OutOfDate);
                NotPresented::WindowHasNoArea
            }
            NotMadeAgain::Refused { failure, reason } => {
                *to_make_again = Some(failure);
                if failure == SwapchainFailure::DeviceLost {
                    NotPresented::DeviceLost(reason)
                } else {
                    NotPresented::Refused(reason)
                }
            }
        })
}

pub(super) fn not_presented_after(failure: SwapchainFailure) -> NotPresented {
    match failure {
        SwapchainFailure::DeviceLost => NotPresented::DeviceLost(failure.name()),
        SwapchainFailure::OutOfDate => NotPresented::NoSwapchainImage(SwapchainStatus::OutOfDate),
        SwapchainFailure::SurfaceLost => {
            NotPresented::NoSwapchainImage(SwapchainStatus::SurfaceLost)
        }
        SwapchainFailure::Failed(_) => {
            NotPresented::NoSwapchainImage(SwapchainStatus::Failed(failure.name()))
        }
    }
}
