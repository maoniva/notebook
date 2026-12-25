use std::f64::consts::TAU;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_f64};
use interface_kit::{
    Alignment, DrawContext, Ease, Easing, Goal, LayerKind, Length, Motion, Style, Theme, View,
    animated, button, column,
};
use reactive_values::Reactive;

use crate::animation_page::placed_at;
use crate::controls_app::ControlsAction;

/// How long the spinner page's spinner takes to go once round, in milliseconds.
pub const SPINNER_ROUND_MILLIS: u16 = 1_000;

const SPINNER_SIDE: f32 = 40.0;
const DOT_SIDE: f32 = 8.0;
const RESTS_WITHIN: f64 = 0.001;

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

const SPINNER_STYLE: Style = Style {
    width: Length::Fixed(SPINNER_SIDE),
    height: Length::Fixed(SPINNER_SIDE),
    ..Style::COLUMN
};

/// Where the spinner is on its way after `rounds` presses of the page's button, in rounds from its start.
pub fn spinner_goal(rounds: u16) -> Goal {
    Goal {
        place: f64::from(rounds),
        motion: Motion::Eased(Ease {
            millis: SPINNER_ROUND_MILLIS,
            easing: Easing::Linear,
        }),
    }
}

fn draw_dot(rounds: f64, context: &DrawContext, display_list: &mut DisplayList) {
    let radius = (context.size().width - DOT_SIDE) / 2.0;
    let (across, down) = (rounds * TAU).sin_cos();
    let corner = Point::new(
        radius.mul_add(pixels_from_f64(across), radius),
        radius.mul_add(-pixels_from_f64(down), radius),
    );
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(corner, Size::new(DOT_SIDE, DOT_SIDE)),
        corner_radius: DOT_SIDE / 2.0,
        colour: Theme::LIGHT.ink,
    });
}

/// The spinner page: a button that takes a spinner once round, and the spinner, which declares a layer and draws its dot
/// at another place in each frame.
pub fn spinner_page(goal: Reactive<Goal>) -> View<ControlsAction> {
    column((
        button("Spin")
            .named("spin button")
            .style(placed_at(20.0, 20.0, BUTTON_STYLE))
            .on_press(ControlsAction::Spin),
        column(())
            .named("spinner")
            .style(placed_at(20.0, 60.0, SPINNER_STYLE))
            .draw_from(
                animated("spinner rounds", goal, RESTS_WITHIN),
                |rounds, context, display_list| draw_dot(*rounds, context, display_list),
            )
            .layer(LayerKind::Animation),
    ))
    .named("spinner page")
}
