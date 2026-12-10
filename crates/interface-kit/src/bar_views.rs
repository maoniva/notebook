use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::HitKind;

use crate::plus::ControlPlace;
use crate::row::{ShownControl, control_fill_rect, draw_control, draw_divider_line, draw_glass};
use crate::view_tree::{Alignment, Length, Placing, Property, Style, View, column};
use crate::{Button, ControlLook, ControlState, ControlStates, PointerLook, Theme};

/// A bar of controls: `items` laid side by side on a rounded bar of glass, its top left corner at a property's point.
///
/// The items are button views and dividers from [`bar_button`] and [`bar_divider`], from the leading end.
/// The bar is as wide as its items with the theme's room at each end and between them, and as tall as a control with
/// the theme's room above and below. It draws its glass under its items and cuts them to its capsule, and a press on
/// it between its items is its own, so nothing under it takes the press.
#[must_use]
pub fn bar<A>(theme: Theme, top_left: impl Property<Point>, items: Vec<View<A>>) -> View<A> {
    let sizes = theme.sizes;
    let height = f32::from(sizes.control_size + sizes.row_end_padding * 2);
    let end_room = f32::from(sizes.row_end_padding);
    let side_room = f32::from(sizes.row_side_padding);
    let mut glass = column(())
        .named("bar")
        .style(Style {
            height: Length::Fixed(height),
            padding: Insets::new(end_room, side_room, end_room, side_room),
            gap: f32::from(sizes.control_gap),
            ..Style::ROW
        })
        .clips_rounded(height / 2.0)
        .hit_kind(HitKind::Control);
    glass.children = items;
    glass.looks.push(Box::new(move |context, display_list| {
        draw_glass(
            &theme,
            Rect::new(Point::new(0.0, 0.0), context.size()),
            display_list,
        );
    }));
    column((glass,))
        .named("bar place")
        .style_from(top_left, |top_left| Style {
            placing: Placing::At(*top_left),
            align_children: Alignment::Start,
            ..Style::ROW
        })
}

/// A button of a bar named `name`, which shows `button` and is shown on while a property's value is true.
///
/// Its name is its own among the views described around it, since it is described by it.
/// It is filled for what the pointer does to it, and described by the button's role and label, and as on while it is
/// shown on. It sends its action with [`View::on_release`].
#[must_use]
pub fn bar_button<A>(
    name: &'static str,
    theme: Theme,
    button: Button,
    on: impl Property<bool> + Copy,
) -> View<A> {
    let size = Size::new(button.width(&theme), f32::from(theme.sizes.control_size));
    let mut view = column(())
        .named(name)
        .style(Style {
            width: Length::Fixed(size.width),
            height: Length::Fixed(size.height),
            shrink: 0.0,
            ..Style::COLUMN
        })
        .describe(button.role, button.label.clone())
        .describe_states_from(on, |on| ControlStates::NONE.with_if(ControlState::On, *on))
        .hit_kind(HitKind::Control);
    view.looks.push(Box::new(move |context, display_list| {
        let look = ControlLook {
            enabled: button.enabled,
            on: on.read_with(|on| *on),
            pointer: if context.held() {
                PointerLook::Held
            } else if context.hovered() && button.enabled {
                PointerLook::Hovered
            } else {
                PointerLook::Away
            },
            focused: false,
        };
        let rect = Rect::new(Point::new(0.0, 0.0), context.size());
        let place = ControlPlace {
            rect,
            device_scale: Scale(1.0),
        };
        let control = ShownControl {
            button: &button,
            place,
            fill_rect: control_fill_rect(&theme, button.shape, rect),
            look,
        };
        draw_control(&theme, control, display_list);
    }));
    view
}

/// A divider of a bar: a line between two groups of its buttons.
#[must_use]
pub fn bar_divider<A>(theme: Theme) -> View<A> {
    let sizes = theme.sizes;
    let mut view = column(()).named("bar divider").style(Style {
        width: Length::Fixed(f32::from(sizes.divider_width + sizes.divider_side_room * 2)),
        height: Length::Fixed(f32::from(sizes.control_size)),
        shrink: 0.0,
        ..Style::COLUMN
    });
    view.looks.push(Box::new(move |context, display_list| {
        draw_divider_line(
            &theme,
            Point::new(0.0, context.size().height / 2.0),
            display_list,
        );
    }));
    view
}
