use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::{HeldRow, HeldRowId, HeldRows};

use crate::theme::Theme;
use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn platform_lifts_held_rows(&self) -> bool {
        self.host_state
            .state()
            .is_some_and(|state| state.abilities.held_rows == HeldRows::LiftedByPlatform)
    }

    pub(super) fn row_under_a_finger(&self) -> Option<HeldRow> {
        let id = self.row_under_a_still_finger()?;
        let (rect, picture) = self.tree.picture_of_row(id.list, id.row)?;
        let theme = Theme::for_host(self.host_state.state()?);
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), rect.size),
            colour: theme.panel_fill,
        });
        display_list.push(DisplayItem::Group(picture));
        Some(HeldRow {
            id,
            rect,
            corner_radius: f32::from(theme.sizes.list_marked_corner_radius),
            display_list,
        })
    }

    pub(super) fn lift_held_row(&mut self, id: HeldRowId, at: Point) -> bool {
        self.let_go_of_row_hold();
        let Some(list) = self
            .tree
            .list_of_path(id.list)
            .filter(|list| list.has_row(id.row))
        else {
            return false;
        };
        let Some(action) = list.menu(id.row, at) else {
            return false;
        };
        list.leave_out_lifted(Some(id.row));
        self.lifted_row = Some(id);
        self.requests.send(action);
        true
    }

    pub(super) fn put_lifted_row_back(&mut self) -> bool {
        let Some(id) = self.lifted_row.take() else {
            return false;
        };
        if let Some(list) = self.tree.list_of_path(id.list) {
            list.leave_out_lifted(None);
        }
        true
    }
}
