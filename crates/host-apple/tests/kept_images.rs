use std::sync::{Mutex, MutexGuard, PoisonError};

use drawing::{
    ClippedPlace, Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Group,
    KeptImageCounts, KeptImagesToLetGo, Layer, PlatformViewSlot,
};
use drawing_skia::{Image, LayerGroupDrawing, RendererPreparation};
use geometry::{Point, Rect, Scale, Size, Vector};
use host_apple::LayerDrawing;
use host_contract::Frame;
use objc2::rc::autoreleasepool;

use crate::layer_drawing_support::layer_drawing;

const PAPER: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(1000.0, 500.0));
const BOX: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 50.0));
const SIZE: FrameSize = FrameSize {
    width: 2000,
    height: 1000,
};
const BYTES_OF_PAPER: usize = 2000 * 1000 * 4;
const BYTES_OF_BOX: usize = 200 * 100 * 4;

const fn filled(rect: Rect, colour: Colour) -> DisplayItem {
    DisplayItem::FillRect { rect, colour }
}

fn list(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

const fn layered(items: DisplayList, key: u64, covered: Rect) -> Group {
    Group::new(items).layered(Layer {
        key,
        content_number: 1,
        covered,
    })
}

const fn paper() -> DisplayItem {
    filled(PAPER, Colour::opaque(250, 249, 244))
}

fn box_layer() -> Group {
    layered(list([filled(BOX, Colour::opaque(200, 0, 0))]), 2, BOX).moved(Vector::new(20.0, 30.0))
}

fn boxed_out_of_sight() -> DisplayItem {
    DisplayItem::Group(box_layer().moved(Vector::new(3000.0, 0.0)))
}

fn boxed() -> DisplayItem {
    DisplayItem::Group(box_layer())
}

const fn selection_views() -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot::SelectionViews(ClippedPlace {
        rect: PAPER,
        clip: PAPER,
        clip_corner_radius: 0.0,
    }))
}

fn root(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    list([DisplayItem::Group(layered(list(items), 1, PAPER))])
}

const fn frame(display_list: DisplayList) -> Frame {
    Frame {
        size: PAPER.size,
        scale: Scale(2.0),
        display_list,
    }
}

fn alone_on_the_graphics_card() -> MutexGuard<'static, ()> {
    static DRAWING: Mutex<()> = Mutex::new(());
    DRAWING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn drawn(
    drawing: &mut LayerDrawing,
    items: impl IntoIterator<Item = DisplayItem>,
) -> KeptImageCounts {
    counts_of(drawing, &frame(root(items)), SIZE)
}

fn counts_of(drawing: &mut LayerDrawing, frame: &Frame, size: FrameSize) -> KeptImageCounts {
    drawing.draw(frame, size).expect("the frame is presented");
    drawing.kept_image_counts()
}

const fn counts(drawn_again: usize, only_composed: usize, bytes_kept: usize) -> KeptImageCounts {
    KeptImageCounts {
        drawn_again,
        drawn_ahead: 0,
        only_composed,
        bytes_kept,
    }
}

const BYTES_OF_BOTH: usize = BYTES_OF_PAPER + BYTES_OF_BOX;

#[test]
fn a_layer_that_moves_from_under_the_selection_views_to_over_them_is_not_drawn_again() {
    let _alone = alone_on_the_graphics_card();
    let mut drawing = layer_drawing();
    drawing.add_layer_over_selection();

    let under = drawn(&mut drawing, [paper(), boxed(), selection_views()]);
    let over = drawn(&mut drawing, [paper(), selection_views(), boxed()]);
    let still_over = drawn(&mut drawing, [paper(), selection_views(), boxed()]);

    assert_eq!(under, counts(2, 0, BYTES_OF_BOTH));
    assert_eq!(
        over,
        counts(1, 1, BYTES_OF_BOTH),
        "only the paper, whose content now ends at the selection views"
    );
    assert_eq!(still_over, counts(0, 2, BYTES_OF_BOTH));
}

#[test]
fn a_larger_drawable_keeps_every_image_and_another_scale_draws_each_again() {
    let _alone = alone_on_the_graphics_card();
    let mut drawing = layer_drawing();
    drawn(&mut drawing, [paper(), boxed()]);
    let larger = FrameSize {
        width: 2400,
        height: 1200,
    };
    let same_items = frame(root([paper(), boxed()]));
    let at_another_scale = Frame {
        scale: Scale(1.0),
        ..same_items.clone()
    };

    let after_resize = counts_of(&mut drawing, &same_items, larger);
    let after_rescale = counts_of(&mut drawing, &at_another_scale, SIZE);

    assert_eq!(after_resize, counts(0, 2, BYTES_OF_BOTH));
    assert_eq!(after_rescale, counts(2, 0, BYTES_OF_BOTH / 4));
}

#[test]
fn letting_go_of_what_the_last_frame_did_not_show_keeps_what_it_did() {
    let _alone = alone_on_the_graphics_card();
    let mut drawing = layer_drawing();
    drawn(&mut drawing, [paper(), boxed()]);
    let out_of_sight = drawn(&mut drawing, [paper(), boxed_out_of_sight()]);

    drawing.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame, None);

    assert_eq!(out_of_sight, counts(0, 1, BYTES_OF_BOTH));
    assert_eq!(drawing.kept_image_counts().bytes_kept, BYTES_OF_PAPER);
    assert_eq!(
        drawn(&mut drawing, [paper(), boxed()]),
        counts(1, 1, BYTES_OF_BOTH)
    );
}

#[test]
fn letting_go_of_every_image_gives_its_memory_back_before_another_frame() {
    let _alone = alone_on_the_graphics_card();
    let mut drawing = layer_drawing();
    autoreleasepool(|_| drawn(&mut drawing, [paper(), boxed()]));
    let held_before = drawing.bytes_on_the_graphics_card();

    drawing.let_go_of_kept_images(KeptImagesToLetGo::All, None);

    let held_after = drawing.bytes_on_the_graphics_card();
    assert_eq!(drawing.kept_image_counts().bytes_kept, 0);
    assert!(
        held_before - held_after >= BYTES_OF_PAPER,
        "{held_before} bytes before and {held_after} after"
    );
    assert_eq!(
        drawn(&mut drawing, [paper(), boxed()]),
        counts(2, 0, BYTES_OF_BOTH)
    );
}

fn read_back_drawn(display_list: &DisplayList, layer_group_drawing: LayerGroupDrawing) -> Image {
    let mut renderer = RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws");
    renderer.set_layer_group_drawing(layer_group_drawing);
    let mut texture = renderer
        .off_screen_texture(SIZE)
        .expect("the device makes a texture");
    texture.keep_readable(true);
    renderer
        .draw_frame(display_list, Scale(2.0), &mut texture)
        .expect("Skia draws onto the texture");
    let drawn_frame = texture.take_drawn_frame().expect("the frame is kept");
    renderer
        .read_back(&drawn_frame)
        .expect("the frame is read back")
}

#[test]
fn a_frame_composed_from_kept_images_differs_from_one_drawn_straight_through_by_1_in_a_channel_at_most()
 {
    let _alone = alone_on_the_graphics_card();
    let faded = DisplayItem::Group(box_layer().faded(128));
    let display_list = root([paper(), faded]);

    let straight_through = read_back_drawn(&display_list, LayerGroupDrawing::StraightThrough);
    let from_kept_images = read_back_drawn(&display_list, LayerGroupDrawing::FromKeptImages);

    let widest = (straight_through.premultiplied_rgba().iter())
        .zip(from_kept_images.premultiplied_rgba())
        .map(|(one, other)| one.abs_diff(*other))
        .max();
    assert!(widest.is_some_and(|widest| widest <= 1), "{widest:?}");
}
