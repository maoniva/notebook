use host_contract::{Key, KeyEvent, KeyState, Modifiers, NamedKey};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::BarButtonContent;
use crate::bar_segments::segmented_control;
use crate::bar_views::bar_button;
use crate::describing::Role;
use crate::form::host_theme;
use crate::theme::Theme;
use crate::view_tree::{Property, View, column, with_kit_fonts};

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

/// A choice of a form's row: two to four `segments` side by side, the one `chosen` names on a sliding raised fill.
///
/// It is [`crate::bar_segmented_control`] at the form's sizes: [`crate::ControlSizes::choice_height`] tall, each segment [`crate::ControlSizes::choice_segment_width`] wide
/// and showing its words in the theme's type for words, in the host's theme. A press let go over a segment sends its
/// action. It is one Tab stop holding all its segments, and while it has the focus Left and Right send the action of
/// the segment before or after the chosen one, and nothing at an end. It is described as a group labelled `label`,
/// the row's label, holding its segments, the chosen one on; its view is named `name`. A press on a segment leaves the
/// focus where it was, as on the bar's segmented control. An index past the last segment chooses none, and a key then
/// chooses only the segment next to that index if there is one.
#[must_use]
pub fn choice<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<usize> + Copy,
    segments: Vec<ChoiceSegment<A>>,
) -> View<A> {
    let (host_theme, follower) = host_theme("choice theme");
    let theme = derived_for_kit("choice segment theme", move || {
        host_theme.with(theme_at_choice_sizes)
    });
    let chosen_index = derived_for_kit("chosen choice", move || {
        chosen.read_with(|chosen| Some(*chosen))
    });
    let actions: Vec<A> = segments
        .iter()
        .map(|segment| segment.action.clone())
        .collect();
    let control = segmented_control(theme, chosen_index, 0_u32, segments.len(), move |chosen| {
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
            let next = next_chosen(key, chosen.read_with(|chosen| *chosen))?;
            actions.get(next).cloned()
        })
}

fn choice_segment<A: 'static>(
    theme: Derived<Theme>,
    chosen: Derived<Option<usize>>,
    index: usize,
    segment: ChoiceSegment<A>,
) -> View<A> {
    let words = segment.words;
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

pub const fn theme_at_choice_sizes(theme: &Theme) -> Theme {
    let mut at_choice_sizes = *theme;
    let sizes = &mut at_choice_sizes.sizes;
    sizes.control_size = theme.sizes.choice_height;
    sizes.segment_track_height = theme.sizes.choice_height;
    sizes.segment_width = theme.sizes.choice_segment_width;
    sizes.segment_lead = 0;
    sizes.segment_label = theme.sizes.words;
    at_choice_sizes
}
