use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{Fonts, ParagraphLayout, TextColours};

use crate::continuous_corner::continuous_corner_path;
use crate::one_line::{LineType, Weight, one_line};
use crate::{ControlSizes, Picture, Theme};

/// A row's lines and actions, laid out and drawn by [`ListRowLines`] and [`ListRowLook`]: a ready-made row look a
/// list's row views may use, as the note list's do. The kit's list itself takes any row data.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    /// The row's key, the same for as long as the row means the same thing.
    pub key: u64,
    /// Its first line, which is its label.
    pub first_line: String,
    /// Its second line, drawn below the first in the secondary ink.
    pub second_line: Option<String>,
    /// The buttons at its trailing end, in order from its leading side. Its lines give up their room to them.
    pub actions: Vec<RowAction>,
}

/// When a row's action shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowActionShows {
    /// Always, at the full size.
    Always,
    /// Only under a mouse while it is over the row, smaller; with a finger never.
    OnHover,
}

/// A button at a row's trailing end, such as the note list's delete.
#[derive(Clone, Debug, PartialEq)]
pub struct RowAction {
    /// What it does, its label.
    pub label: String,
    /// What it shows.
    pub picture: Picture,
    /// When it shows.
    pub shows: RowActionShows,
    /// Whether it destroys something, so that its picture is in the destructive colour.
    pub destructive: bool,
}

/// A list row's lines laid out at a row's width, cut with an ellipsis where they would reach its actions: the first
/// line plain and in bold, for the marked row, and the second.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRowLines {
    first: ParagraphLayout,
    first_marked: ParagraphLayout,
    second: Option<ParagraphLayout>,
}

impl ListRowLines {
    /// `row`'s lines laid out for a row `row_width` wide in `theme`.
    #[must_use]
    pub fn lay_out(row: &ListRow, row_width: f32, fonts: &mut Fonts, theme: &Theme) -> Self {
        let sizes = theme.sizes;
        let line_width = f32::from(sizes.list_line_inset).mul_add(-2.0, row_width);
        let line_width =
            u16::try_from(geometry::whole_pixels_at_most(line_width).max(1)).unwrap_or(u16::MAX);
        let room = line_width
            .saturating_sub(actions_room(&row.actions, &sizes))
            .max(1);
        let plain = LineType {
            style: sizes.list_first_line,
            weight: Weight::Plain,
        };
        let bold = LineType {
            weight: Weight::Bold,
            ..plain
        };
        let second = LineType {
            style: sizes.list_second_line,
            weight: Weight::Plain,
        };
        Self {
            first: one_line(fonts, &row.first_line, plain, room),
            first_marked: one_line(fonts, &row.first_line, bold, room),
            second: row
                .second_line
                .as_deref()
                .map(|text| one_line(fonts, text, second, room)),
        }
    }
}

/// How a row shows, for a list's row view that draws itself with the kit's ready-made row look.
#[derive(Clone, Copy, Debug)]
pub struct ListRowLook<'a> {
    /// The row's lines.
    pub lines: &'a ListRowLines,
    /// Whether it is the marked row, which lies on a fill with continuous corners and has its first line in bold.
    pub marked: bool,
    /// Whether it has an outline, as the row a menu was opened on has: the marked row's rounded rectangle, inside the
    /// row, with no fill.
    pub outlined: bool,
    /// The theme.
    pub theme: &'a Theme,
}

impl ListRowLook<'_> {
    /// Adds the row, of `size`, to a display list at its own origin: the marked row's fill, its outline,
    /// then its lines. The
    /// actions are left to views of their own, at [`list_row_action_places`].
    pub fn draw(&self, size: Size, display_list: &mut DisplayList) {
        let theme = self.theme;
        let sizes = theme.sizes;
        let rect = Rect::new(Point::new(0.0, 0.0), size);
        if self.marked {
            let radius = f32::from(sizes.list_marked_corner_radius);
            display_list.push(DisplayItem::FillPath {
                path: continuous_corner_path(rect, radius),
                colour: theme.marked_row_fill,
            });
        }
        if self.outlined {
            display_list.push(outline_inside(rect, theme));
        }
        let colours = |ink| TextColours {
            ink,
            highlight: theme.label_highlight,
        };
        let left = f32::from(sizes.list_line_inset);
        let first_top = f32::from(sizes.list_line_top);
        let first = if self.marked {
            &self.lines.first_marked
        } else {
            &self.lines.first
        };
        first.draw(
            Point::new(left, first_top),
            colours(theme.ink),
            display_list,
        );
        if let Some(second) = self.lines.second.as_ref() {
            let second_top = first_top
                + f32::from(sizes.list_first_line.line_height)
                + f32::from(sizes.list_line_gap);
            second.draw(
                Point::new(left, second_top),
                colours(theme.secondary_ink),
                display_list,
            );
        }
    }
}

fn outline_inside(row: Rect, theme: &Theme) -> DisplayItem {
    let width = f32::from(theme.sizes.list_row_outline_width);
    let middle_of_the_line = Rect::new(
        Point::new(row.origin.x + width / 2.0, row.origin.y + width / 2.0),
        Size::new(row.size.width - width, row.size.height - width),
    );
    let corner_radius = f32::from(theme.sizes.list_marked_corner_radius) - width / 2.0;
    DisplayItem::StrokePath {
        path: continuous_corner_path(middle_of_the_line, corner_radius),
        width,
        colour: theme.list_row_outline,
    }
}

fn action_side(action: &RowAction, sizes: &ControlSizes) -> f32 {
    f32::from(match action.shows {
        RowActionShows::Always => sizes.list_action_size,
        RowActionShows::OnHover => sizes.list_hover_action_size,
    })
}

fn actions_room(actions: &[RowAction], sizes: &ControlSizes) -> u16 {
    let gap = f32::from(sizes.list_action_gap);
    let room: f32 = actions
        .iter()
        .map(|action| action_side(action, sizes) + gap)
        .sum();
    u16::try_from(geometry::whole_pixels_at_most(room).max(0)).unwrap_or(u16::MAX)
}

/// Where each of a row's actions lies in a row of `size`, from its own origin, in the order of `actions`: at its
/// trailing end, the last action last, each centred on the row's middle.
#[must_use]
pub fn list_row_action_places(
    actions: &[RowAction],
    size: Size,
    sizes: &ControlSizes,
) -> Vec<Rect> {
    let mut trailing = size.width - f32::from(sizes.list_line_inset);
    let middle = size.height / 2.0;
    let mut places: Vec<Rect> = actions
        .iter()
        .rev()
        .map(|action| {
            let length = action_side(action, sizes);
            let left = trailing - length;
            trailing = left - f32::from(sizes.list_action_gap);
            Rect::new(
                Point::new(left.round(), (middle - length / 2.0).round()),
                Size::new(length, length),
            )
        })
        .collect();
    places.reverse();
    places
}

/// Adds a row's action, of `size`, to a display list at its own origin: a circle filled while a press holds it,
/// under its picture, in the destructive colour for an action that destroys something.
pub fn draw_list_row_action(
    action: &RowAction,
    size: Size,
    held: bool,
    theme: &Theme,
    display_list: &mut DisplayList,
) {
    if held {
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            corner_radius: size.width / 2.0,
            colour: theme.held_fill,
        });
    }
    let picture_side = f32::from(match action.shows {
        RowActionShows::Always => theme.sizes.list_action_picture_size,
        RowActionShows::OnHover => theme.sizes.list_hover_action_picture_size,
    });
    let inset = (size.width - picture_side) / 2.0;
    let colour = if action.destructive {
        theme.destructive
    } else {
        theme.ink
    };
    action.picture.draw(
        Rect::new(
            Point::new(inset, inset),
            Size::new(picture_side, picture_side),
        ),
        colour,
        display_list,
    );
}
