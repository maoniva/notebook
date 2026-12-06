use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{Fonts, ParagraphLayout, TextColours};

use super::drawing::tab_path;
use super::row_lines::build_row;
use super::{ListRow, RowAction, RowActionShows};
use crate::{ControlSizes, Theme};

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
        let built = build_row(row.clone(), room, fonts, theme);
        Self {
            first: built.first_line,
            first_marked: built.first_line_marked,
            second: built.second_line,
        }
    }
}

/// How a list's row shows, for a view of a row to draw it as a kit's list of rows of one height does.
#[derive(Clone, Copy, Debug)]
pub struct ListRowLook<'a> {
    /// The row's lines.
    pub lines: &'a ListRowLines,
    /// Whether it is the marked row, which has a border open on its trailing side and its first line in bold.
    pub marked: bool,
    /// Whether the pointer is over it, which fills it.
    pub hovered: bool,
    /// How far the list's trailing edge lies beyond the row's, where the marked row's border flares into it.
    pub trailing_beyond: f32,
    /// The paper under the list, which the marked row's border covers the list's trailing hairline with.
    pub paper: Colour,
    /// The theme.
    pub theme: &'a Theme,
}

impl ListRowLook<'_> {
    /// Adds the row, of `size`, to a display list at its own origin: the marked row's border, or the fill while the
    /// pointer is over it, then its lines. The actions are left to views of their own, at [`list_row_action_places`].
    pub fn draw(&self, size: Size, display_list: &mut DisplayList) {
        let theme = self.theme;
        let sizes = theme.sizes;
        let rect = Rect::new(Point::new(0.0, 0.0), size);
        let radius = f32::from(sizes.list_marked_corner_radius);
        if self.marked {
            self.draw_marked_border(rect, radius, display_list);
        } else if self.hovered {
            display_list.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: radius,
                colour: theme.hovered_fill,
            });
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

    fn draw_marked_border(&self, rect: Rect, radius: f32, display_list: &mut DisplayList) {
        let edge = f32::from(self.theme.sizes.row_edge_width);
        let trailing = rect.size.width + self.trailing_beyond;
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(trailing - edge, -radius),
                Size::new(edge, radius.mul_add(2.0, rect.size.height)),
            ),
            colour: self.paper,
        });
        let tab = Rect::new(
            Point::new(edge / 2.0, edge / 2.0),
            Size::new(trailing - edge, rect.size.height - edge),
        );
        display_list.push(DisplayItem::StrokePath {
            path: tab_path(tab, radius),
            width: edge,
            colour: self.theme.row_edge,
        });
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

/// Adds a row's action, of `size`, to a display list at its own origin: a circle filled while the pointer is over it,
/// under its picture, in the destructive colour for an action that destroys something.
pub fn draw_list_row_action(
    action: &RowAction,
    size: Size,
    hovered: bool,
    theme: &Theme,
    display_list: &mut DisplayList,
) {
    if hovered {
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            corner_radius: size.width / 2.0,
            colour: theme.hovered_fill,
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
