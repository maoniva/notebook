use drawing_skia::NotPresented;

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
    let refused = || {
        NotPresented::Refused("Vulkan made no swapchain: ERROR_INITIALIZATION_FAILED".to_owned())
    };

    let at_119 = refused().counted(119);
    let at_120 = refused().counted(120);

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
    let no_area = NotPresented::WindowHasNoArea.counted(500);

    assert_eq!(
        (
            no_area.is_worth_drawing_again_at_once(),
            no_area.needs_another_renderer()
        ),
        (false, false)
    );
}

#[test]
fn a_swapchain_out_of_date_or_a_lost_surface_leaves_the_refusals_in_a_row_as_they_were() {
    let out_of_date = NotPresented::NoSwapchainImage("OutOfDate".to_owned());
    let surface_lost = NotPresented::NoSwapchainImage("SurfaceLost".to_owned());

    assert_eq!(
        (
            out_of_date.refused_in_a_row_after(119),
            surface_lost.refused_in_a_row_after(119)
        ),
        (119, 119)
    );
}

#[test]
fn a_refusal_adds_one_to_the_refusals_in_a_row_and_a_window_with_no_area_starts_them_again() {
    let refused =
        NotPresented::Refused("Vulkan made no swapchain: ERROR_INITIALIZATION_FAILED".to_owned());
    let no_image = NotPresented::NoSwapchainImage("ERROR_UNKNOWN".to_owned());

    assert_eq!(
        (
            refused.refused_in_a_row_after(7),
            no_image.refused_in_a_row_after(7),
            NotPresented::WindowHasNoArea.refused_in_a_row_after(7)
        ),
        (8, 8, 0)
    );
}
