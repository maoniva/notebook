use geometry::{whole_pixels_covering, whole_pixels_u16};
use host_contract::{Key, KeyEvent, KeyState, Modifiers, NamedKey};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::BarButtonContent;
use crate::bar_segments::segmented_control;
use crate::bar_views::bar_button;
use crate::describing::Role;
use crate::form::host_theme_at_form_row_sizes;
use crate::theme::Theme;
use crate::view_tree::{Property, View, column, lay_out_line, with_kit_fonts};

/// One value of a [`choice`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceSegment<A> {
    /// The name of its view, its own among the views described around it.
    pub name: &'static str,
    /// The words it shows, which also label it.
    pub words: &'static str,
    /// The action that chooses it.
    pub action: A,
}

/// A choice of a form's row: two to four `segments` side by side, the one `chosen` names on a sliding raised fill, or
/// none of them.
///
/// It is [`crate::bar_segmented_control`] at the form's sizes: [`crate::ControlSizes::choice_height`] tall, each
/// segment [`crate::ControlSizes::choice_segment_width`] wide, or as wide as its own words need, and showing its words
/// in the theme's type for words, in the host's theme. The raised fill takes the width of the segment it slides to on
/// the way. A press let go over a segment sends its action. It is
/// one Tab stop holding all its segments, and while it has the focus Left and Right send the action of the segment
/// before or after the chosen one, and nothing at an end or while none is chosen. It is described as a group labelled
/// `label`, the row's label, holding its segments, the chosen one on; its view is named `name`. A press on a segment
/// leaves the focus where it was, as on the bar's segmented control.
#[must_use]
pub fn choice<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<Option<usize>> + Copy,
    segments: Vec<ChoiceSegment<A>>,
) -> View<A> {
    let (theme, follower) = host_theme_at_form_row_sizes("choice theme");
    let words: Vec<&'static str> = segments.iter().map(|segment| segment.words).collect();
    let widths = derived_for_kit("choice segment widths", move || {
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
    let control = segmented_control(theme, chosen, 0_u32, widths, move |chosen| {
        segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| choice_segment(theme, chosen, index, segment))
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
        .saturating_add(2 * sizes.choice_segment_least_side_room)
        .max(sizes.choice_segment_width)
}

fn choice_segment<A: 'static>(
    form_row_theme: Derived<Theme>,
    chosen: Derived<Option<usize>>,
    index: usize,
    segment: ChoiceSegment<A>,
) -> View<A> {
    let words = segment.words;
    let theme = derived_for_kit("choice segment theme at its words' width", move || {
        form_row_theme.with(|theme| {
            let mut at_width_of_words = *theme;
            at_width_of_words.sizes.segment_width = segment_width(theme, words);
            at_width_of_words
        })
    });
    let content = derived_for_kit("choice segment content", move || {
        theme.with(|theme| {
            with_kit_fonts(|fonts| BarButtonContent::segment(fonts, words, words, theme))
        })
    });
    let on = derived_for_kit("choice segment is chosen", move || {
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
