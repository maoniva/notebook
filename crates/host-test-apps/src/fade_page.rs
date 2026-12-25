use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, opacity_nearest};
use interface_kit::{
    Alignment, DrawContext, Ease, Easing, Goal, GroupNumbers, LayerKind, Length, Motion, Style,
    Theme, View, animated, animation, button, column,
};
use reactive_values::Reactive;

use crate::animation_page::placed_at;
use crate::controls_app::ControlsAction;

/// How long the fade page's card takes to fade out, or in again, in milliseconds.
pub const CARD_FADE_MILLIS: u16 = 240;

const RESTS_WITHIN: f64 = 0.001;

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

const CARD_STYLE: Style = Style {
    width: Length::Fixed(160.0),
    height: Length::Fixed(80.0),
    padding: Insets::new(10.0, 10.0, 10.0, 10.0),
    ..Style::COLUMN
};

const PANE_STYLE: Style = Style {
    width: Length::Fixed(140.0),
    height: Length::Fixed(60.0),
    ..Style::COLUMN
};

/// How much of the fade page's card is to show, from 0 for none of it to 1 for all of it.
pub const fn card_goal(faded_out: bool) -> Goal {
    Goal {
        place: if faded_out { 0.0 } else { 1.0 },
        motion: Motion::Eased(Ease {
            millis: CARD_FADE_MILLIS,
            easing: Easing::Linear,
        }),
    }
}

fn faded(shown: f64) -> GroupNumbers {
    GroupNumbers {
        opacity: opacity_nearest(shown * 255.0),
        ..GroupNumbers::NONE
    }
}

const fn whole_rect(context: &DrawContext) -> Rect {
    Rect::new(Point::new(0.0, 0.0), context.size())
}

fn fill_card(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: whole_rect(context),
        colour: Theme::LIGHT.ink,
    });
}

fn fill_pane(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: whole_rect(context),
        colour: Theme::LIGHT.row_fill,
    });
}

/// The fade page: a button that fades a card out and in again, and the card, which is a layer while it fades and holds
/// a pane that always is one.
pub fn fade_page(goal: Reactive<Goal>) -> View<ControlsAction> {
    let pane = column(())
        .named("pane")
        .style(PANE_STYLE)
        .draw(fill_pane)
        .layer(LayerKind::Pane);
    column((
        button("Fade")
            .named("fade button")
            .style(placed_at(20.0, 20.0, BUTTON_STYLE))
            .on_press(ControlsAction::FadeCard),
        animation(
            animated("card shown", goal, RESTS_WITHIN),
            |shown| faded(*shown),
            pane,
        )
        .named("fading card")
        .style(placed_at(20.0, 60.0, CARD_STYLE))
        .draw(fill_card),
    ))
    .named("fade page")
}
