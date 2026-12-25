use std::cell::RefCell;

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
    let widths = derived_for_kit("segment widths", move || {
        theme.read_with(|theme| vec![theme.sizes.segment_width; segment_count])
    });
    segmented_control(theme, chosen, showing, widths, move |chosen| {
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

pub fn segmented_control<A: 'static>(
    theme: impl Property<Theme> + Copy,
    chosen: impl Property<Option<usize>> + Copy,
    showing: impl Property<u32> + Copy,
    widths: Derived<Vec<u16>>,
    segments: impl FnOnce(Derived<Option<usize>>) -> Vec<View<A>>,
) -> View<A> {
    let chosen = derived_for_kit("chosen segment", move || {
        let segment_count = widths.with(Vec::len);
        chosen.read_with(|chosen| chosen.filter(|index| *index < segment_count))
    });
    let showing = derived_for_kit("segmented control showing", move || {
        showing.read_with(|showing| *showing)
    });
    let mut children = vec![raised_fill(
        theme,
        RaisedFillValues {
            chosen,
            showing,
            widths,
        },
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
    widths: Derived<Vec<u16>>,
}

#[derive(Clone)]
struct LastGoal {
    showing: u32,
    widths: Vec<u16>,
    sizes: ControlSizes,
    index: usize,
    goal: Goal,
}

fn raised_fill<A>(theme: impl Property<Theme> + Copy, values: RaisedFillValues) -> View<A> {
    let RaisedFillValues { chosen, widths, .. } = values;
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
            let whole_track = widths.with(|widths| widths.iter().copied().map(f64::from).sum());
            let place = raised_fill_from_the_first_segment(theme, whole_track);
            Style {
                width: Length::Fixed(place.size.width),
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
                let width = widths.with(|widths| width_across(widths, across));
                let size = raised_fill_from_the_first_segment(theme, width).size;
                let rect = Rect::new(Point::new(pixels_from_f64(across), 0.0), size);
                draw_raised_fill(theme, rect, display_list);
            });
        }
    }));
    fill
}

fn raised_fill_from_the_first_segment(theme: &Theme, width: f64) -> Rect {
    let sizes = theme.sizes;
    let first_segment = Rect::new(
        Point::new(f32::from(sizes.segment_lead), 0.0),
        Size::new(pixels_from_f64(width), f32::from(sizes.control_size)),
    );
    raised_fill_rect(theme, first_segment)
}

fn raised_fill_goal(theme: impl Property<Theme> + Copy, values: RaisedFillValues) -> Derived<Goal> {
    let last: RefCell<Option<LastGoal>> = RefCell::new(None);
    derived_for_kit("raised fill goal", move || {
        let showing = values.showing.get();
        let chosen = values.chosen.get();
        let widths = values.widths.get();
        theme.read_with(|theme| {
            let before = last.take().filter(|last| {
                last.showing == showing && last.sizes == theme.sizes && last.widths == widths
            });
            let Some(index) = chosen else {
                return goal_at(0.0, 0);
            };
            let goal = match before {
                Some(last) if last.index == index => last.goal,
                before => {
                    let millis = before.map_or(0, |_| theme.segment_slide_millis);
                    goal_at(segment_across(&widths, index), millis)
                }
            };
            last.replace(Some(LastGoal {
                showing,
                widths,
                sizes: theme.sizes,
                index,
                goal,
            }));
            goal
        })
    })
}

fn segment_across(widths: &[u16], index: usize) -> f64 {
    widths.iter().take(index).copied().map(f64::from).sum()
}

fn width_across(widths: &[u16], across: f64) -> f64 {
    let mut segment_start = 0.0;
    for pair in widths.windows(2) {
        let [width, next_width] = [f64::from(pair[0]), f64::from(pair[1])];
        if across < segment_start + width {
            let share_of_the_way = ((across - segment_start) / width).max(0.0);
            return (next_width - width).mul_add(share_of_the_way, width);
        }
        segment_start += width;
    }
    widths.last().copied().map_or(0.0, f64::from)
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
