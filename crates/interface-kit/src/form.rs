use drawing::DisplayList;
use geometry::{Insets, Point, Size, pixels_from_whole_u32};
use host_contract::HostState;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};
use text_layout::{Paragraph, ParagraphLayout, TextColours};

use crate::describing::Role;
use crate::theme::Theme;
use crate::view_tree::{
    Alignment, Children, DrawContext, Leaf, Length, Placing, Style, View, column, leaf, row,
    with_kit_fonts,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormWordsKind {
    GroupTitle,
    RowLabel,
}

struct FormWords {
    laid_out: Derived<ParagraphLayout>,
    theme: Reactive<Theme>,
    kind: FormWordsKind,
}

impl FormWords {
    fn new(words: String, kind: FormWordsKind, theme: Reactive<Theme>) -> Self {
        Self {
            laid_out: derived_for_kit("form words layout", move || {
                let paragraph = theme.with(|theme| match kind {
                    FormWordsKind::GroupTitle => theme.sizes.words,
                    FormWordsKind::RowLabel => theme.sizes.label,
                });
                with_kit_fonts(|fonts| {
                    fonts.lay_out_paragraph(Paragraph::plain(&words, paragraph), u16::MAX)
                })
            }),
            theme,
            kind,
        }
    }
}

impl<A> Leaf<A> for FormWords {
    fn measure(&self) -> Size {
        self.laid_out.with(|layout| {
            Size::new(
                layout.width().ceil(),
                pixels_from_whole_u32(layout.height()),
            )
        })
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let ink = self.theme.with(|theme| match self.kind {
            FormWordsKind::GroupTitle => theme.secondary_ink,
            FormWordsKind::RowLabel => theme.ink,
        });
        let colours = TextColours {
            ink,
            highlight: ink,
        };
        self.laid_out
            .with(|layout| layout.draw(Point::new(0.0, 0.0), colours, display_list));
    }

    fn follow_host(&self, state: &HostState) {
        self.theme.set(Theme::for_host(state));
    }
}

fn form_words<A>(words: &str, kind: FormWordsKind, theme: Reactive<Theme>) -> View<A> {
    leaf("form words", FormWords::new(words.to_owned(), kind, theme))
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
/// It is described as a group labelled by its title and named by it, so that no other view of the app is named
/// `title`. A row that shows only while a property is true is a [`crate::shown_when`] that sets up one,
/// which takes no room and is not described while hidden.
#[must_use]
pub fn form_group<A>(title: &'static str, rows: impl Children<A>) -> View<A> {
    let theme = Reactive::new_for_kit("form group theme", Theme::LIGHT);
    let title_view = column((form_words(title, FormWordsKind::GroupTitle, theme),))
        .style_from(theme, title_style);
    let mut children = vec![title_view];
    children.extend(rows.into_views());
    column(children).named(title).describe(Role::Group, title)
}

/// A row of a form: `label` at the leading side and `view` at the trailing side.
///
/// The label is described as words and named by them, so that no other view of the app is named `label`. The row is a
/// line
/// [`crate::ControlSizes::form_row_height`] tall with [`crate::ControlSizes::form_side_room`] at each side. A view
/// that does not fit beside its label goes below it, at the leading side.
#[must_use]
pub fn form_row<A>(label: &'static str, view: View<A>) -> View<A> {
    let theme = Reactive::new_for_kit("form row theme", Theme::LIGHT);
    row((
        column((form_words(label, FormWordsKind::RowLabel, theme)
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
    let theme = Reactive::new_for_kit("form row theme", Theme::LIGHT);
    column((
        form_words("", FormWordsKind::RowLabel, theme).style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            width: Length::Fixed(0.0),
            height: Length::Fixed(0.0),
            ..Style::COLUMN
        }),
        view,
    ))
    .style_from(theme, row_across_style)
}
