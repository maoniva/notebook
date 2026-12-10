use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{App, HostEventKind};
use interface_kit::{BarButtonContent, Button, Row, Theme, View, bar, bar_button};

use crate::support::{drawn, drawn_by_the_old_row};
use crate::view_tree::{Action, Values, at, frame_at, rect, started_app, state};

fn bar_with_a_plus(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_button(
            "add button",
            Theme::LIGHT,
            BarButtonContent::plus("Add"),
            false,
            true,
        )],
    )
}

fn strokes_of_the_plus(display_list: &DisplayList) -> Vec<Rect> {
    display_list
        .items()
        .iter()
        .flat_map(|item| match item {
            DisplayItem::Clip { items, .. } => items.items().to_vec(),
            _ => Vec::new(),
        })
        .filter_map(|item| match item {
            DisplayItem::FillRect { rect, .. } => Some(rect),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn assert_rects_close(strokes: &[Rect], expected: &[Rect], scale: f32) {
    let origin_and_size = |rect: &Rect| {
        [
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        ]
    };
    let close = strokes.len() == expected.len()
        && strokes
            .iter()
            .flat_map(origin_and_size)
            .zip(expected.iter().flat_map(origin_and_size))
            .all(|(stroke, expected)| (stroke - expected).abs() < 0.0005);
    assert!(
        close,
        "{strokes:?} is not at {expected:?}, at scale {scale}"
    );
}

#[test]
fn a_plus_on_a_button_draws_on_the_device_pixels_as_the_old_row_s_at_each_device_scale() {
    for scale in [1.0, 2.0, 3.0] {
        let mut app = started_app(bar_with_a_plus, Size::new(400.0, 200.0), scale);
        let mut row = Row::new(vec![Button::plus("Add")], Theme::LIGHT);
        row.place_at(Point::new(100.0, 50.0));
        row.set_device_scale(Scale(scale));

        let drawn = drawn(&app.draw_frame(frame_at(0)));

        let old = strokes_of_the_plus(&drawn_by_the_old_row(&row));
        assert_eq!(old.len(), 3);
        assert_rects_close(&strokes_of_the_plus(&drawn), &old, scale);
    }
}

fn bar_with_a_plus_between_pixels(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.3, 50.3),
        u8::MAX,
        vec![bar_button(
            "add button",
            Theme::LIGHT,
            BarButtonContent::plus("Add"),
            false,
            true,
        )],
    )
}

fn device_pixels_of_the_plus(root: fn(&Values) -> View<Action>, scale: f32) -> Vec<Rect> {
    let mut app = started_app(root, Size::new(400.0, 200.0), scale);
    strokes_of_the_plus(&drawn(&app.draw_frame(frame_at(0))))
        .iter()
        .map(|stroke| {
            rect(
                stroke.origin.x * scale,
                stroke.origin.y * scale,
                stroke.size.width * scale,
                stroke.size.height * scale,
            )
        })
        .collect()
}

#[test]
fn a_plus_on_a_button_draws_on_whole_device_pixels_at_a_fractional_scale_or_place_or_both() {
    assert_rects_close(
        &device_pixels_of_the_plus(bar_with_a_plus, 1.5),
        &[
            rect(172.0, 102.0, 12.0, 2.0),
            rect(177.0, 97.0, 2.0, 5.0),
            rect(177.0, 104.0, 2.0, 5.0),
        ],
        1.5,
    );
    assert_rects_close(
        &device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 1.0),
        &[
            rect(114.0, 68.0, 9.0, 1.0),
            rect(118.0, 64.0, 1.0, 4.0),
            rect(118.0, 69.0, 1.0, 4.0),
        ],
        1.0,
    );
    assert_rects_close(
        &device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 1.5),
        &[
            rect(172.0, 102.0, 12.0, 2.0),
            rect(177.0, 97.0, 2.0, 5.0),
            rect(177.0, 104.0, 2.0, 5.0),
        ],
        1.5,
    );
    assert_rects_close(
        &device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 2.0),
        &[
            rect(229.0, 136.0, 17.0, 3.0),
            rect(236.0, 129.0, 3.0, 7.0),
            rect(236.0, 139.0, 3.0, 7.0),
        ],
        2.0,
    );
}

#[test]
fn a_plus_on_a_button_is_drawn_again_when_the_device_scale_changes() {
    let mut app = started_app(bar_with_a_plus, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(400.0, 200.0), 2.0)),
    ));
    app.draw_frame(frame_at(20));

    assert_eq!(app.drawn_again(), &["add button".to_owned()]);
}
