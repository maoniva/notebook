use std::rc::Rc;

use geometry::{Insets, Point, Rect};
use host_contract::{HitKind, ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::{Reactive, derived_for_kit};

use crate::bar_items::{bar_height, divider_width};
use crate::plus::ControlPlace;
use crate::row::{ShownControl, control_fill_rect, draw_control, draw_divider_line, draw_glass};
use crate::view_tree::{
    Alignment, GroupNumbers, Length, Placing, Property, ScrollViewOptions, Style, View, column,
    scroll_view,
};
use crate::{
    BarButtonContent, BarItems, ControlLook, ControlState, ControlStates, PointerLook, Theme,
};

/// How a bar narrower than its items scrolls them sideways: see [`scrolled_bar`].
#[derive(Clone, Copy, Debug)]
pub struct BarScroll<W, J> {
    /// The name of the host's scroller the bar keeps, on a host with scrollers.
    pub scroller: ScrollerName,
    /// How wide the bar is, in pixels.
    pub width: W,
    /// A value of the app's that the bar writes how far along from its leading end it is scrolled to, if any. The bar
    /// never reads it.
    pub offset_kept_in: Option<Reactive<f64>>,
    /// A count the app changes each time it asks the bar to jump back to its leading end, such as when it shows the
    /// bar afresh, or 0 for a bar that never does.
    pub leading_end_jump_count: J,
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
/// The view is the app's to name, and it may be all of the toolbar ([`View::hit_kind_throughout`]), one group that Tab
/// stops at ([`View::describe`] as a [`crate::Role::Group`]) and hidden while mounted ([`View::out_of_reach_while`]).
/// A fade draws nothing again. A change of the theme draws the bar again in place.
#[must_use]
pub fn bar<A>(
    theme: impl Property<Theme> + Copy,
    top_left: impl Property<Point>,
    opacity: impl Property<u8>,
    items: impl Into<BarItems<A>>,
) -> View<A> {
    let glass = on_glass(theme, items_in_turn(theme, items.into()))
        .named("bar")
        .clips_to_capsule();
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
    theme: impl Property<Theme> + Copy,
    top_left: impl Property<Point>,
    opacity: impl Property<u8>,
    scroll: BarScroll<impl Property<f32>, impl Property<u32>>,
    items: impl Into<BarItems<A>>,
) -> View<A> {
    let line_length = move || theme.read_with(|theme| f32::from(theme.sizes.control_size));
    let options = ScrollViewOptions {
        scroller: scroll.scroller,
        axis: ScrollAxis::Horizontal,
        scroll_bar: ScrollBar::Hidden,
        line_length: line_length(),
    };
    let mut scrolling = scroll_view(options, items_in_turn(theme, items.into()))
        .style_from(theme, |theme| Style {
            width: Length::Fill,
            height: Length::Fixed(bar_height(theme)),
            ..Style::ROW
        })
        .clips_to_capsule();
    if let Some(scroller) = &mut scrolling.scroller {
        scroller.line_length_from = Some(derived_for_kit("bar line length", line_length));
        let jumps = scroll.leading_end_jump_count;
        scroller.start_jump_count = Some(derived_for_kit("bar jumps", move || {
            jumps.read_with(|jumps| *jumps)
        }));
    }
    if let Some(kept_in) = scroll.offset_kept_in {
        scrolling = scrolling.offset_kept_in(kept_in);
    }
    let glass = on_glass(theme, scrolling)
        .named("bar")
        .style_from(scroll.width, |width| Style {
            width: Length::Fixed(*width),
            shrink: 0.0,
            ..Style::ROW
        });
    placed_bar(top_left, opacity, glass)
}

fn items_in_turn<A>(theme: impl Property<Theme>, items: BarItems<A>) -> View<A> {
    items.in_turn.named("bar items").style_from(theme, |theme| {
        let sizes = theme.sizes;
        let end_room = f32::from(sizes.row_end_padding);
        let side_room = f32::from(sizes.row_side_padding);
        Style {
            height: Length::Fixed(bar_height(theme)),
            padding: Insets::new(end_room, side_room, end_room, side_room),
            gap: f32::from(sizes.control_gap),
            ..Style::ROW
        }
    })
}

fn on_glass<A>(theme: impl Property<Theme>, shown: View<A>) -> View<A> {
    column((shown,))
        .hit_kind(HitKind::Control)
        .finger_presses_the_nearest_view()
        .draw_from(theme, |theme, context, display_list| {
            draw_glass(
                theme,
                Rect::new(Point::new(0.0, 0.0), context.size()),
                display_list,
            );
        })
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

/// A button of a bar named `name`, which shows one property's content in another's theme.
///
/// It is shown on while the `on` property's value is true, and takes presses while `enabled`'s is, drawn faded and
/// described as disabled while it is not.
/// Its name is its own among the views described around it, since it is described by it; set up as an item of
/// [`crate::bar_items_by_key`] it takes the items' name and its key instead.
/// It is filled for what the pointer does to it, and described by its content's role and label, and as on while it is
/// shown on. It sends its action with [`View::on_release`].
/// A change of its content or of the theme draws it again in place; a content is laid out in one theme's type, so it
/// changes with a theme of other type.
#[must_use]
pub fn bar_button<A>(
    name: &'static str,
    theme: impl Property<Theme> + Copy,
    content: impl Property<BarButtonContent>,
    on: impl Property<bool> + Copy,
    enabled: impl Property<bool> + Copy,
) -> View<A> {
    let content = Rc::new(content);
    let (for_role, for_label, for_style) = (
        Rc::clone(&content),
        Rc::clone(&content),
        Rc::clone(&content),
    );
    let mut view = column(())
        .named(name)
        .described_by(
            move || for_role.read_with(|content| content.role),
            move || for_label.read_with(|content| content.label.clone()),
        )
        .describe_states_from(on, |on| ControlStates::NONE.with_if(ControlState::On, *on))
        .enabled_from(enabled)
        .hit_kind(HitKind::Control);
    view.style_from = Some(Box::new(move || {
        theme.read_with(|theme| Style {
            width: Length::Fixed(for_style.read_with(|content| content.width(theme))),
            height: Length::Fixed(f32::from(theme.sizes.control_size)),
            shrink: 0.0,
            ..Style::COLUMN
        })
    }));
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
        theme.read_with(|theme| {
            content.read_with(|content| {
                let control = ShownControl {
                    content,
                    place,
                    fill_rect: control_fill_rect(theme, content.shape, rect),
                    look,
                };
                draw_control(theme, control, display_list);
            });
        });
    }));
    view
}

/// A divider of a bar: a line between two groups of its buttons.
#[must_use]
pub fn bar_divider<A>(theme: impl Property<Theme> + Copy) -> View<A> {
    column(())
        .named("bar divider")
        .style_from(theme, |theme| Style {
            width: Length::Fixed(divider_width(theme)),
            height: Length::Fixed(f32::from(theme.sizes.control_size)),
            shrink: 0.0,
            ..Style::COLUMN
        })
        .draw_from(theme, |theme, context, display_list| {
            draw_divider_line(
                theme,
                Point::new(0.0, context.size().height / 2.0),
                display_list,
            );
        })
}
