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
