use drawing::{DisplayItem, DisplayList, FrameRenderer, Group, KeptImagesToLetGo};
use drawing_skia::{Image, ImageSize, MemoryLimit, ProcessorRenderer};
use geometry::{Rect, Scale, Vector};

use super::{
    INK, PAPER, RED, ROWS, band, draw, fill, keeping_layers, keeping_layers_within_the_app_s_limit,
    layer, list, rect, rows_scrolled_down, scrolled_down, whole,
};

const VERY_TALL: Rect = rect(0.0, 0.0, 40.0, 2000.0);
const BYTES_OF_A_BAND: usize = 40 * 256 * 4;
const BYTES_OF_A_HALF: usize = 60 * 90 * 4;

fn keeping_up_to(screens: u16) -> ProcessorRenderer {
    let mut renderer = keeping_layers();
    renderer.set_memory_limit(MemoryLimit { screens });
    renderer
}

fn scroll_to(renderer: &mut ProcessorRenderer, offsets: &[f32]) {
    for offset in offsets {
        draw(renderer, &scrolled_down(VERY_TALL, *offset));
    }
}

fn half_of_the_frame(key: u64, left: f32) -> DisplayItem {
    half_with_content(1, key, left)
}

fn half_with_content(content_number: u64, key: u64, left: f32) -> DisplayItem {
    let covered = rect(0.0, 0.0, 60.0, 90.0);
    let items = [fill(covered, PAPER), fill(rect(9.0, 9.0, 20.0, 20.0), INK)];
    let half = Group::new(list(items)).layered(layer(key, content_number, covered));
    DisplayItem::Group(half.moved(Vector::new(left, 0.0)))
}

fn small_square(key: u64) -> DisplayItem {
    let covered = rect(50.0, 40.0, 8.0, 8.0);
    DisplayItem::Group(Group::new(list([fill(covered, RED)])).layered(layer(key, 1, covered)))
}

#[test]
fn two_screens_of_kept_images_are_held_and_no_more() {
    let mut renderer = keeping_layers_within_the_app_s_limit();
    scroll_to(&mut renderer, &[0.0, 256.0]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 2 * BYTES_OF_A_BAND);
    assert_eq!(renderer.frame_layers().let_go(), []);

    scroll_to(&mut renderer, &[512.0]);

    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 2 * BYTES_OF_A_BAND);
}

#[test]
fn over_the_limit_what_was_shown_longest_ago_goes_first_though_another_band_lies_farther_away() {
    let mut renderer = keeping_layers();
    scroll_to(&mut renderer, &[0.0, 256.0, 512.0, 768.0, 0.0]);

    scroll_to(&mut renderer, &[1024.0]);

    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 1)]);
}

#[test]
fn of_the_bands_shown_equally_long_ago_the_farthest_from_the_viewport_goes_first() {
    let mut renderer = keeping_up_to(2);
    scroll_to(&mut renderer, &[200.0]);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [band(ROWS, 0, 0), band(ROWS, 0, 1)]
    );

    scroll_to(&mut renderer, &[1024.0]);
    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 0)]);

    scroll_to(&mut renderer, &[400.0]);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 1)]);
}

#[test]
fn a_band_drawn_ahead_that_never_showed_counts_as_shown_when_it_was_drawn() {
    let mut renderer = keeping_up_to(2);
    scroll_to(&mut renderer, &[100.0, 110.0]);
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 1))
    );

    scroll_to(&mut renderer, &[512.0]);

    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 0)]);
}

#[test]
fn no_band_is_drawn_ahead_that_the_limit_leaves_no_room_for() {
    let mut renderer = keeping_up_to(1);

    for offset in [100.0, 110.0, 120.0] {
        scroll_to(&mut renderer, &[offset]);
        assert_eq!(renderer.frame_layers().drawn_ahead(), None);
        assert_eq!(renderer.frame_layers().let_go(), []);
    }
}

#[test]
fn no_band_is_drawn_ahead_only_to_be_let_go_for_what_the_frame_shows_after_it() {
    let mut renderer = keeping_up_to(3);
    let rows_at = |offset: f32| rows_scrolled_down(VERY_TALL, offset);
    draw(
        &mut renderer,
        &list([rows_at(100.0), half_of_the_frame(13, 30.0)]),
    );

    draw(
        &mut renderer,
        &list([
            half_of_the_frame(11, 0.0),
            half_of_the_frame(12, 60.0),
            rows_at(110.0),
            half_of_the_frame(13, 30.0),
        ]),
    );

    assert_eq!(renderer.frame_layers().drawn_ahead(), None);
    assert_eq!(renderer.frame_layers().let_go(), []);
}

#[test]
fn a_frame_over_the_limit_keeps_layers_in_the_display_list_s_order_and_draws_the_rest_straight_through()
 {
    let mut renderer = keeping_up_to(1);
    let over = list([
        half_of_the_frame(11, 0.0),
        half_of_the_frame(12, 60.0),
        half_of_the_frame(13, 30.0),
        small_square(14),
    ]);

    draw(&mut renderer, &over);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [whole(11), whole(12)]
    );
    assert_eq!(renderer.frame_layers().bytes_kept(), 2 * BYTES_OF_A_HALF);

    draw(&mut renderer, &over);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(
        renderer.frame_layers().only_composed(),
        [whole(11), whole(12)]
    );
}

#[test]
fn a_kept_layer_that_comes_after_the_limit_is_reached_is_let_go() {
    let mut renderer = keeping_up_to(1);
    draw(&mut renderer, &list([half_of_the_frame(13, 30.0)]));

    draw(
        &mut renderer,
        &list([
            half_of_the_frame(11, 0.0),
            half_of_the_frame(12, 60.0),
            half_of_the_frame(13, 30.0),
        ]),
    );

    assert_eq!(renderer.frame_layers().let_go(), [whole(13)]);
    assert_eq!(
        renderer.frame_layers().drawn_again(),
        [whole(11), whole(12)]
    );
}

#[test]
fn a_faded_layer_over_the_limit_is_faded_as_one_picture() {
    let mut renderer = keeping_up_to(0);
    let covered = rect(0.0, 0.0, 60.0, 40.0);
    let faded = Group::new(list([
        fill(covered, PAPER),
        fill(rect(4.0, 4.0, 30.0, 20.0), INK),
    ]))
    .layered(layer(11, 1, covered))
    .faded(128);

    draw(&mut renderer, &list([DisplayItem::Group(faded)]));

    assert_eq!(renderer.frame_layers().bytes_kept(), 0);
}

#[test]
fn bands_over_the_limit_are_drawn_straight_through_beside_those_kept() {
    let mut renderer = keeping_up_to(1);

    scroll_to(&mut renderer, &[200.0]);
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);

    scroll_to(&mut renderer, &[210.0]);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().only_composed(), [band(ROWS, 0, 0)]);
}

#[test]
fn a_band_over_the_limit_leaves_no_seam_beside_a_kept_one_between_device_pixels() {
    let mut within = keeping_layers();
    let mut over = keeping_up_to(1);
    let frame = scrolled_down(VERY_TALL, 200.5);

    let from_bands = super::frame_by(&mut within, &frame, 1.0);
    let partly_straight_through = super::frame_by(&mut over, &frame, 1.0);

    assert_eq!(over.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(partly_straight_through, from_bands);
}

fn clipped_to(clip: Rect) -> DisplayList {
    list([DisplayItem::Clip {
        rect: clip,
        corner_radius: 0.0,
        items: list([half_of_the_frame(11, 30.0)]),
    }])
}

#[test]
fn an_image_shows_only_when_a_pixel_of_it_lands_inside_the_frame_after_clips() {
    let mut renderer = keeping_layers();

    draw(&mut renderer, &clipped_to(rect(0.0, 0.0, 30.0, 90.0)));
    draw(&mut renderer, &list([half_of_the_frame(12, 120.0)]));
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().bytes_kept(), 0);

    draw(&mut renderer, &clipped_to(rect(0.0, 0.0, 31.0, 90.0)));
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(11)]);
    draw(&mut renderer, &list([half_of_the_frame(12, 119.0)]));
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(12)]);
}

#[test]
fn a_layer_faded_to_nothing_shows_no_image() {
    let mut renderer = keeping_layers();
    let covered = rect(0.0, 0.0, 60.0, 90.0);
    let faded_out = Group::new(list([fill(covered, PAPER)]))
        .layered(layer(11, 1, covered))
        .faded(0);

    draw(&mut renderer, &list([DisplayItem::Group(faded_out)]));

    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().bytes_kept(), 0);
}

#[test]
fn an_image_that_a_clip_hides_is_let_go_on_a_memory_warning_though_the_last_frame_held_its_layer() {
    let mut renderer = keeping_up_to(1);
    let hidden = rect(0.0, 0.0, 10.0, 90.0);
    let shown = rect(0.0, 0.0, 120.0, 90.0);
    draw(&mut renderer, &clipped_to(shown));
    draw(&mut renderer, &clipped_to(hidden));
    assert_eq!(renderer.frame_layers().only_composed(), []);
    assert_eq!(renderer.frame_layers().let_go(), []);

    renderer.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame);

    assert_eq!(renderer.frame_layers().let_go(), [whole(11)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 0);
}

#[test]
fn letting_go_of_what_the_last_frame_did_not_show_draws_nothing_again_in_the_next_frame() {
    let mut renderer = keeping_layers();
    scroll_to(&mut renderer, &[0.0, 256.0, 350.0]);
    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 2))
    );

    renderer.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame);
    assert_eq!(
        renderer.frame_layers().let_go(),
        [band(ROWS, 0, 0), band(ROWS, 0, 2)]
    );
    assert_eq!(renderer.frame_layers().bytes_kept(), BYTES_OF_A_BAND);

    scroll_to(&mut renderer, &[350.0]);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().let_go(), []);
}

#[test]
fn letting_go_of_everything_draws_what_shows_again_in_the_next_frame() {
    let mut renderer = keeping_layers();
    scroll_to(&mut renderer, &[0.0]);

    renderer.let_go_of_kept_images(KeptImagesToLetGo::All);
    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 0);

    scroll_to(&mut renderer, &[0.0]);
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
}

#[test]
fn the_stretches_of_a_frame_share_one_limit_and_are_one_frame_when_letting_go() {
    let mut renderer = keeping_up_to(1);
    let both_halves = list([half_of_the_frame(11, 0.0), half_of_the_frame(12, 60.0)]);
    draw_in_stretches(&mut renderer, &[both_halves, list([small_square(13)])]);
    assert_eq!(renderer.frame_layers().drawn_again(), []);
    assert_eq!(renderer.frame_layers().let_go(), []);

    renderer.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame);
    assert_eq!(renderer.frame_layers().bytes_kept(), 2 * BYTES_OF_A_HALF);

    draw(&mut renderer, &list([small_square(13)]));
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(13)]);
    assert_eq!(renderer.frame_layers().let_go(), [whole(12)]);
}

fn draw_in_stretches(renderer: &mut ProcessorRenderer, stretches: &[DisplayList]) {
    renderer.start_frame_in_stretches(stretches.len());
    for stretch in stretches {
        draw(renderer, stretch);
    }
}

#[test]
fn no_stretch_lets_go_of_what_a_later_stretch_of_the_frame_shows() {
    let mut renderer = keeping_up_to(1);
    let later = || list([half_of_the_frame(13, 60.0)]);
    draw_in_stretches(
        &mut renderer,
        &[list([half_of_the_frame(11, 0.0)]), later()],
    );

    renderer.start_frame_in_stretches(2);
    draw(&mut renderer, &list([half_of_the_frame(12, 0.0)]));
    assert_eq!(renderer.frame_layers().let_go(), []);
    draw(&mut renderer, &later());

    assert_eq!(renderer.frame_layers().only_composed(), [whole(13)]);
    assert_eq!(renderer.frame_layers().let_go(), [whole(11)]);
}

#[test]
fn an_image_that_shows_in_two_stretches_of_a_frame_is_counted_once() {
    let mut renderer = keeping_up_to(1);
    let first = half_of_the_frame(11, 0.0);

    draw_in_stretches(
        &mut renderer,
        &[
            list([first.clone()]),
            list([first, half_of_the_frame(12, 60.0)]),
        ],
    );

    assert_eq!(renderer.frame_layers().only_composed(), [whole(11)]);
    assert_eq!(renderer.frame_layers().drawn_again(), [whole(12)]);
}

#[test]
fn a_smaller_frame_holds_fewer_bytes() {
    let mut renderer = keeping_up_to(1);
    draw(
        &mut renderer,
        &list([half_of_the_frame(11, 0.0), half_of_the_frame(12, 60.0)]),
    );

    let mut half_as_wide = Image::blank(ImageSize {
        width: 60,
        height: 90,
    });
    renderer
        .draw_frame(
            &list([half_of_the_frame(11, 0.0)]),
            Scale(1.0),
            &mut half_as_wide,
        )
        .unwrap();

    assert_eq!(renderer.frame_layers().let_go(), [whole(12)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), BYTES_OF_A_HALF);
}

#[test]
fn a_piece_kept_as_bands_with_none_in_sight_is_not_drawn_straight_through() {
    let mut renderer = keeping_layers();
    let inner = Group::new(list([fill(rect(0.0, 0.0, 8.0, 8.0), RED)]))
        .layered(layer(12, 1, rect(0.0, 0.0, 8.0, 8.0)))
        .moved(Vector::new(0.0, 500.0));
    let rows = Group::new(list([
        fill(rect(0.0, 0.0, 40.0, 60.0), PAPER),
        DisplayItem::Group(inner),
        fill(rect(0.0, 1500.0, 40.0, 60.0), INK),
    ]))
    .layered(layer(ROWS, 1, VERY_TALL));
    let frame = list([DisplayItem::Group(rows)]);

    draw(&mut renderer, &frame);

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().drawn_straight_through(), []);
}

#[test]
fn what_the_limit_leaves_no_room_for_is_said_to_be_drawn_straight_through() {
    let mut renderer = keeping_up_to(1);
    scroll_to(&mut renderer, &[200.0]);
    assert_eq!(
        renderer.frame_layers().drawn_straight_through(),
        [band(ROWS, 0, 1)]
    );

    draw(
        &mut renderer,
        &list([
            half_of_the_frame(11, 0.0),
            half_of_the_frame(12, 60.0),
            small_square(14),
        ]),
    );
    assert_eq!(
        renderer.frame_layers().drawn_straight_through(),
        [whole(14)]
    );
}

#[test]
fn a_band_that_must_be_drawn_again_with_no_room_left_is_said_to_be_let_go() {
    let mut renderer = keeping_up_to(1);
    let rows = |height: f32, offset: f32| rows_scrolled_down(rect(0.0, 0.0, 40.0, height), offset);
    draw(&mut renderer, &list([rows(100.0, 10.0)]));
    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);

    draw(
        &mut renderer,
        &list([
            half_of_the_frame(11, 0.0),
            half_of_the_frame(12, 60.0),
            rows(400.0, 60.0),
        ]),
    );

    assert_eq!(renderer.frame_layers().let_go(), [band(ROWS, 0, 0)]);
}

#[test]
fn a_layer_drawn_again_beside_a_move_is_counted_once_against_the_room_ahead() {
    let mut renderer = keeping_up_to(3);
    let frame = |content_number: u64, offset: f32| {
        list([
            half_with_content(content_number, 11, 0.0),
            half_with_content(content_number, 12, 60.0),
            rows_scrolled_down(VERY_TALL, offset),
        ])
    };
    draw(&mut renderer, &frame(1, 100.0));

    draw(&mut renderer, &frame(2, 110.0));

    assert_eq!(
        renderer.frame_layers().drawn_ahead(),
        Some(band(ROWS, 0, 1))
    );
}

#[test]
fn a_band_drawn_again_longer_takes_its_new_length_from_the_room_ahead() {
    let mut renderer = keeping_up_to(2);
    let frame = |rows_height: f32, offset: f32| {
        list([
            half_of_the_frame(11, 0.0),
            rows_scrolled_down(rect(0.0, 0.0, 40.0, rows_height), offset),
        ])
    };
    draw(&mut renderer, &frame(180.0, 70.0));

    draw(&mut renderer, &frame(420.0, 100.0));

    assert_eq!(renderer.frame_layers().drawn_again(), [band(ROWS, 0, 0)]);
    assert_eq!(renderer.frame_layers().drawn_ahead(), None);
    assert_eq!(renderer.frame_layers().let_go(), []);
}

#[test]
fn frames_given_up_before_their_last_stretch_hold_no_more_than_twice_the_limit() {
    let mut renderer = keeping_up_to(1);

    for first_key in [11, 21, 31] {
        renderer.start_frame_in_stretches(2);
        draw(
            &mut renderer,
            &list([
                half_of_the_frame(first_key, 0.0),
                half_of_the_frame(first_key + 1, 60.0),
            ]),
        );
    }

    assert_eq!(renderer.frame_layers().let_go(), [whole(12), whole(11)]);
    assert_eq!(renderer.frame_layers().bytes_kept(), 4 * BYTES_OF_A_HALF);
}
