use drawing::DisplayList;
use geometry::{Insets, Point, Size};
use host_contract::HostState;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};
use text_layout::ParagraphLayout;

use crate::describing::Role;
use crate::theme::Theme;
use crate::view_tree::{
    Alignment, Children, DrawContext, Leaf, Length, Placing, Style, TextLook, View, column, leaf,
    row,
};
use crate::view_tree::{draw_line, lay_out_line, line_size};

struct FormWords {
    laid_out: Derived<ParagraphLayout>,
    look: Derived<TextLook>,
}

impl FormWords {
    fn new(words: String, look: fn(&Theme) -> TextLook, theme: Reactive<Theme>) -> Self {
        let look = derived_for_kit("form words look", move || theme.with(look));
        Self {
            laid_out: derived_for_kit("form words layout", move || {
                look.with(|look| lay_out_line(&words, look.paragraph))
            }),
            look,
        }
    }
}

impl<A> Leaf<A> for FormWords {
    fn measure(&self) -> Size {
        self.laid_out.with(line_size)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let ink = self.look.with(|look| look.ink);
        self.laid_out
            .with(|layout| draw_line(layout, ink, display_list));
    }
}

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

fn form_words<A>(words: &str, look: fn(&Theme) -> TextLook, theme: Reactive<Theme>) -> View<A> {
    leaf("form words", FormWords::new(words.to_owned(), look, theme))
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
    sizes.control_size = theme.sizes.choice_height;
    sizes.segment_track_height = theme.sizes.choice_height;
    sizes.segment_width = theme.sizes.choice_segment_width;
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
        column((form_words(title, group_title_look, theme),)).style_from(theme, title_style);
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
        column((form_words(label, row_label_look, theme)
            .named(label)
            .describe(Role::Text, label),))
        .style_from(theme, label_line_style),
        view,
    ))
    .style_from(theme, labelled_row_style)
}

/// A row of a form that is one view across its whole width, between the side rooms, as tall as a row with a label,
/// such as a slider.
#[must_use]
pub fn form_row_across<A>(view: View<A>) -> View<A> {
    let (theme, follower) = host_theme("form row across theme");
    column((follower, view)).style_from(theme, row_across_style)
}
