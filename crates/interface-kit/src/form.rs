use drawing::DisplayList;
use geometry::{Insets, Point, Size};
use host_contract::HostState;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::bar_button_content::BarButtonContent;
use crate::bar_views::bar_button;
use crate::describing::Role;
use crate::keyboard_focus::presses_button;
use crate::theme::Theme;
use crate::themed_words::themed_words;
use crate::view_tree::{
    Alignment, Children, DrawContext, Leaf, Length, Placing, Property, Style, TextLook, View,
    column, cut_text, leaf, row, with_kit_fonts,
};

const fn group_title_look(theme: &Theme) -> TextLook {
    TextLook {
        paragraph: theme.sizes.words,
        ink: theme.secondary_ink,
    }
}

const fn row_label_look(theme: &Theme) -> TextLook {
    TextLook {
        paragraph: theme.sizes.label,
        ink: theme.ink,
    }
}

struct ThemeFollower {
    theme: Reactive<Theme>,
}

impl<A> Leaf<A> for ThemeFollower {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        self.theme.set(Theme::for_host(state));
    }
}

pub fn host_theme<A>(name: &'static str) -> (Reactive<Theme>, View<A>) {
    let theme = Reactive::new_for_kit(name, Theme::LIGHT);
    (theme, host_theme_follower(theme))
}

pub fn host_theme_at_form_row_sizes<A>(name: &'static str) -> (Derived<Theme>, View<A>) {
    let (theme, follower) = host_theme(name);
    let at_form_row_sizes = derived_for_kit("theme at a form row's sizes", move || {
        theme.with(theme_at_form_row_sizes)
    });
    (at_form_row_sizes, follower)
}

const fn theme_at_form_row_sizes(theme: &Theme) -> Theme {
    let mut at_form_row_sizes = *theme;
    let sizes = &mut at_form_row_sizes.sizes;
    sizes.control_size = theme.sizes.form_control_height;
    sizes.segment_track_height = theme.sizes.form_control_height;
    sizes.segment_width = theme.sizes.form_segment_width;
    sizes.segment_lead = 0;
    sizes.segment_label = theme.sizes.words;
    at_form_row_sizes
}

fn host_theme_follower<A>(theme: Reactive<Theme>) -> View<A> {
    leaf("host theme follower", ThemeFollower { theme }).style(Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        width: Length::Fixed(0.0),
        height: Length::Fixed(0.0),
        ..Style::COLUMN
    })
}

fn side_room(theme: &Theme) -> f32 {
    f32::from(theme.sizes.form_side_room)
}

fn row_height(theme: &Theme) -> f32 {
    f32::from(theme.sizes.form_row_height)
}

fn title_style(theme: &Theme) -> Style {
    Style {
        padding: Insets::new(
            side_room(theme),
            side_room(theme),
            f32::from(theme.sizes.form_title_gap),
            side_room(theme),
        ),
        align_children: Alignment::Start,
        ..Style::COLUMN
    }
}

fn labelled_row_style(theme: &Theme) -> Style {
    Style {
        padding: Insets::new(0.0, side_room(theme), 0.0, side_room(theme)),
        gap: f32::from(theme.sizes.form_label_gap),
        align_children: Alignment::Centre,
        wraps: true,
        ..Style::ROW
    }
}

fn label_line_style(theme: &Theme) -> Style {
    Style {
        height: Length::Fixed(row_height(theme)),
        grow: 1.0,
        shrink: 0.0,
        align_children: Alignment::Start,
        justify_children: Alignment::Centre,
        ..Style::COLUMN
    }
}

fn lines_style(theme: &Theme) -> Style {
    let gap = f32::from(theme.sizes.form_title_gap);
    Style {
        padding: Insets::new(0.0, side_room(theme), gap, side_room(theme)),
        gap,
        ..Style::COLUMN
    }
}

fn row_across_style(theme: &Theme) -> Style {
    Style {
        height: Length::Fixed(row_height(theme)),
        padding: Insets::new(0.0, side_room(theme), 0.0, side_room(theme)),
        justify_children: Alignment::Centre,
        ..Style::COLUMN
    }
}

/// A form: titled groups of rows, [`form_group`]s, one below another, across the width it is given. Its rows' views
/// take events and the focus as any view does, so Tab visits each in turn.
#[must_use]
pub fn form<A>(groups: impl Children<A>) -> View<A> {
    column(groups)
}

/// A group of a form: its title above its rows, each a [`form_row`] or a [`form_row_across`].
///
/// It is described as a group labelled by its title. Its view is named by the title, since a control's id is its
/// view's name, so no other described view of the app takes the title as its name. A row that shows only while a
/// property is true is a [`crate::shown_when`] that sets up one, which takes no room and is not described while
/// hidden.
#[must_use]
pub fn form_group<A>(title: &'static str, rows: impl Children<A>) -> View<A> {
    let (theme, follower) = host_theme("form group theme");
    let title_view =
        column((themed_words(title, group_title_look, theme),)).style_from(theme, title_style);
    let mut children = vec![follower, title_view];
    children.extend(rows.into_views());
    column(children).named(title).describe(Role::Group, title)
}

/// A row of a form: `label` at the leading side and `view` at the trailing side.
///
/// The label is described as words. Its view is named by them, since a control's id is its view's name, so no other
/// described view of the app takes the label as its name. The row is a line [`crate::ControlSizes::form_row_height`]
/// tall with [`crate::ControlSizes::form_side_room`] at each side. A view that does not fit beside its label goes
/// below it, at the leading side, and a label wider than the room runs past it (`docs/not-yet.md`).
#[must_use]
pub fn form_row<A>(label: &'static str, view: View<A>) -> View<A> {
    let (theme, follower) = host_theme("form row theme");
    row((
        follower,
        column((themed_words(label, row_label_look, theme)
            .named(label)
            .describe(Role::Text, label),))
        .style_from(theme, label_line_style),
        view,
    ))
    .style_from(theme, labelled_row_style)
}

/// A button of a form that does one thing, such as putting its settings back to their defaults.
///
/// It shows `label`, which it is described by, as a [`bar_button`] at the form's sizes, and takes presses while
/// `enabled`'s value is true, drawn faded and described as disabled while it is not. It sends `pressed` on the release
/// of a press, and on Return or Space while it has the focus. Its view is named `name`.
#[must_use]
pub fn form_button<A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    enabled: impl Property<bool> + Copy,
    pressed: A,
) -> View<A> {
    let (theme, follower) = host_theme_at_form_row_sizes("form button theme");
    let content = derived_for_kit("form button content", move || {
        theme.with(|theme| with_kit_fonts(|fonts| BarButtonContent::worded(fonts, label, theme)))
    });
    let button = bar_button(name, theme, content, false, enabled)
        .on_release(pressed.clone())
        .on_keys(presses_button, pressed);
    column((follower, button)).style(Style {
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

/// A row of a form that is one view across its whole width, between the side rooms, as tall as a row with a label,
/// such as a slider.
#[must_use]
pub fn form_row_across<A>(view: View<A>) -> View<A> {
    let (theme, follower) = host_theme("form row across theme");
    column((follower, view)).style_from(theme, row_across_style)
}

/// Lines of small words under a row of a form, such as [`form_words`] that say more about its value.
///
/// They lie one below another between the side rooms, [`crate::ControlSizes::form_title_gap`] apart and above the next
/// row.
#[must_use]
pub fn form_lines<A>(lines: impl Children<A>) -> View<A> {
    let (theme, follower) = host_theme("form lines theme");
    column((follower, column(lines).style_from(theme, lines_style)))
}

/// What a [`form_words`] says, which its colour shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormWordsKind {
    /// More about a value, in the secondary ink.
    Remark,
    /// What is wrong with a value, in the destructive colour.
    Problem,
}

/// One line of small words in a form, in the host's theme, described as a text of those words.
///
/// It takes the whole width of a column and is cut to it, ending in an ellipsis. Its view is named `name`.
#[must_use]
pub fn form_words<A>(
    name: &'static str,
    words: impl Property<String> + Copy,
    kind: impl Property<FormWordsKind>,
) -> View<A> {
    let (theme, follower) = host_theme("form words theme");
    let look = derived_for_kit("form words look", move || {
        let kind = kind.read_with(|kind| *kind);
        theme.with(|theme| TextLook {
            paragraph: theme.sizes.words,
            ink: match kind {
                FormWordsKind::Remark => theme.secondary_ink,
                FormWordsKind::Problem => theme.destructive,
            },
        })
    });
    column((follower, cut_text(look, words)))
        .named(name)
        .describe(Role::Text, words)
}
