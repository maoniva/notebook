mod bands;
mod exact_pixels;
mod memory;

use drawing::{
    ClippedPlace, Colour, DisplayItem, DisplayList, FrameRenderer, Group, KeptImageCounts, Layer,
    PlatformViewSlot, RoundedRectShadow,
};
use drawing_skia::{Image, ImageSize, KeptImageName, LayerGroupDrawing, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Scaling, Size, Turn, Vector};

const PAPER: Colour = Colour::opaque(255, 254, 252);
const INK: Colour = Colour::opaque(30, 30, 40);
const RED: Colour = Colour::opaque(200, 0, 0);
const ROOT: u64 = 1;
const SPINNER: u64 = 2;
const ROWS: u64 = 5;
const SIZE: ImageSize = ImageSize {
    width: 120,
    height: 90,
};

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn list(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut display_list = DisplayList::new();
    for item in items {
        display_list.push(item);
    }
    display_list
}

const fn fill(rect: Rect, colour: Colour) -> DisplayItem {
    DisplayItem::FillRect { rect, colour }
}

const fn layer(key: u64, content_number: u64, covered: Rect) -> Layer {
    Layer {
        key,
        content_number,
        covered,
    }
}

const fn piece(layer_key: u64, piece: usize) -> KeptImageName {
    KeptImageName {
        layer_key,
        piece,
        band: None,
    }
}

fn keeping_layers() -> ProcessorRenderer {
    let mut renderer = ProcessorRenderer::new();
    renderer.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
    renderer
}

fn frame_by(renderer: &mut ProcessorRenderer, display_list: &DisplayList, scale: f32) -> Image {
    let mut image = Image::blank(SIZE);
    renderer
        .draw_frame(display_list, Scale(scale), &mut image)
        .unwrap();
    image
}

fn largest_difference(first: &Image, second: &Image) -> u8 {
    first
        .premultiplied_rgba()
        .iter()
        .zip(second.premultiplied_rgba())
        .map(|(first, second)| first.abs_diff(*second))
        .max()
        .unwrap()
}

const fn band(layer_key: u64, piece: usize, band: i32) -> KeptImageName {
    KeptImageName {
        layer_key,
        piece,
        band: Some(band),
    }
}

const fn whole(layer_key: u64) -> KeptImageName {
    piece(layer_key, 0)
}

fn row(number: u8, place: Rect) -> [DisplayItem; 2] {
    let mark = Rect::new(
        place
            .origin
            .moved_by(Vector::new(f32::from(number % 7), 3.0)),
        geometry::Size::new(9.0, 4.0),
    );
    [
        fill(place, if number.is_multiple_of(2) { PAPER } else { RED }),
        fill(mark, INK),
    ]
}

fn places_down(covered: Rect) -> impl Iterator<Item = (u8, Rect)> {
    (0..100_u8)
        .map(|number| (number, rect(0.0, f32::from(number) * 20.0, 40.0, 20.0)))
        .filter(move |(_, place)| covered.holds(*place))
}

fn rows_down(covered: Rect) -> Group {
    let rows = places_down(covered).flat_map(|(number, place)| row(number, place));
    Group::new(list(rows)).layered(layer(ROWS, 1, covered))
}

fn alone(group: Group) -> DisplayList {
    list([DisplayItem::Group(group)])
}

fn scrolled_down(covered: Rect, offset: f32) -> DisplayList {
    list([rows_scrolled_down(covered, offset)])
}

fn rows_scrolled_down(covered: Rect, offset: f32) -> DisplayItem {
    DisplayItem::Group(rows_down(covered).moved(Vector::new(0.0, -offset)))
}

fn draw(renderer: &mut ProcessorRenderer, frame: &DisplayList) {
    let from_layers = frame_by(renderer, frame, 1.0);
    let straight_through = frame_by(&mut ProcessorRenderer::new(), frame, 1.0);
    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
}

fn spinner(content_number: u64) -> Group {
    let covered = rect(0.0, 0.0, 20.0, 10.0);
    Group::new(list([fill(covered, RED)])).layered(layer(SPINNER, content_number, covered))
}

fn still_screen_with(root_content_number: u64, spinner: Group) -> DisplayList {
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    let root = Group::new(list([
        fill(covered, PAPER),
        fill(rect(4.0, 4.0, 30.0, 2.0), INK),
        DisplayItem::Group(Group::new(list([DisplayItem::Group(spinner)]))),
    ]))
    .layered(layer(ROOT, root_content_number, covered));
    list([DisplayItem::Group(root)])
}

#[test]
fn a_still_root_is_one_image_below_a_turning_layer_and_only_the_small_one_is_ever_drawn_again() {
    let mut renderer = keeping_layers();
    let turning = |degrees: f32, content_number: u64| {
        spinner(content_number)
            .turned(Turn::new(Point::new(10.0, 5.0), degrees))
            .moved(Vector::new(20.0, 15.0))
    };

    frame_by(&mut renderer, &still_screen_with(1, turning(0.0, 1)), 1.0);

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [piece(ROOT, 0), piece(SPINNER, 0)]
    );
    assert_eq!(
        renderer.frame_layers().bytes_kept(),
        60 * 40 * 4 + 20 * 10 * 4
    );
    for content_number in 2..12_u8 {
        let frame = still_screen_with(
            1,
            turning(f32::from(content_number) * 36.0, content_number.into()),
        );
        frame_by(&mut renderer, &frame, 1.0);
        assert_eq!(renderer.frame_layers().drawn_again(), [piece(SPINNER, 0)]);
        assert_eq!(renderer.frame_layers().only_composed(), [piece(ROOT, 0)]);
    }
}

#[test]
fn a_layer_moved_scaled_turned_or_faded_is_only_composed() {
    let mut renderer = keeping_layers();
    frame_by(&mut renderer, &still_screen_with(1, spinner(1)), 1.0);
    let about = Point::new(10.0, 5.0);

    for changed in [
        spinner(1).moved(Vector::new(7.0, 3.0)),
        spinner(1).scaled(Scaling::new(about, 0.5)),
        spinner(1).turned(Turn::new(about, 45.0)),
        spinner(1).faded(90),
    ] {
        frame_by(&mut renderer, &still_screen_with(1, changed), 1.0);
        assert_eq!(renderer.frame_layers().drawn_again(), []);
        assert_eq!(
            renderer.frame_layers().only_composed(),
            [piece(ROOT, 0), piece(SPINNER, 0)]
        );
    }
}

#[test]
fn a_new_content_number_draws_only_that_layer_again() {
    let mut renderer = keeping_layers();
    frame_by(&mut renderer, &still_screen_with(1, spinner(1)), 1.0);

    frame_by(&mut renderer, &still_screen_with(2, spinner(1)), 1.0);

    assert_eq!(renderer.frame_layers().drawn_again(), [piece(ROOT, 0)]);
    assert_eq!(renderer.frame_layers().only_composed(), [piece(SPINNER, 0)]);
}

#[test]
fn a_new_scale_draws_every_layer_again() {
    let mut renderer = keeping_layers();
    let frame = still_screen_with(1, spinner(1));
    frame_by(&mut renderer, &frame, 1.0);

    frame_by(&mut renderer, &frame, 2.0);

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [piece(ROOT, 0), piece(SPINNER, 0)]
    );
    assert_eq!(renderer.frame_layers().only_composed(), []);
    assert_eq!(
        renderer.frame_layers().bytes_kept(),
        120 * 80 * 4 + 40 * 20 * 4
    );
}

#[test]
fn a_covered_rectangle_that_moved_draws_the_layer_again_whole() {
    let mut renderer = keeping_layers();
    let rows_from = |top: f32| {
        let covered = rect(0.0, top, 40.0, 30.0);
        let rows = Group::new(list([fill(covered, RED)]))
            .layered(layer(ROOT, 1, covered))
            .moved(Vector::new(0.0, -top));
        list([DisplayItem::Group(rows)])
    };
    frame_by(&mut renderer, &rows_from(0.0), 1.0);

    frame_by(&mut renderer, &rows_from(10.0), 1.0);

    assert_eq!(renderer.frame_layers().drawn_again(), [piece(ROOT, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 40 * 30 * 4);
}

#[test]
fn a_layer_is_cut_into_pieces_around_each_inner_layer_and_a_piece_that_draws_nothing_has_no_image()
{
    let mut renderer = keeping_layers();
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    let inner = |key: u64| {
        let covered = rect(0.0, 0.0, 8.0, 8.0);
        DisplayItem::Group(Group::new(list([fill(covered, RED)])).layered(layer(key, 1, covered)))
    };
    let root = Group::new(list([
        inner(11),
        fill(rect(0.0, 0.0, 30.0, 10.0), INK),
        inner(12),
        inner(13),
        fill(rect(10.0, 0.0, 5.0, 5.0), INK),
    ]))
    .layered(layer(ROOT, 1, covered));

    frame_by(&mut renderer, &list([DisplayItem::Group(root)]), 1.0);

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [
            piece(11, 0),
            piece(ROOT, 1),
            piece(12, 0),
            piece(13, 0),
            piece(ROOT, 3),
        ]
    );
}

#[test]
fn an_image_is_as_large_as_the_ink_of_its_items_though_a_shadow_reaches_beyond_the_covered_rectangle()
 {
    let covered = rect(30.0, 20.0, 40.0, 20.0);
    let shadowed = Group::new(list([
        DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect: covered,
            corner_radius: 6.0,
            drop: 3.0,
            blur_deviation: 4.0,
            colour: INK,
        }),
        fill(covered, PAPER),
    ]))
    .layered(layer(ROOT, 1, covered));
    let frame = list([DisplayItem::Group(shadowed)]);

    let straight_through = frame_by(&mut ProcessorRenderer::new(), &frame, 1.0);
    let from_layers = frame_by(&mut keeping_layers(), &frame, 1.0);

    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
}

#[test]
fn a_frame_drawn_straight_through_leaves_what_is_kept_as_it_was() {
    let mut renderer = keeping_layers();
    let kept_frame = still_screen_with(1, spinner(1));
    frame_by(&mut renderer, &kept_frame, 1.0);
    let changed = still_screen_with(2, spinner(2).moved(Vector::new(10.0, 10.0)));

    renderer.set_layer_group_drawing(LayerGroupDrawing::StraightThrough);
    let straight_through = frame_by(&mut renderer, &changed, 1.0);

    assert_eq!(
        straight_through,
        frame_by(&mut ProcessorRenderer::new(), &changed, 1.0)
    );
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [piece(ROOT, 0), piece(SPINNER, 0)]
    );
    renderer.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
    frame_by(&mut renderer, &kept_frame, 1.0);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
}

const fn selection_views_slot() -> DisplayItem {
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    DisplayItem::PlatformViewSlot(PlatformViewSlot::SelectionViews(ClippedPlace {
        rect: covered,
        clip: covered,
        clip_corner_radius: 0.0,
    }))
}

fn root_of(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let root = Group::new(list(items)).layered(layer(ROOT, 1, rect(0.0, 0.0, 60.0, 40.0)));
    list([DisplayItem::Group(root)])
}

fn stretches_of_a_root_of(items: impl IntoIterator<Item = DisplayItem>) -> Vec<DisplayList> {
    root_of(items).split_at_slots().stretches
}

fn assert_drawn_as_straight_through(renderer: &mut ProcessorRenderer, stretches: &[DisplayList]) {
    for (number, stretch) in stretches.iter().enumerate() {
        assert_eq!(
            frame_by(renderer, stretch, 1.0),
            frame_by(&mut ProcessorRenderer::new(), stretch, 1.0),
            "stretch {number}"
        );
    }
}

#[test]
fn the_stretches_of_a_frame_keep_the_root_once_each_in_one_table() {
    let mut renderer = keeping_layers();
    let below = fill(rect(0.0, 0.0, 60.0, 40.0), PAPER);
    let above = fill(rect(4.0, 4.0, 10.0, 10.0), INK);
    let moving = DisplayItem::Group(spinner(1));
    let slot = selection_views_slot();
    let under =
        stretches_of_a_root_of([below.clone(), moving.clone(), slot.clone(), above.clone()]);
    assert_drawn_as_straight_through(&mut renderer, &under);

    for stretch in &under {
        frame_by(&mut renderer, stretch, 1.0);
        assert_eq!(renderer.frame_layers().drawn_again(), []);
    }

    let over = stretches_of_a_root_of([below, slot, moving, above]);
    assert_drawn_as_straight_through(&mut renderer, &over);
    assert_eq!(renderer.frame_layers().only_composed(), [piece(SPINNER, 0)]);
}

#[test]
fn a_slot_that_comes_goes_or_moves_among_the_roots_items_leaves_no_stale_part_of_the_root() {
    let mut renderer = keeping_layers();
    let below = fill(rect(0.0, 0.0, 60.0, 30.0), PAPER);
    let above = fill(rect(4.0, 25.0, 10.0, 10.0), INK);
    let slot = selection_views_slot();
    let between = stretches_of_a_root_of([below.clone(), slot.clone(), above.clone()]);
    let first = stretches_of_a_root_of([slot, below.clone(), above.clone()]);
    let whole = stretches_of_a_root_of([below, above]);

    for stretches in [&between, &first, &between, &whole, &between, &whole] {
        assert_drawn_as_straight_through(&mut renderer, stretches);
    }
}

#[test]
fn a_slot_that_comes_after_everything_draws_no_part_of_the_root_again() {
    let mut renderer = keeping_layers();
    let below = fill(rect(0.0, 0.0, 60.0, 30.0), PAPER);
    let above = fill(rect(4.0, 25.0, 10.0, 10.0), INK);
    let slot = selection_views_slot();
    frame_by(&mut renderer, &root_of([below.clone(), above.clone()]), 1.0);

    let with_a_slot = stretches_of_a_root_of([below, above, slot]);
    frame_by(&mut renderer, &with_a_slot[0], 1.0);

    assert_eq!(renderer.frame_layers().drawn_again(), []);
}

#[test]
fn an_inner_layer_that_comes_or_goes_draws_the_layer_around_it_again() {
    let mut renderer = keeping_layers();
    let paper = fill(rect(0.0, 0.0, 60.0, 40.0), PAPER);
    let inner = DisplayItem::Group(spinner(1));
    frame_by(&mut renderer, &root_of([paper.clone()]), 1.0);

    frame_by(&mut renderer, &root_of([paper.clone(), inner]), 1.0);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [piece(ROOT, 0), piece(SPINNER, 0)]
    );

    frame_by(&mut renderer, &root_of([paper]), 1.0);
    assert_eq!(renderer.frame_layers().drawn_again(), [piece(ROOT, 0)]);
}

#[test]
fn an_inner_layer_under_two_clips_and_a_fading_parent_is_faded_with_it_as_one_picture() {
    let inner_covered = rect(0.0, 0.0, 40.0, 40.0);
    let inner = Group::new(list([
        fill(inner_covered, RED),
        fill(rect(10.0, 10.0, 10.0, 10.0), INK),
    ]))
    .layered(layer(SPINNER, 1, inner_covered))
    .moved(Vector::new(10.0, 10.0));
    let clipped_twice = DisplayItem::Clip {
        rect: rect(5.0, 5.0, 30.0, 50.0),
        corner_radius: 0.0,
        items: list([DisplayItem::Clip {
            rect: rect(0.0, 15.0, 60.0, 15.0),
            corner_radius: 0.0,
            items: list([DisplayItem::Group(inner)]),
        }]),
    };
    let covered = rect(0.0, 0.0, 60.0, 60.0);
    let parent = Group::new(list([
        fill(covered, PAPER),
        clipped_twice,
        fill(rect(20.0, 20.0, 30.0, 4.0), INK),
    ]))
    .layered(layer(ROOT, 1, covered))
    .faded(128);
    let frame = list([DisplayItem::Group(parent)]);

    let straight_through = frame_by(&mut ProcessorRenderer::new(), &frame, 1.0);
    let from_layers = frame_by(&mut keeping_layers(), &frame, 1.0);

    assert_eq!(crate::drawn::pixel(&from_layers, 12, 28), [100, 0, 0, 128]);
    assert_eq!(
        crate::drawn::pixel(&from_layers, 12, 32),
        [128, 127, 126, 128]
    );
    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
}

#[test]
fn a_plain_group_that_fades_with_an_inner_layer_in_it_is_faded_as_one_picture() {
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    let fading = Group::new(list([
        fill(rect(5.0, 5.0, 40.0, 20.0), INK),
        DisplayItem::Group(spinner(1).moved(Vector::new(10.0, 10.0))),
        fill(rect(12.0, 12.0, 4.0, 4.0), PAPER),
    ]))
    .moved(Vector::new(3.0, 2.0))
    .faded(100);
    let root = Group::new(list([
        fill(covered, PAPER),
        DisplayItem::Clip {
            rect: rect(0.0, 0.0, 30.0, 30.0),
            corner_radius: 8.0,
            items: list([DisplayItem::Group(fading)]),
        },
        fill(rect(0.0, 35.0, 60.0, 2.0), INK),
    ]))
    .layered(layer(ROOT, 1, covered));
    let frame = list([DisplayItem::Group(root)]);
    let mut renderer = keeping_layers();

    let from_layers = frame_by(&mut renderer, &frame, 1.0);

    let straight_through = frame_by(&mut ProcessorRenderer::new(), &frame, 1.0);
    assert!(largest_difference(&straight_through, &from_layers) <= 1);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [
            piece(ROOT, 0),
            piece(ROOT, 1),
            piece(SPINNER, 0),
            piece(ROOT, 2),
            piece(ROOT, 3),
        ]
    );
}

#[test]
fn a_plain_group_faded_to_nothing_with_an_inner_layer_in_it_has_no_image_drawn() {
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    let faded_out = Group::new(list([
        fill(rect(5.0, 5.0, 40.0, 20.0), INK),
        DisplayItem::Group(spinner(1)),
    ]))
    .faded(0);
    let root = Group::new(list([
        fill(covered, PAPER),
        DisplayItem::Group(faded_out),
        fill(rect(0.0, 35.0, 60.0, 2.0), INK),
    ]))
    .layered(layer(ROOT, 1, covered));
    let frame = list([DisplayItem::Group(root)]);
    let mut renderer = keeping_layers();

    let from_layers = frame_by(&mut renderer, &frame, 1.0);

    let straight_through = frame_by(&mut ProcessorRenderer::new(), &frame, 1.0);
    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
    assert_eq!(renderer.frame_layers().drawn_again(), [piece(ROOT, 0)]);
}

#[test]
fn the_kept_images_of_a_frame_are_counted_over_all_its_stretches() {
    let mut renderer = keeping_layers();
    let below = fill(rect(0.0, 0.0, 60.0, 40.0), PAPER);
    let above = fill(rect(4.0, 4.0, 10.0, 10.0), INK);
    let stretches = |content_number: u64| {
        stretches_of_a_root_of([
            below.clone(),
            DisplayItem::Group(spinner(content_number)),
            selection_views_slot(),
            above.clone(),
        ])
    };
    let mut counts_of_frame = |content_number: u64| {
        let stretches = stretches(content_number);
        renderer.start_frame_in_stretches(stretches.len());
        for stretch in &stretches {
            frame_by(&mut renderer, stretch, 1.0);
        }
        renderer.frame_layers().counts()
    };
    let bytes_kept = 60 * 40 * 4 + 20 * 10 * 4 + 10 * 10 * 4;

    assert_eq!(
        counts_of_frame(1),
        KeptImageCounts {
            drawn_again: 3,
            drawn_ahead: 0,
            only_composed: 0,
            bytes_kept,
        }
    );
    assert_eq!(
        counts_of_frame(2),
        KeptImageCounts {
            drawn_again: 1,
            drawn_ahead: 0,
            only_composed: 2,
            bytes_kept,
        }
    );
}

#[test]
fn a_band_drawn_ahead_is_counted_apart_from_those_drawn_to_show() {
    let mut renderer = keeping_layers();
    let very_tall = rect(0.0, 0.0, 40.0, 2000.0);
    draw(&mut renderer, &scrolled_down(very_tall, 0.0));

    draw(&mut renderer, &scrolled_down(very_tall, 90.0));

    assert_eq!(
        renderer.frame_layers().counts(),
        KeptImageCounts {
            drawn_again: 0,
            drawn_ahead: 1,
            only_composed: 1,
            bytes_kept: 2 * 40 * 256 * 4,
        }
    );
}
