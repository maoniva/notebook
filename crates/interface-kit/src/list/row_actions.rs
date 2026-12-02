use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use super::{List, ListRow};
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Picture, Role,
};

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
    /// The name of the control its [`ControlId`] carries, with the row's key as its part.
    pub control: &'static str,
    /// What it does, its label.
    pub label: String,
    /// What it shows.
    pub picture: Picture,
    /// When it shows.
    pub shows: RowActionShows,
    /// Whether it destroys something, so that its picture is in the destructive colour.
    pub destructive: bool,
}

impl List {
    pub(super) fn action_side(&self, action: &RowAction) -> f32 {
        let sizes = self.theme.sizes;
        f32::from(match action.shows {
            RowActionShows::Always => sizes.list_action_size,
            RowActionShows::OnHover => sizes.list_hover_action_size,
        })
    }

    pub(super) fn actions_room(&self, row: &ListRow) -> u16 {
        let gap = f32::from(self.theme.sizes.list_action_gap);
        let room: f32 = row
            .actions
            .iter()
            .map(|action| self.action_side(action) + gap)
            .sum();
        u16::try_from(geometry::whole_pixels_at_most(room).max(0)).unwrap_or(u16::MAX)
    }

    pub(super) fn action_shows(&self, row: usize, action: &RowAction) -> bool {
        match action.shows {
            RowActionShows::Always => true,
            RowActionShows::OnHover => self.hovered == Some(row),
        }
    }

    pub(super) fn action_rects(&self, row: usize) -> Vec<(usize, Rect)> {
        let (Some(rect), Some(built)) = (self.row_rect(row), self.built.get(&row)) else {
            return Vec::new();
        };
        let rect = self.moved_by_swipe(row, rect);
        let sizes = self.theme.sizes;
        let mut trailing = rect.origin.x + rect.size.width - f32::from(sizes.list_line_inset);
        let middle = rect.origin.y + rect.size.height / 2.0;
        let mut rects = Vec::new();
        for (index, action) in built.row.actions.iter().enumerate().rev() {
            let side = self.action_side(action);
            let left = trailing - side;
            if self.action_shows(row, action) {
                rects.push((
                    index,
                    Rect::new(
                        Point::new(left.round(), (middle - side / 2.0).round()),
                        Size::new(side, side),
                    ),
                ));
            }
            trailing = left - f32::from(sizes.list_action_gap);
        }
        rects.reverse();
        rects
    }

    pub(super) fn action_at(&self, row: usize, point: Point) -> Option<usize> {
        self.action_rects(row)
            .into_iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(index, _)| index)
    }

    pub(super) fn draw_actions(&self, row: usize, items: &mut DisplayList) {
        let Some(built) = self.built.get(&row) else {
            return;
        };
        let sizes = self.theme.sizes;
        for (index, rect) in self.action_rects(row) {
            let action = &built.row.actions[index];
            let held = self.held.is_some_and(|held| {
                held.row == row && held.action == Some(index) && held.pointer_over
            });
            let fill = if held {
                Some(self.theme.held_fill)
            } else if self.hovered_action == Some((row, index)) {
                Some(self.theme.hovered_fill)
            } else {
                None
            };
            if let Some(colour) = fill {
                items.push(DisplayItem::FillRoundedRect {
                    rect,
                    corner_radius: rect.size.width / 2.0,
                    colour,
                });
            }
            let picture_side = f32::from(match action.shows {
                RowActionShows::Always => sizes.list_action_picture_size,
                RowActionShows::OnHover => sizes.list_hover_action_picture_size,
            });
            let inset = (rect.size.width - picture_side) / 2.0;
            let picture_rect = Rect::new(
                Point::new(rect.origin.x + inset, rect.origin.y + inset),
                Size::new(picture_side, picture_side),
            );
            let colour = if action.destructive {
                self.theme.destructive
            } else {
                self.theme.ink
            };
            action.picture.draw(picture_rect, colour, items);
        }
    }

    pub(super) fn describe_actions(
        &self,
        (row, row_id, visible): (usize, ControlId, Rect),
        descriptions: &mut ControlDescriptions,
    ) {
        let Some(built) = self.built.get(&row) else {
            return;
        };
        for (index, rect) in self.action_rects(row) {
            let action = &built.row.actions[index];
            descriptions.push(ControlDescription {
                id: ControlId::new(action.control, built.row.key),
                parent: Some(row_id),
                role: Role::Button,
                label: action.label.clone(),
                value: None,
                rect: super::describing::clipped(rect, visible),
                states: ControlStates::NONE.with_if(ControlState::Destructive, action.destructive),
                place_in_set: None,
                problem: None,
            });
        }
    }
}
