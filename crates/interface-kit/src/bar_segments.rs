use std::cell::Cell;

use geometry::{Insets, Point, Rect, Size, pixels_from_f64};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::animation::{Goal, Motion, animated};
use crate::bar_views::bar_button;
use crate::eased::Ease;
use crate::row::{draw_raised_fill, draw_segment_track, raised_fill_rect, segment_track_rect};
use crate::view_tree::{Length, Placing, Property, Style, View, column, row};
use crate::{Button, Easing, Theme};

const RESTS_WITHIN: f64 = 1e-6;

/// One segment of a [`bar_segmented_control`].
#[derive(Clone, Debug, PartialEq)]
pub struct BarSegment<A> {
    /// The name of its view, its own among the views described around it.
    pub name: &'static str,
    /// The button it shows, from [`Button::segment`].
    pub button: Button,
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
    theme: Theme,
    chosen: impl Property<Option<usize>> + Copy,
    showing: impl Property<u32> + Copy,
    segments: Vec<BarSegment<A>>,
) -> View<A> {
    let sizes = theme.sizes;
    let segment_count = segments.len();
    let chosen = derived_for_kit("chosen segment", move || {
        chosen.read_with(|chosen| chosen.filter(|index| *index < segment_count))
    });
    let showing = derived_for_kit("segmented control showing", move || {
        showing.read_with(|showing| *showing)
    });
    let lead = f32::from(sizes.segment_lead);
    let mut children = vec![raised_fill(
        &theme,
        RaisedFillValues { chosen, showing },
        segment_count,
    )];
    children.extend(segments.into_iter().enumerate().map(|(index, segment)| {
        let on = derived_for_kit("segment is chosen", move || chosen.get() == Some(index));
        bar_button(segment.name, theme, segment.button, on, true).on_release(segment.action)
    }));
    let mut control = row(children).named("segmented control").style(Style {
        height: Length::Fixed(f32::from(sizes.control_size)),
        padding: Insets::new(0.0, 0.0, 0.0, lead),
        shrink: 0.0,
        ..Style::ROW
    });
    control.looks.push(Box::new(move |context, display_list| {
        let size = context.size();
        let segments = Rect::new(
            Point::new(lead, 0.0),
            Size::new(size.width - lead, size.height),
        );
        draw_segment_track(&theme, segment_track_rect(&theme, segments), display_list);
    }));
    control
}

#[derive(Clone, Copy)]
struct RaisedFillValues {
    chosen: Derived<Option<usize>>,
    showing: Derived<u32>,
}

#[derive(Clone, Copy)]
struct LastGoal {
    showing: u32,
    index: usize,
    goal: Goal,
}

fn raised_fill<A>(theme: &Theme, values: RaisedFillValues, segment_count: usize) -> View<A> {
    let chosen = values.chosen;
    let sizes = theme.sizes;
    let segment_size = Size::new(
        f32::from(sizes.segment_width),
        f32::from(sizes.control_size),
    );
    let first_segment = Rect::new(Point::new(f32::from(sizes.segment_lead), 0.0), segment_size);
    let place = raised_fill_rect(theme, first_segment);
    let last_segment_across =
        pixels_from_f64(segment_across(theme, segment_count.saturating_sub(1)));
    let across = animated(
        "raised fill across",
        raised_fill_goal(theme, values),
        RESTS_WITHIN,
    );
    let drawn_across = derived_for_kit("raised fill drawn across", move || {
        let across = across.place();
        chosen.get().map(|_| across)
    });
    let theme = *theme;
    let mut fill = column(()).named("raised fill").style(Style {
        width: Length::Fixed(place.size.width + last_segment_across),
        height: Length::Fixed(place.size.height),
        placing: Placing::At(place.origin),
        ..Style::COLUMN
    });
    fill.motion.kept_animated.push(across);
    fill.looks.push(Box::new(move |_, display_list| {
        if let Some(across) = drawn_across.get() {
            let rect = Rect::new(Point::new(pixels_from_f64(across), 0.0), place.size);
            draw_raised_fill(&theme, rect, display_list);
        }
    }));
    fill
}

fn raised_fill_goal(theme: &Theme, values: RaisedFillValues) -> Derived<Goal> {
    let theme = *theme;
    let last: Cell<Option<LastGoal>> = Cell::new(None);
    derived_for_kit("raised fill goal", move || {
        let showing = values.showing.get();
        let before = last.get().filter(|last| last.showing == showing);
        let Some(index) = values.chosen.get() else {
            last.set(None);
            return goal_at(0.0, 0);
        };
        let goal = match before {
            Some(last) if last.index == index => last.goal,
            _ => {
                let millis = before.map_or(0, |_| theme.segment_slide_millis);
                goal_at(segment_across(&theme, index), millis)
            }
        };
        last.set(Some(LastGoal {
            showing,
            index,
            goal,
        }));
        goal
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
