use drawing::{DisplayItem, DisplayList, Group, RoundedRectShadow};
use drawing_skia::{KeptImageName, ProcessorRenderer};
use geometry::{Point, Rect, Scaling, Turn, Vector};

use super::{
    INK, PAPER, RED, fill, frame_by, keeping_layers, largest_difference, layer, list, rect,
};

pub const ROWS: u64 = 5;
const OTHER_ROWS: u64 = 6;

pub const fn band(layer_key: u64, piece: usize, band: i32) -> KeptImageName {
    KeptImageName {
        layer_key,
        piece,
        band: Some(band),
    }
}

pub const fn whole(layer_key: u64) -> KeptImageName {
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

fn places_down(covered: Rect) -> impl Iterator<Item = (u8, Rect)> {
    (0..100_u8)
        .map(|number| (number, rect(0.0, f32::from(number) * 20.0, 40.0, 20.0)))
        .filter(move |(_, place)| covered.holds(*place))
}

fn rows_down(covered: Rect) -> Group {
    let rows = places_down(covered).flat_map(|(number, place)| row(number, place));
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

pub fn scrolled_down(covered: Rect, offset: f32) -> DisplayList {
    alone(rows_down(covered).moved(Vector::new(0.0, -offset)))
}

pub fn draw(renderer: &mut ProcessorRenderer, frame: &DisplayList) {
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
    let large = rect(0.0, 0.0, 150.0, 600.0);
    let group = Group::new(list([fill(large, PAPER)])).layered(layer(ROWS, 1, large));

    draw(&mut renderer, &alone(group));

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 150 * 256 * 4);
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
fn a_covered_rectangle_that_moved_keeps_every_band_and_draws_the_band_that_shows_a_part_it_lacked()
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
    for (composed, alpha, group) in [
        ("moved", 255, paper.clone().moved(Vector::new(0.0, -220.5))),
        (
            "scaled",
            255,
            paper
                .clone()
                .scaled(Scaling::new(about, 0.77))
                .moved(to_the_seam),
        ),
        (
            "turned",
            255,
            paper
                .clone()
                .turned(Turn::new(about, 7.0))
                .moved(to_the_seam),
        ),
        ("faded", 128, paper.faded(128).moved(to_the_seam)),
    ] {
        let mut renderer = keeping_layers();
        let frame = frame_by(&mut renderer, &alone(group), 1.0);
        assert_eq!(
            renderer.frame_layers().drawn_again(),
            [band(ROWS, 0, 0), band(ROWS, 0, 1)],
            "{composed}"
        );
        for y in 30..42 {
            assert_eq!(
                crate::drawn::pixel(&frame, 20, y)[3],
                alpha,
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

fn rows_with_inner_layers_at(inner: [u8; 2], covered: Rect) -> Group {
    let items = places_down(covered).flat_map(|(number, place)| {
        if !inner.contains(&number) {
            return row(number, place).to_vec();
        }
        let own = rect(0.0, 0.0, 40.0, 20.0);
        let layer_group = Group::new(list(row(number, own)))
            .layered(layer(100 + u64::from(number), 1, own))
            .moved(Vector::new(0.0, place.origin.y));
        vec![DisplayItem::Group(layer_group)]
    });
    Group::new(list(items)).layered(layer(ROWS, 1, covered))
}

#[test]
fn another_inner_layer_in_place_of_the_one_that_cut_the_pieces_draws_the_bands_that_show_again() {
    let mut renderer = keeping_layers();
    let scrolled = |covered: Rect, offset: f32| {
        alone(rows_with_inner_layers_at([2, 12], covered).moved(Vector::new(0.0, -offset)))
    };
    draw(&mut renderer, &scrolled(rect(0.0, 0.0, 40.0, 200.0), 0.0));

    draw(
        &mut renderer,
        &scrolled(rect(0.0, 60.0, 40.0, 240.0), 110.0),
    );

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [band(ROWS, 0, 0)],
        "the inner layer 112 lies below the frame"
    );
}

fn shadowed_cards(covered_height: f32, cards: &[Rect]) -> DisplayList {
    let items = cards.iter().flat_map(|card| {
        let shadow = DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect: *card,
            corner_radius: 0.0,
            drop: 2.0,
            blur_deviation: 6.0,
            colour: INK,
        });
        [shadow, fill(*card, PAPER)]
    });
    let covered = rect(0.0, 0.0, 40.0, covered_height);
    alone(
        Group::new(list(items))
            .layered(layer(ROWS, 1, covered))
            .moved(Vector::new(20.0, -200.0)),
    )
}

#[test]
fn a_shadow_past_the_covered_rectangle_is_drawn_again_in_the_next_band_when_a_card_comes_or_goes() {
    let first = rect(0.0, 0.0, 40.0, 240.0);
    let second = rect(0.0, 240.0, 40.0, 16.0);
    let one_card = shadowed_cards(240.0, &[first]);
    let two_cards = shadowed_cards(256.0, &[first, second]);

    for (before, after) in [(&one_card, &two_cards), (&two_cards, &one_card)] {
        let mut renderer = keeping_layers();
        draw(&mut renderer, before);

        draw(&mut renderer, after);

        assert_eq!(
            renderer.frame_layers().drawn_again(),
            [band(ROWS, 0, 0), band(ROWS, 0, 1)]
        );
    }
}

#[test]
fn a_band_before_the_layer_s_origin_has_a_number_below_zero() {
    let mut renderer = keeping_layers();
    let covered = rect(0.0, -300.0, 40.0, 600.0);
    let group = Group::new(list([fill(covered, PAPER)])).layered(layer(ROWS, 1, covered));

    draw(&mut renderer, &alone(group.moved(Vector::new(0.0, 40.0))));

    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [band(ROWS, 0, -1), band(ROWS, 0, 0)]
    );
}

#[test]
fn a_new_scale_draws_the_bands_that_show_again() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &scrolled_down(TALL, 0.0));

    frame_by(&mut renderer, &scrolled_down(TALL, 0.0), 2.0);

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 163_840);
}

#[test]
fn a_layer_that_comes_to_be_larger_than_the_frame_or_no_longer_is_is_drawn_again() {
    let mut renderer = keeping_layers();
    let small = rect(0.0, 0.0, 40.0, 80.0);
    draw(&mut renderer, &scrolled_down(small, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(ROWS)]);

    draw(&mut renderer, &scrolled_down(TALL, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);

    draw(&mut renderer, &scrolled_down(small, 0.0));
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(ROWS)]);
}

#[test]
fn a_band_the_covered_rectangle_left_is_only_composed_when_it_shows_again_as_it_was() {
    let mut renderer = keeping_layers();
    let first = rect(0.0, 0.0, 40.0, 400.0);
    draw(&mut renderer, &scrolled_down(first, 0.0));
    draw(
        &mut renderer,
        &scrolled_down(rect(0.0, 300.0, 40.0, 500.0), 600.0),
    );

    draw(&mut renderer, &scrolled_down(first, 0.0));

    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 0)]);
}

#[test]
fn bands_side_by_side_are_drawn_ahead_towards_either_end() {
    let mut renderer = keeping_layers();
    let wide = rect(0.0, 0.0, 1000.0, 40.0);
    let scrolled_across = |offset: f32| alone(rows_across(wide).moved(Vector::new(-offset, 0.0)));
    draw(&mut renderer, &scrolled_across(300.0));

    draw(&mut renderer, &scrolled_across(290.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 0))
    );
    draw(&mut renderer, &scrolled_across(300.0));
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 2))
    );
}

#[test]
fn a_layer_whose_content_changes_as_it_moves_still_draws_a_band_ahead() {
    let mut renderer = keeping_layers();
    draw(&mut renderer, &scrolled_down(TALL, 90.0));
    let changed = rows_down(TALL)
        .layered(layer(ROWS, 2, TALL))
        .moved(Vector::new(0.0, -100.0));

    draw(&mut renderer, &alone(changed));

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 1))
    );
}

#[test]
fn a_row_of_pixels_the_covered_rectangle_held_only_in_part_is_drawn_again_when_it_holds_it_whole() {
    let mut renderer = keeping_layers();
    let covering = |height: f32, fills: &[Rect]| {
        let items = fills.iter().map(|place| fill(*place, INK));
        let covered = rect(0.0, 0.0, 40.0, height);
        alone(
            Group::new(list(items))
                .layered(layer(ROWS, 1, covered))
                .moved(Vector::new(0.0, -180.0)),
        )
    };
    let first = rect(0.0, 0.0, 40.0, 255.5);
    let second = rect(0.0, 250.0, 40.0, 250.0);
    frame_by(&mut renderer, &covering(255.5, &[first]), 1.0);

    let grown = frame_by(&mut renderer, &covering(500.0, &[first, second]), 1.0);

    assert_eq!(crate::drawn::pixel(&grown, 20, 75), [30, 30, 40, 255]);
}
