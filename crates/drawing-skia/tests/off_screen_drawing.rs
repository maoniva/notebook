use drawing::FrameRenderer;
use drawing_skia::{
    Image, ImageSize, OffScreenDrawing, ProcessorRenderer, WARM_UP_FRAME_SIZE, warm_up_frame,
};
use geometry::Scale;
use stored_images::{DrawnOn, compare_pixels};

use crate::warm_up_frame::fonts;

#[cfg(any(feature = "vulkan", feature = "metal"))]
const ENGINE: &str = "Ganesh";
#[cfg(not(any(feature = "vulkan", feature = "metal")))]
const ENGINE: &str = "Graphite";

#[test]
fn a_frame_drawn_off_screen_is_what_the_processor_draws_and_says_where_its_time_went() {
    let display_list = warm_up_frame(&fonts());
    let mut processor_image = Image::blank(ImageSize::from(WARM_UP_FRAME_SIZE));
    ProcessorRenderer::new()
        .draw_frame(&display_list, Scale(1.0), &mut processor_image)
        .unwrap();
    #[cfg(any(feature = "vulkan", feature = "graphite-vulkan"))]
    let mut off_screen = OffScreenDrawing::new(drawing_skia::CardChoice::GraphicsCard).unwrap();
    #[cfg(any(feature = "metal", feature = "graphite-metal"))]
    let mut off_screen = OffScreenDrawing::new().unwrap();

    let frames: Vec<_> = (0..3)
        .map(|_| {
            off_screen
                .draw(&display_list, Scale(1.0), WARM_UP_FRAME_SIZE)
                .unwrap()
        })
        .collect();
    let drawn = off_screen.read_back().unwrap();

    assert_eq!(OffScreenDrawing::ENGINE, ENGINE);
    assert_ne!(off_screen.device_name(), "");
    assert!(
        frames
            .iter()
            .all(|frame| !frame.main_thread.is_zero() && !frame.graphics_card.is_zero()),
        "a frame told no time on the main thread or on the graphics card: {frames:?}"
    );
    assert_eq!(
        (drawn.width(), drawn.height()),
        (WARM_UP_FRAME_SIZE.width, WARM_UP_FRAME_SIZE.height)
    );
    let compared = compare_pixels(
        processor_image.premultiplied_rgba(),
        drawn.premultiplied_rgba(),
        DrawnOn::GraphicsCard,
    );
    assert!(
        compared.alike,
        "{ENGINE}'s frame off the screen is unlike the processor's: {} pixels differ",
        compared.differing
    );
}
