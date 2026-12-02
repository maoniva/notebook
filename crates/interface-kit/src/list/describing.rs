use geometry::{Point, Rect, Size};

use super::List;
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, PlaceInSet,
    Role,
};

impl List {
    /// Adds itself, inside `parent`, as a [`Role::List`], `Focused` while it has the keyboard's focus, and each row
    /// that is built as a [`Role::ListRow`]: its first line as its label, its second as its value, its place among
    /// all the rows, `Marked` for the marked row and `Focused` for the row the keys are on.
    pub fn describe(&self, parent: Option<ControlId>, descriptions: &mut ControlDescriptions) {
        let Some(visible) = self.visible() else {
            return;
        };
        descriptions.push(ControlDescription {
            id: self.id,
            parent,
            role: Role::List,
            label: self.label.clone(),
            value: None,
            rect: visible,
            states: ControlStates::NONE.with_if(ControlState::Focused, self.focused),
            place_in_set: None,
            problem: None,
        });
        let count = self.row_count();
        for (&row, built) in &self.built {
            let Some(rect) = self.row_rect(row) else {
                continue;
            };
            let states = ControlStates::NONE
                .with_if(ControlState::Marked, self.marked == Some(row))
                .with_if(
                    ControlState::Focused,
                    self.focused && self.keys_on == Some(row),
                );
            let row_id = ControlId::new(self.id.control, built.row.key);
            descriptions.push(ControlDescription {
                id: row_id,
                parent: Some(self.id),
                role: Role::ListRow,
                label: built.row.first_line.clone(),
                value: built.row.second_line.clone(),
                rect: clipped(self.moved_by_swipe(row, rect), visible),
                states,
                place_in_set: Some(PlaceInSet {
                    number: row + 1,
                    count,
                }),
                problem: None,
            });
            self.describe_swipe_picture((row, row_id, visible), descriptions);
            self.describe_actions((row, row_id, visible), descriptions);
        }
    }
}

pub fn clipped(rect: Rect, visible: Rect) -> Rect {
    rect.overlap(visible).unwrap_or_else(|| {
        let top = rect
            .origin
            .y
            .clamp(visible.origin.y, visible.origin.y + visible.size.height);
        Rect::new(
            Point::new(rect.origin.x, top),
            Size::new(rect.size.width, 0.0),
        )
    })
}
