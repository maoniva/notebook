use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{App, HostEventKind};
use interface_kit::{Button, Row, Theme, View, bar, bar_button};

use crate::bar_views::{drawn, drawn_by_the_old_row};
use crate::view_tree::{Action, Values, at, frame_at, started_app, state};

fn bar_with_a_plus(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_button(
            "add button",
            Theme::LIGHT,
            Button::plus("Add"),
            false,
            true,
        )],
    )
}

fn plus_bars(display_list: &DisplayList) -> Vec<Rect> {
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

#[test]
fn a_plus_on_a_button_draws_on_the_device_pixels_as_the_old_row_s_at_each_device_scale() {
    for scale in [1.0, 2.0, 3.0] {
        let mut app = started_app(bar_with_a_plus, Size::new(400.0, 200.0), scale);
        let mut row = Row::new(vec![Button::plus("Add")], Theme::LIGHT);
        row.place_at(Point::new(100.0, 50.0));
        row.set_device_scale(Scale(scale));

        let drawn = drawn(&app.draw_frame(frame_at(0)));

        let old = plus_bars(&drawn_by_the_old_row(&row));
        assert_eq!(old.len(), 3);
        for (new, old) in plus_bars(&drawn).iter().zip(&old) {
            assert!(
                (new.origin.x - old.origin.x).abs() < 0.001
                    && (new.origin.y - old.origin.y).abs() < 0.001
                    && (new.size.width - old.size.width).abs() < 0.001
                    && (new.size.height - old.size.height).abs() < 0.001,
                "{new:?} is at {old:?}, at scale {scale}"
            );
        }
        assert_eq!(plus_bars(&drawn).len(), 3);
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
            Button::plus("Add"),
            false,
            true,
        )],
    )
}

fn device_pixels_of_the_plus(root: fn(&Values) -> View<Action>, scale: f32) -> Vec<String> {
    let mut app = started_app(root, Size::new(400.0, 200.0), scale);
    plus_bars(&drawn(&app.draw_frame(frame_at(0))))
        .iter()
        .map(|bar| {
            format!(
                "{:.2} {:.2} {:.2} by {:.2}",
                bar.origin.x * scale,
                bar.origin.y * scale,
                bar.size.width * scale,
                bar.size.height * scale
            )
        })
        .collect()
}

#[test]
fn a_plus_on_a_button_draws_on_whole_device_pixels_at_a_fractional_scale_or_place() {
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus, 1.5),
        [
            "172.00 102.00 12.00 by 2.00",
            "177.00 97.00 2.00 by 5.00",
            "177.00 104.00 2.00 by 5.00"
        ]
    );
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 1.0),
        [
            "114.00 68.00 9.00 by 1.00",
            "118.00 64.00 1.00 by 4.00",
            "118.00 69.00 1.00 by 4.00"
        ]
    );
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 2.0),
        [
            "229.00 136.00 17.00 by 3.00",
            "236.00 129.00 3.00 by 7.00",
            "236.00 139.00 3.00 by 7.00"
        ]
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
