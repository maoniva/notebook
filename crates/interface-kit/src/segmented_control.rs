use geometry::{whole_pixels_covering, whole_pixels_u16};
use host_contract::{Key, KeyEvent, KeyState, Modifiers, NamedKey};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::BarButtonContent;
use crate::adaptive::adaptive;
use crate::bar_segments::sliding_segments;
use crate::bar_views::bar_button;
use crate::describing::Role;
use crate::form::host_theme_at_form_row_sizes;
use crate::picked_version::{Version, VersionOnEachPlatform};
use crate::theme::Theme;
use crate::view_tree::{Property, View, column, lay_out_line, with_kit_fonts};

/// One value of a [`segmented_control`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlSegment<A> {
    /// The name of its view, its own among the views described around it.
    pub name: &'static str,
    /// The words it shows, which also label it.
    pub words: &'static str,
    /// The action that chooses it.
    pub action: A,
}

/// The version of a [`segmented_control`] wanted on each platform, where its use does not say otherwise.
pub const SEGMENTED_CONTROL_VERSIONS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

/// A segmented control of a form's row, for a value with two to four `segments` side by side, the one `chosen` names
/// chosen, or none of them.
///
/// It is an adaptive component, which shows the version of [`SEGMENTED_CONTROL_VERSIONS`] where the host can show it.
/// No host has a version of the platform's yet, so it is the drawn one everywhere.
///
/// The drawn one is [`crate::bar_segmented_control`] at the form's sizes: [`crate::ControlSizes::form_control_height`]
/// tall, each segment [`crate::ControlSizes::form_segment_width`] wide, or as wide as its own words need, and showing
/// its words in the theme's type for words, in the host's theme. The raised fill takes the width of the segment it
/// slides to on the way. A press let go over a segment sends its action. It is one Tab stop holding all its segments,
/// and while it has the focus Left and Right send the action of the segment before or after the chosen one, and nothing
/// at an end or while none is chosen. It is described as a group labelled `label`, the row's label, holding its
/// segments, the chosen one on; its view is named `name`. A press on a segment leaves the focus where it was, as on the
/// bar's segmented control.
#[must_use]
pub fn segmented_control<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<Option<usize>> + Copy,
    segments: Vec<ControlSegment<A>>,
) -> View<A> {
    segmented_control_wanting(SEGMENTED_CONTROL_VERSIONS, name, label, chosen, segments)
}

/// The [`segmented_control`] whose use wants the versions `wanted`, such as [`SEGMENTED_CONTROL_VERSIONS`] with another
/// on one platform.
#[must_use]
pub fn segmented_control_wanting<A: Clone + 'static>(
    wanted: VersionOnEachPlatform,
    name: &'static str,
    label: &'static str,
    chosen: impl Property<Option<usize>> + Copy,
    segments: Vec<ControlSegment<A>>,
) -> View<A> {
    let drawn = move || drawn_segmented_control(name, label, chosen, segments.clone());
    adaptive(wanted, drawn, None)
}

fn drawn_segmented_control<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<Option<usize>> + Copy,
    segments: Vec<ControlSegment<A>>,
) -> View<A> {
    let (theme, follower) = host_theme_at_form_row_sizes("segmented control theme");
    let words: Vec<&'static str> = segments.iter().map(|segment| segment.words).collect();
    let widths = derived_for_kit("segmented control segment widths", move || {
        theme.with(|theme| {
            words
                .iter()
                .map(|words| segment_width(theme, words))
                .collect::<Vec<u16>>()
        })
    });
    let actions: Vec<A> = segments
        .iter()
        .map(|segment| segment.action.clone())
        .collect();
    let control = sliding_segments(theme, chosen, 0_u32, widths, move |chosen| {
        segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| control_segment(theme, chosen, index, segment))
            .collect()
    });
    column((follower, control))
        .named(name)
        .describe(Role::Group, label)
        .on_key_for_kit(move |key| {
            let next = next_chosen(key, chosen.read_with(|chosen| *chosen)?)?;
            actions.get(next).cloned()
        })
}

fn segment_width(theme: &Theme, words: &str) -> u16 {
    let sizes = theme.sizes;
    let words_width = whole_pixels_covering(lay_out_line(words, sizes.segment_label).width());
    whole_pixels_u16(words_width)
        .saturating_add(2 * sizes.form_segment_least_side_room)
        .max(sizes.form_segment_width)
}

fn control_segment<A: 'static>(
    form_row_theme: Derived<Theme>,
    chosen: Derived<Option<usize>>,
    index: usize,
    segment: ControlSegment<A>,
) -> View<A> {
    let words = segment.words;
    let theme = derived_for_kit("control segment theme at its words' width", move || {
        form_row_theme.with(|theme| {
            let mut at_width_of_words = *theme;
            at_width_of_words.sizes.segment_width = segment_width(theme, words);
            at_width_of_words
        })
    });
    let content = derived_for_kit("control segment content", move || {
        theme.with(|theme| {
            with_kit_fonts(|fonts| BarButtonContent::segment(fonts, words, words, theme))
        })
    });
    let on = derived_for_kit("control segment is chosen", move || {
        chosen.get() == Some(index)
    });
    bar_button(segment.name, theme, content, on, true).on_release(segment.action)
}

fn next_chosen(key: &KeyEvent, chosen: usize) -> Option<usize> {
    if key.state != KeyState::Pressed || key.modifiers != Modifiers::NONE {
        return None;
    }
    match key.key {
        Key::Named(NamedKey::ArrowLeft) => chosen.checked_sub(1),
        Key::Named(NamedKey::ArrowRight) => chosen.checked_add(1),
        _ => None,
    }
}
