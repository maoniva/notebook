use drawing::{DisplayItem, DisplayList, Group};
use drawing_skia::{KeptImageName, ProcessorRenderer};
use geometry::{Point, Rect, Scaling, Turn, Vector};

use super::{
    INK, PAPER, RED, fill, frame_by, keeping_layers, largest_difference, layer, list, rect,
};

const ROWS: u64 = 5;
const OTHER_ROWS: u64 = 6;

const fn band(layer_key: u64, piece: usize, band: i32) -> KeptImageName {
    KeptImageName {
        layer_key,
        piece,
        band: Some(band),
    }
}

const fn whole(layer_key: u64) -> KeptImageName {
    KeptImageName {
        layer_key,
        piece: 0,
        band: None,
    }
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

fn rows_down(covered: Rect) -> Group {
    let rows = (0..100_u8)
        .map(|number| (number, rect(0.0, f32::from(number) * 20.0, 40.0, 20.0)))
        .filter(|(_, place)| covered.holds(*place))
        .flat_map(|(number, place)| row(number, place));
    Group::new(list(rows)).layered(layer(ROWS, 1, covered))
}

fn rows_across(covered: Rect) -> Group {
    let rows = (0..100_u8)
        .map(|number| (number, rect(f32::from(number) * 20.0, 0.0, 20.0, 40.0)))
        .filter(|(_, place)| covered.holds(*place))
        .flat_map(|(number, place)| row(number, place));
    Group::new(list(rows)).layered(layer(ROWS, 1, covered))
}

fn alone(group: Group) -> DisplayList {
    list([DisplayItem::Group(group)])
}

fn scrolled_down(covered: Rect, offset: f32) -> DisplayList {
    alone(rows_down(covered).moved(Vector::new(0.0, -offset)))
}

fn draw(renderer: &mut ProcessorRenderer, frame: &DisplayList) {
    let from_layers = frame_by(renderer, frame, 1.0);
    let straight_through = frame_by(&mut ProcessorRenderer::new(), frame, 1.0);
    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
}

const TALL: Rect = rect(0.0, 0.0, 40.0, 1000.0);

#[test]
fn a_layer_taller_than_the_frame_is_kept_as_bands_of_256_and_draws_only_those_that_show() {
    let mut renderer = keeping_layers();

    draw(&mut renderer, &scrolled_down(TALL, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 40 * 256 * 4);

    draw(&mut renderer, &scrolled_down(TALL, 200.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 0)]);

    draw(&mut renderer, &scrolled_down(TALL, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 0)]);
}

#[test]
fn a_layer_wider_than_the_frame_is_kept_as_bands_side_by_side() {
    let mut renderer = keeping_layers();
    let wide = rect(0.0, 0.0, 1000.0, 40.0);
    let scrolled_across = |offset: f32| alone(rows_across(wide).moved(Vector::new(-offset, 0.0)));

    draw(&mut renderer, &scrolled_across(0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 256 * 40 * 4);

    draw(&mut renderer, &scrolled_across(200.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);
}

#[test]
fn a_layer_larger_than_the_frame_both_ways_is_kept_as_bands_along_its_height() {
    let mut renderer = keeping_layers();
    let large = rect(0.0, 0.0, 500.0, 600.0);
    let group = Group::new(list([fill(large, PAPER)])).layered(layer(ROWS, 1, large));

    draw(&mut renderer, &alone(group));

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 500 * 256 * 4);
}

#[test]
fn a_layer_as_large_as_the_frame_is_kept_whole() {
    let mut renderer = keeping_layers();
    let covered = rect(0.0, 0.0, 120.0, 90.0);
    let group = Group::new(list([fill(covered, PAPER)])).layered(layer(ROWS, 1, covered));

    draw(&mut renderer, &alone(group));

    assert_eq!(renderer.frame_layers().drawn_again(), [whole(ROWS)]);
}

#[test]
fn a_covered_rectangle_that_moved_keeps_the_bands_inside_both_and_draws_the_band_that_shows_a_part_it_lacked()
 {
    let mut renderer = keeping_layers();
    let first = rect(0.0, 0.0, 40.0, 400.0);
    draw(&mut renderer, &scrolled_down(first, 0.0));
    draw(&mut renderer, &scrolled_down(first, 250.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);

    let second = rect(0.0, 100.0, 40.0, 500.0);
    draw(&mut renderer, &scrolled_down(second, 250.0));
    assert_eq!(renderer.frame_layers().drawn_again(), []);

    draw(&mut renderer, &scrolled_down(second, 380.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);

    draw(&mut renderer, &scrolled_down(first, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), []);
}

#[test]
fn a_new_content_number_draws_the_bands_that_show_again_and_forgets_the_others() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &scrolled_down(TALL, 0.0));
    draw(&mut renderer, &scrolled_down(TALL, 300.0));
    let changed = |offset: f32| {
        alone(
            rows_down(TALL)
                .layered(layer(ROWS, 2, TALL))
                .moved(Vector::new(0.0, -offset)),
        )
    };

    draw(&mut renderer, &changed(300.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);

    draw(&mut renderer, &changed(0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
}

#[test]
fn a_layer_that_moves_draws_one_band_ahead_in_the_direction_it_last_moved_up_to_one_screen_away() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &scrolled_down(TALL, 500.0));
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [band(ROWS, 0, 1), band(ROWS, 0, 2)]
    );
    assert_eq!(renderer.frame_layers().drawn_ahead(), None);

    draw(&mut renderer, &scrolled_down(TALL, 580.0));
    assert_eq!(renderer.frame_layers().drawn_ahead(), None);

    draw(&mut renderer, &scrolled_down(TALL, 600.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 3))
    );
    assert_eq!(renderer.frame_layers().drawn_again(), []);

    draw(&mut renderer, &scrolled_down(TALL, 346.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        None,
        "band 1, which shows, is all that lies within a screen above"
    );

    draw(&mut renderer, &scrolled_down(TALL, 330.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 0))
    );
}

#[test]
fn the_band_drawn_ahead_when_it_already_shows_is_one_whose_part_past_the_frame_was_not_covered() {
    let mut renderer = keeping_layers();
    draw(
        &mut renderer,
        &scrolled_down(rect(0.0, 0.0, 40.0, 100.0), 0.0),
    );
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);

    draw(&mut renderer, &scrolled_down(TALL, 5.0));

    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 0)]);
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 0))
    );
}

fn two_lists_scrolled_down(offset: f32) -> DisplayList {
    let second = rows_down(TALL)
        .layered(layer(OTHER_ROWS, 1, TALL))
        .moved(Vector::new(60.0, -offset));
    list([
        DisplayItem::Group(rows_down(TALL).moved(Vector::new(0.0, -offset))),
        DisplayItem::Group(second),
    ])
}

#[test]
fn two_layers_that_move_draw_one_band_ahead_between_them_in_a_frame() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &two_lists_scrolled_down(0.0));

    draw(&mut renderer, &two_lists_scrolled_down(100.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 1))
    );
    draw(&mut renderer, &two_lists_scrolled_down(101.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(OTHER_ROWS, 0, 1))
    );
}

#[test]
fn a_layer_that_stopped_draws_nothing_ahead_though_a_band_ahead_is_not_kept() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &two_lists_scrolled_down(0.0));
    draw(&mut renderer, &two_lists_scrolled_down(100.0));

    draw(&mut renderer, &two_lists_scrolled_down(100.0));

    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().drawn_ahead(), None);
}

#[test]
fn a_clip_around_a_layer_leaves_the_bands_outside_it_undrawn() {
    let mut renderer = keeping_layers();
    let viewport = |offset: f32| {
        list([DisplayItem::Clip {
            rect: rect(0.0, 0.0, 60.0, 56.0),
            corner_radius: 0.0,
            items: scrolled_down(TALL, offset),
        }])
    };

    draw(&mut renderer, &viewport(200.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);

    draw(&mut renderer, &viewport(201.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 1)]);
}

#[test]
fn an_inner_layer_cuts_a_tall_layer_into_pieces_each_kept_as_bands() {
    let mut renderer = keeping_layers();
    let inner_covered = rect(0.0, 0.0, 10.0, 10.0);
    let inner = Group::new(list([fill(inner_covered, INK)]))
        .layered(layer(OTHER_ROWS, 1, inner_covered))
        .moved(Vector::new(5.0, 250.0));
    let tall = Group::new(list([
        fill(TALL, PAPER),
        DisplayItem::Group(inner),
        fill(rect(0.0, 255.0, 30.0, 2.0), RED),
    ]))
    .layered(layer(ROWS, 1, TALL))
    .moved(Vector::new(0.0, -220.0));

    draw(&mut renderer, &alone(tall));

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [
            band(ROWS, 0, 0),
            band(ROWS, 0, 1),
            whole(OTHER_ROWS),
            band(ROWS, 1, 0),
            band(ROWS, 1, 1),
        ]
    );
}

#[test]
fn bands_moved_by_part_of_a_device_pixel_scaled_turned_or_faded_show_no_seam_between_them() {
    let paper = Group::new(list([fill(TALL, PAPER)])).layered(layer(ROWS, 1, TALL));
    let to_the_seam = Vector::new(0.0, -220.0);
    let about = Point::new(20.0, 256.0);
    for (composed, group) in [
        ("moved", paper.clone().moved(Vector::new(0.0, -220.5))),
        (
            "scaled",
            paper
                .clone()
                .scaled(Scaling::new(about, 0.77))
                .moved(to_the_seam),
        ),
        (
            "turned",
            paper
                .clone()
                .turned(Turn::new(about, 7.0))
                .moved(to_the_seam),
        ),
        ("faded", paper.faded(128).moved(to_the_seam)),
    ] {
        let mut renderer = keeping_layers();
        let frame = frame_by(&mut renderer, &alone(group), 1.0);
        assert_eq!(
            renderer.frame_layers().drawn_again(),
            [band(ROWS, 0, 0), band(ROWS, 0, 1)],
            "{composed}"
        );
        let expected = if composed == "faded" { 128 } else { 255 };
        for y in 30..42 {
            assert_eq!(
                crate::drawn::pixel(&frame, 20, y)[3],
                expected,
                "{composed}, row {y}"
            );
        }
    }
}

#[test]
fn bands_at_a_scale_between_whole_ones_meet_on_whole_device_pixels() {
    let mut renderer = keeping_layers();
    let frame = scrolled_down(TALL, 240.0);

    let from_layers = frame_by(&mut renderer, &frame, 1.25);

    let straight_through = frame_by(&mut ProcessorRenderer::new(), &frame, 1.25);
    assert_eq!(largest_difference(&straight_through, &from_layers), 0);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [band(ROWS, 0, 0), band(ROWS, 0, 1)]
    );
}
