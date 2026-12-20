use std::cell::Cell;

use geometry::{Insets, Point, Rect, Size, pixels_from_f64};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::animation::{Goal, Motion, animated};
use crate::bar_drawing::{
    draw_raised_fill, draw_segment_track, raised_fill_rect, segment_track_rect,
};
use crate::bar_views::bar_button;
use crate::eased::Ease;
use crate::view_tree::{Length, Placing, Property, Style, View, column, row};
use crate::{BarButtonContent, ControlSizes, Easing, Theme};

const RESTS_WITHIN: f64 = 1e-6;

/// One segment of a [`bar_segmented_control`].
#[derive(Clone, Debug, PartialEq)]
pub struct BarSegment<A> {
    /// The name of its view, its own among the views described around it.
    pub name: &'static str,
    /// What it shows, from [`BarButtonContent::segment`].
    pub content: BarButtonContent,
    /// The action it sends when a press on it is let go over it.
    pub action: A,
}

/// A segmented control of a bar: `segments`, at least one, side by side on one track, the one a property chooses, by
/// its index, on a raised fill. An index past the last segment chooses none.
///
/// Each segment is a [`bar_button`], shown on while chosen. The control starts the theme's `segment_lead` after the item
/// before it. When the chosen segment changes the raised fill slides from where it is drawn to the new one over the
/// theme's `segment_slide_millis`, easing out as a cubic; a control shown afresh, or with no segment chosen before, has
/// it in place at once.
///
/// `showing` is a number the app changes each time it shows the control again, as on a bar that stays mounted while
/// it is drawn at no opacity: the raised fill is then in place at once too, whichever segment was chosen before, also
/// when the choice changes in the same event. Changed as the control is hidden too, it ends a slide that would go on
/// unseen.
#[must_use]
pub fn bar_segmented_control<A: 'static>(
    theme: impl Property<Theme> + Copy,
    chosen: impl Property<Option<usize>> + Copy,
    showing: impl Property<u32> + Copy,
    segments: Vec<BarSegment<A>>,
) -> View<A> {
    let segment_count = segments.len();
    segmented_control(theme, chosen, showing, segment_count, move |chosen| {
        segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| {
                let on = derived_for_kit("segment is chosen", move || chosen.get() == Some(index));
                bar_button(segment.name, theme, segment.content, on, true)
                    .on_release(segment.action)
            })
            .collect()
    })
}

/// A row named "segmented control" of `segment_count` segment views, which `segments` sets up from the index chosen,
/// on one track, with the raised fill under the chosen one, as [`bar_segmented_control`] says.
pub(crate) fn segmented_control<A: 'static>(
    theme: impl Property<Theme> + Copy,
    chosen: impl Property<Option<usize>> + Copy,
    showing: impl Property<u32> + Copy,
    segment_count: usize,
    segments: impl FnOnce(Derived<Option<usize>>) -> Vec<View<A>>,
) -> View<A> {
    let chosen = derived_for_kit("chosen segment", move || {
        chosen.read_with(|chosen| chosen.filter(|index| *index < segment_count))
    });
    let showing = derived_for_kit("segmented control showing", move || {
        showing.read_with(|showing| *showing)
    });
    let mut children = vec![raised_fill(
        theme,
        RaisedFillValues { chosen, showing },
        segment_count,
    )];
    children.extend(segments(chosen));
    row(children)
        .named("segmented control")
        .style_from(theme, |theme| Style {
            height: Length::Fixed(f32::from(theme.sizes.control_size)),
            padding: Insets::new(0.0, 0.0, 0.0, f32::from(theme.sizes.segment_lead)),
            shrink: 0.0,
            ..Style::ROW
        })
        .draw_from(theme, |theme, context, display_list| {
            let lead = f32::from(theme.sizes.segment_lead);
            let size = context.size();
            let segments = Rect::new(
                Point::new(lead, 0.0),
                Size::new(size.width - lead, size.height),
            );
            draw_segment_track(theme, segment_track_rect(theme, segments), display_list);
        })
}

#[derive(Clone, Copy)]
struct RaisedFillValues {
    chosen: Derived<Option<usize>>,
    showing: Derived<u32>,
}

#[derive(Clone, Copy)]
struct LastGoal {
    showing: u32,
    sizes: ControlSizes,
    index: usize,
    goal: Goal,
}

fn raised_fill<A>(
    theme: impl Property<Theme> + Copy,
    values: RaisedFillValues,
    segment_count: usize,
) -> View<A> {
    let chosen = values.chosen;
    let across = animated(
        "raised fill across",
        raised_fill_goal(theme, values),
        RESTS_WITHIN,
    );
    let drawn_across = derived_for_kit("raised fill drawn across", move || {
        let across = across.place();
        chosen.get().map(|_| across)
    });
    let mut fill = column(()).named("raised fill");
    fill.style_from = Some(Box::new(move || {
        theme.read_with(|theme| {
            let place = first_raised_fill_rect(theme);
            let last_segment_across =
                pixels_from_f64(segment_across(theme, segment_count.saturating_sub(1)));
            Style {
                width: Length::Fixed(place.size.width + last_segment_across),
                height: Length::Fixed(place.size.height),
                placing: Placing::At(place.origin),
                ..Style::COLUMN
            }
        })
    }));
    fill.motion.kept_animated.push(across);
    fill.looks.push(Box::new(move |_, display_list| {
        if let Some(across) = drawn_across.get() {
            theme.read_with(|theme| {
                let size = first_raised_fill_rect(theme).size;
                let rect = Rect::new(Point::new(pixels_from_f64(across), 0.0), size);
                draw_raised_fill(theme, rect, display_list);
            });
        }
    }));
    fill
}

fn first_raised_fill_rect(theme: &Theme) -> Rect {
    let sizes = theme.sizes;
    let first_segment = Rect::new(
        Point::new(f32::from(sizes.segment_lead), 0.0),
        Size::new(
            f32::from(sizes.segment_width),
            f32::from(sizes.control_size),
        ),
    );
    raised_fill_rect(theme, first_segment)
}

fn raised_fill_goal(theme: impl Property<Theme> + Copy, values: RaisedFillValues) -> Derived<Goal> {
    let last: Cell<Option<LastGoal>> = Cell::new(None);
    derived_for_kit("raised fill goal", move || {
        let showing = values.showing.get();
        let chosen = values.chosen.get();
        theme.read_with(|theme| {
            let before = last
                .get()
                .filter(|last| last.showing == showing && last.sizes == theme.sizes);
            let Some(index) = chosen else {
                last.set(None);
                return goal_at(0.0, 0);
            };
            let goal = match before {
                Some(last) if last.index == index => last.goal,
                _ => {
                    let millis = before.map_or(0, |_| theme.segment_slide_millis);
                    goal_at(segment_across(theme, index), millis)
                }
            };
            last.set(Some(LastGoal {
                showing,
                sizes: theme.sizes,
                index,
                goal,
            }));
            goal
        })
    })
}

fn segment_across(theme: &Theme, index: usize) -> f64 {
    let segments_before = f64::from(u32::try_from(index).unwrap_or(u32::MAX));
    segments_before * f64::from(theme.sizes.segment_width)
}

const fn goal_at(place: f64, millis: u16) -> Goal {
    Goal {
        place,
        motion: Motion::EasedFromRest(Ease {
            millis,
            easing: Easing::CubicOut,
        }),
    }
}
