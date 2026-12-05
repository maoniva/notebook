use drawing_skia::{NotPresented, NotPresentedInARow, SwapchainStatus};

const fn refused(refused: u32) -> NotPresentedInARow {
    NotPresentedInARow {
        refused,
        made_again: 0,
    }
}

#[test]
fn a_lost_graphics_card_is_not_drawn_again_at_once_but_with_another_renderer() {
    let lost =
        NotPresented::DeviceLost("the graphics card did not finish: ERROR_DEVICE_LOST".to_owned());

    assert_eq!(
        (
            lost.is_worth_drawing_again_at_once(),
            lost.needs_another_renderer(),
            lost.reason()
        ),
        (
            false,
            true,
            "reason=device_lost the graphics card did not finish: ERROR_DEVICE_LOST".to_owned()
        )
    );
}

#[test]
fn a_refusal_is_drawn_again_at_once_until_the_120th_in_a_row() {
    let refused_frame = || {
        NotPresented::Refused("Vulkan made no swapchain: ERROR_INITIALIZATION_FAILED".to_owned())
    };

    let at_119 = refused_frame().counted(refused(119));
    let at_120 = refused_frame().counted(refused(120));

    assert_eq!(
        (
            at_119.is_worth_drawing_again_at_once(),
            at_120.is_worth_drawing_again_at_once(),
            at_120.needs_another_renderer(),
            at_120.reason()
        ),
        (
            true,
            false,
            true,
            "reason=refused_every_time frames=120 reason=refused Vulkan made no swapchain: \
             ERROR_INITIALIZATION_FAILED"
                .to_owned()
        )
    );
}

#[test]
fn a_window_with_no_area_waits_for_a_resize_however_long_it_lasts() {
    let no_area = NotPresented::WindowHasNoArea.counted(refused(500));

    assert_eq!(
        (
            no_area.is_worth_drawing_again_at_once(),
            no_area.needs_another_renderer()
        ),
        (false, false)
    );
}

#[test]
fn a_swapchain_out_of_date_or_a_lost_surface_counts_apart_from_the_refusals() {
    let out_of_date = NotPresented::NoSwapchainImage(SwapchainStatus::OutOfDate);
    let surface_lost = NotPresented::NoSwapchainImage(SwapchainStatus::SurfaceLost);
    let before = NotPresentedInARow {
        refused: 119,
        made_again: 7,
    };

    assert_eq!(
        (
            out_of_date.in_a_row_after(before),
            surface_lost.in_a_row_after(before)
        ),
        (
            NotPresentedInARow {
                refused: 119,
                made_again: 8
            },
            NotPresentedInARow {
                refused: 119,
                made_again: 8
            }
        )
    );
}

#[test]
fn a_refusal_adds_one_to_the_refusals_in_a_row_and_a_window_with_no_area_starts_both_counts_again()
{
    let refused_frame =
        NotPresented::Refused("Vulkan made no swapchain: ERROR_INITIALIZATION_FAILED".to_owned());
    let no_image =
        NotPresented::NoSwapchainImage(SwapchainStatus::Failed("ERROR_UNKNOWN".to_owned()));
    let before = NotPresentedInARow {
        refused: 7,
        made_again: 3,
    };

    assert_eq!(
        (
            refused_frame.in_a_row_after(before),
            no_image.in_a_row_after(before),
            NotPresented::WindowHasNoArea.in_a_row_after(before)
        ),
        (
            NotPresentedInARow {
                refused: 8,
                made_again: 3
            },
            NotPresentedInARow {
                refused: 8,
                made_again: 3
            },
            NotPresentedInARow {
                refused: 0,
                made_again: 0
            }
        )
    );
}

#[test]
fn a_swapchain_made_again_on_every_frame_is_drawn_again_at_once_until_the_600th_in_a_row() {
    let out_of_date = || NotPresented::NoSwapchainImage(SwapchainStatus::OutOfDate);
    let made_again = |made_again| NotPresentedInARow {
        refused: 0,
        made_again,
    };

    let at_599 = out_of_date().counted(made_again(599));
    let at_600 = out_of_date().counted(made_again(600));

    assert_eq!(
        (
            at_599.is_worth_drawing_again_at_once(),
            at_600.is_worth_drawing_again_at_once(),
            at_600.needs_another_renderer(),
            at_600.reason()
        ),
        (
            true,
            false,
            true,
            "reason=refused_every_time frames=600 reason=no_swapchain_image status=OutOfDate"
                .to_owned()
        )
    );
}
