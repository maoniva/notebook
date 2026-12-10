use geometry::{Insets, Point, Rect, Size};
use host_contract::{HitKind, ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::Reactive;

use crate::plus::ControlPlace;
use crate::row::{ShownControl, control_fill_rect, draw_control, draw_divider_line, draw_glass};
use crate::view_tree::{
    Alignment, GroupNumbers, Length, Placing, Property, ScrollViewOptions, Style, View, column,
    scroll_view,
};
use crate::{Button, ControlLook, ControlState, ControlStates, PointerLook, Theme};

/// How a bar narrower than its items scrolls them sideways: see [`scrolled_bar`].
#[derive(Clone, Copy, Debug)]
pub struct BarScroll<W> {
    /// The name of the host's scroller the bar keeps, on a host with scrollers.
    pub scroller: ScrollerName,
    /// How wide the bar is, in pixels.
    pub width: W,
    /// A value of the app's that the bar writes how far along from its leading end it is scrolled to, if any. The bar
    /// never reads it.
    pub offset_kept_in: Option<Reactive<f64>>,
}

/// A bar of controls: `items` laid side by side on a rounded bar of glass, its top left corner at a property's point.
///
/// The whole bar is faded to a property's opacity, from 0 for not drawn to 255 for drawn whole.
/// The items are button views, dividers and segmented controls from [`bar_button`], [`bar_divider`] and
/// [`crate::bar_segmented_control`], from the leading end.
/// The bar is as wide as its items with the theme's room at each end and between them, and as tall as a control with
/// the theme's room above and below. It draws its glass under its items and cuts them to its capsule, and a press on
/// it between its items is its own, so nothing under it takes the press.
/// A finger's press anywhere on it goes to the button nearest along the bar, splitting each gap halfway.
/// A fade draws nothing again.
#[must_use]
pub fn bar<A>(
    theme: Theme,
    top_left: impl Property<Point>,
    opacity: impl Property<u8>,
    items: Vec<View<A>>,
) -> View<A> {
    let height = bar_height(&theme);
    let glass = on_glass(&theme, items_in_turn(&theme, items))
        .named("bar")
        .clips_rounded(height / 2.0);
    placed_bar(top_left, opacity, glass)
}

/// A bar of controls as [`bar`] lays them out, as wide as `scroll` says, which scrolls its items sideways inside its
/// capsule when it is narrower than them.
///
/// It scrolls as a [`scroll_view`] does: by the host's scroller, with no scroll bar, or by a wheel, a trackpad and a
/// finger's drag over it, a line of a wheel moving it by a control's width. A button scrolled partly out is described cut to
/// the bar, and one scrolled wholly out at the bar's nearer end with no width.
#[must_use]
pub fn scrolled_bar<A>(
    theme: Theme,
    top_left: impl Property<Point>,
    opacity: impl Property<u8>,
    scroll: BarScroll<impl Property<f32>>,
    items: Vec<View<A>>,
) -> View<A> {
    let height = bar_height(&theme);
    let options = ScrollViewOptions {
        scroller: scroll.scroller,
        axis: ScrollAxis::Horizontal,
        scroll_bar: ScrollBar::Hidden,
        line_length: f32::from(theme.sizes.control_size),
    };
    let mut scrolling = scroll_view(options, items_in_turn(&theme, items))
        .style(Style {
            width: Length::Fill,
            height: Length::Fixed(height),
            ..Style::ROW
        })
        .clips_rounded(height / 2.0);
    if let Some(kept_in) = scroll.offset_kept_in {
        scrolling = scrolling.offset_kept_in(kept_in);
    }
    let glass = on_glass(&theme, scrolling)
        .named("bar")
        .style_from(scroll.width, |width| Style {
            width: Length::Fixed(*width),
            shrink: 0.0,
            ..Style::ROW
        });
    placed_bar(top_left, opacity, glass)
}

fn bar_height(theme: &Theme) -> f32 {
    f32::from(theme.sizes.control_size + theme.sizes.row_end_padding * 2)
}

fn items_in_turn<A>(theme: &Theme, items: Vec<View<A>>) -> View<A> {
    let sizes = theme.sizes;
    let end_room = f32::from(sizes.row_end_padding);
    let side_room = f32::from(sizes.row_side_padding);
    let mut in_turn = column(()).named("bar items").style(Style {
        height: Length::Fixed(bar_height(theme)),
        padding: Insets::new(end_room, side_room, end_room, side_room),
        gap: f32::from(sizes.control_gap),
        ..Style::ROW
    });
    in_turn.children = items;
    in_turn
}

fn on_glass<A>(theme: &Theme, shown: View<A>) -> View<A> {
    let theme = *theme;
    let mut glass = column((shown,))
        .hit_kind(HitKind::Control)
        .finger_presses_the_nearest_view();
    glass.looks.push(Box::new(move |context, display_list| {
        draw_glass(
            &theme,
            Rect::new(Point::new(0.0, 0.0), context.size()),
            display_list,
        );
    }));
    glass
}

fn placed_bar<A>(
    top_left: impl Property<Point>,
    opacity: impl Property<u8>,
    glass: View<A>,
) -> View<A> {
    column((glass,))
        .named("bar place")
        .group_numbers_from(opacity, |opacity| GroupNumbers {
            opacity: *opacity,
            ..GroupNumbers::NONE
        })
        .style_from(top_left, |top_left| Style {
            placing: Placing::At(*top_left),
            align_children: Alignment::Start,
            ..Style::ROW
        })
}

/// A button of a bar named `name`, which shows `button`, is shown on while one property's value is true, and takes
/// presses while another's is, drawn faded and described as disabled while it is not.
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
    enabled: impl Property<bool> + Copy,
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
        .enabled_from(enabled)
        .hit_kind(HitKind::Control);
    view.looks.push(Box::new(move |context, display_list| {
        let enabled = enabled.read_with(|enabled| *enabled);
        let look = ControlLook {
            enabled,
            on: on.read_with(|on| *on),
            pointer: if enabled && context.held() {
                PointerLook::Held
            } else if enabled && context.hovered() {
                PointerLook::Hovered
            } else {
                PointerLook::Away
            },
            focused: false,
        };
        let rect = Rect::new(Point::new(0.0, 0.0), context.size());
        let place = ControlPlace {
            rect,
            device_scale: context.device_scale(),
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
