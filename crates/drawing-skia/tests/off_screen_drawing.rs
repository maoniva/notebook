use drawing::FrameRenderer;
#[cfg(any(feature = "vulkan", feature = "metal"))]
use drawing::{Colour, DisplayItem, DisplayList, FrameSize, Group};
use drawing_skia::{Image, ImageSize, OffScreenDrawing, ProcessorRenderer};
use geometry::Scale;
#[cfg(any(feature = "vulkan", feature = "metal"))]
use geometry::{Point, Rect, Size, Vector};
use stored_images::{DrawnOn, compare_pixels};

use crate::every_kind_of_item::{EVERY_KIND_OF_ITEM_SIZE, every_kind_of_item, fonts};
use crate::faded_items::{FADED_ITEM_SIZE, assert_faded_items_draw_alike_beside_an_unseen_item};

#[cfg(any(feature = "vulkan", feature = "metal"))]
const ENGINE: &str = "Ganesh";
#[cfg(not(any(feature = "vulkan", feature = "metal")))]
const ENGINE: &str = "Graphite";

fn off_screen_drawing() -> OffScreenDrawing {
    #[cfg(any(feature = "vulkan", feature = "graphite-vulkan"))]
    let drawing = OffScreenDrawing::new(drawing_skia::CardChoice::GraphicsCard);
    #[cfg(any(feature = "metal", feature = "graphite-metal"))]
    let drawing = OffScreenDrawing::new();
    drawing.unwrap()
}

#[test]
fn a_frame_drawn_off_screen_is_what_the_processor_draws_and_says_where_its_time_went() {
    let display_list = every_kind_of_item(&fonts());
    let mut processor_image = Image::blank(ImageSize::from(EVERY_KIND_OF_ITEM_SIZE));
    ProcessorRenderer::new()
        .draw_frame(&display_list, Scale(1.0), &mut processor_image)
        .unwrap();
    let mut off_screen = off_screen_drawing();

    let frames: Vec<_> = (0..3)
        .map(|_| {
            off_screen
                .draw(&display_list, Scale(1.0), EVERY_KIND_OF_ITEM_SIZE)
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
        (
            EVERY_KIND_OF_ITEM_SIZE.width,
            EVERY_KIND_OF_ITEM_SIZE.height
        )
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

#[cfg(any(feature = "vulkan", feature = "metal"))]
#[test]
fn a_faded_part_takes_a_texture_of_its_own_size_and_not_of_the_frame_s() {
    const FRAME: FrameSize = FrameSize {
        width: 1024,
        height: 1024,
    };
    let button_faded_to = |opacity: u8| {
        let mut button = DisplayList::new();
        button.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 30.0)),
            colour: Colour::opaque(200, 0, 0),
        });
        let mut list = DisplayList::new();
        list.push(DisplayItem::Group(
            Group::new(button)
                .moved(Vector::new(500.0, 300.0))
                .faded(opacity),
        ));
        list
    };
    let mut off_screen = off_screen_drawing();
    let mut skia_holds_after = |opacity: u8| {
        off_screen
            .draw(&button_faded_to(opacity), Scale(1.0), FRAME)
            .unwrap();
        off_screen.bytes_skia_holds()
    };

    let drawn_whole = skia_holds_after(255);
    let faded = skia_holds_after(128);

    assert!(
        faded <= drawn_whole + 16_384,
        "the pixels are the same whatever the texture's size, so only the bytes Skia holds show it: {drawn_whole} with \
         a part of 40 by 30 drawn whole, and {faded} with it faded, more than a texture of 64 by 64 at 4 bytes a \
         pixel over it"
    );
}

#[test]
fn a_faded_item_draws_the_same_pixels_off_screen_beside_an_unseen_item_larger_than_the_frame() {
    let mut off_screen = off_screen_drawing();
    assert_faded_items_draw_alike_beside_an_unseen_item(|display_list, scale| {
        off_screen
            .draw(display_list, scale, FADED_ITEM_SIZE)
            .unwrap();
        off_screen.read_back().unwrap()
    });
}
