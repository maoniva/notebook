use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Group, KeptImageCounts, Layer,
};
use drawing_skia::{
    BandLength, Image, ImageSize, LayerGroupDrawing, OffScreenDrawing, ProcessorRenderer,
};
use geometry::{Point, Rect, Scale, Size, Vector};
use stored_images::{DrawnOn, compare_pixels};

use crate::every_kind_of_item::{EVERY_KIND_OF_ITEM_SIZE, every_kind_of_item, fonts};
use crate::groups::faded_items;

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

#[test]
fn a_frame_drawn_off_screen_from_kept_images_counts_them_over_its_stretches() {
    const FRAME: FrameSize = FrameSize {
        width: 40,
        height: 100,
    };
    let covered = Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 1000.0));
    let scrolled_down = |offset: f32| {
        let mut fill = DisplayList::new();
        fill.push(DisplayItem::FillRect {
            rect: covered,
            colour: Colour::opaque(200, 0, 0),
        });
        let layer = Layer {
            key: 7,
            content_number: 1,
            covered,
        };
        let mut list = DisplayList::new();
        list.push(DisplayItem::Group(
            Group::new(fill)
                .layered(layer)
                .moved(Vector::new(0.0, -offset)),
        ));
        list
    };
    let mut off_screen = off_screen_drawing();
    let counts_after = |off_screen: &mut OffScreenDrawing, stretches: &[DisplayList]| {
        off_screen
            .draw_stretches(stretches, Scale(1.0), FRAME)
            .unwrap();
        off_screen.kept_image_counts()
    };

    let straight_through = counts_after(&mut off_screen, &[scrolled_down(0.0)]);
    off_screen.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
    off_screen.set_band_length(BandLength { points: 128 });
    let first = counts_after(&mut off_screen, &[scrolled_down(0.0), DisplayList::new()]);
    let still = counts_after(&mut off_screen, &[scrolled_down(0.0), DisplayList::new()]);

    let kept = KeptImageCounts {
        drawn_again: 1,
        drawn_ahead: 0,
        only_composed: 0,
        bytes_kept: 40 * 128 * 4,
    };
    assert_eq!(straight_through, None);
    assert_eq!(first, Some(kept));
    assert_eq!(
        still,
        Some(KeptImageCounts {
            drawn_again: 0,
            only_composed: 1,
            ..kept
        })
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
         a part of 40 by 30 drawn whole, and {faded} with it faded"
    );
}

#[test]
fn a_faded_item_draws_the_same_pixels_off_screen_beside_an_unseen_item_larger_than_the_frame() {
    const FRAME: FrameSize = FrameSize {
        width: 64,
        height: 64,
    };
    let mut off_screen = off_screen_drawing();
    let mut pixels_of = |display_list: &DisplayList| {
        off_screen.draw(display_list, Scale(1.0), FRAME).unwrap();
        off_screen
            .read_back()
            .unwrap()
            .premultiplied_rgba()
            .to_vec()
    };
    let mut unlike = Vec::new();
    for item in faded_items() {
        let (alone, beside_the_unseen) =
            (pixels_of(&item.alone), pixels_of(&item.beside_the_unseen));
        let largest_difference = alone
            .iter()
            .zip(&beside_the_unseen)
            .map(|(one, other)| one.abs_diff(*other))
            .max();
        if largest_difference > Some(0) {
            unlike.push((item.name, largest_difference));
        }
    }
    assert_eq!(unlike, []);
}
