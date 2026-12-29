use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{Haptic, PointerEvent};
use reactive_values::Reactive;

use crate::describing::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
    clipped_to,
};
use crate::view_tree::node::Node;
use crate::view_tree::node::rows::NodeList;
use crate::view_tree::row_swipe::{RowMoved, RowSwiping};
use crate::view_tree::sent::Sent;

/// The view a press at a point goes to.
pub struct PressTarget<'tree, A> {
    pub path: u64,
    pub action: &'tree Sent<A>,
    pub haptic: Option<Haptic>,
    pub is_row: bool,
    pub held: Option<Reactive<bool>>,
}

impl<A> NodeList<A> {
    /// The list's swipe of a row by a finger.
    pub fn swiping(&self) -> &RowSwiping {
        &self.parts.swiping
    }

    /// Starts following the finger of `pointer`, down on the row of `key`, as a swipe once it leans into one, when the
    /// list's rows can be swiped now.
    pub fn begin_swipe(&self, key: u64, pointer: &PointerEvent) {
        self.parts.swiping.forget_unstarted();
        let Some(swipe) = &self.parts.swipe else {
            return;
        };
        let Some(index) = self.parts.source.index_of(key).filter(|_| (swipe.swipes)()) else {
            return;
        };
        let sizes = self.parts.sizes.sizes();
        let row = Rect::new(
            Point::new(sizes.side_inset, pixels_from_f64(sizes.row_top(index))),
            Size::new(0.0, sizes.row_height),
        );
        self.parts.swiping.begin(key, row, pointer);
    }

    /// The action a swipe of the row of `key` sends.
    pub fn swipe_action(&self, key: u64) -> Option<Sent<A>> {
        self.parts.swipe.as_ref().map(|swipe| (swipe.action)(key))
    }

    /// Adds the description of the picture a swipe uncovers, as text, a part of its row, in the app area, for a list
    /// whose content lies at `content_origin` there, clipped to `region`.
    pub fn describe_swipe(
        &self,
        content_origin: Point,
        region: Rect,
        descriptions: &mut ControlDescriptions,
    ) {
        let RowMoved(Some(shown)) = self.parts.swiping.shown().get_untracked_for_kit() else {
            return;
        };
        let Some(place) = shown.picture_place() else {
            return;
        };
        let rect = Rect::new(
            Point::new(
                content_origin.x + place.origin.x,
                content_origin.y + place.origin.y,
            ),
            place.size,
        );
        descriptions.push(ControlDescription {
            id: ControlId::new("list swipe", shown.key),
            parent: Some(ControlId::new(self.parts.source.list_name(), shown.key)),
            role: Role::Text,
            label: shown.label.to_owned(),
            value: None,
            rect: clipped_to(rect, region),
            states: ControlStates::NONE.with_if(ControlState::Destructive, shown.armed),
            place_in_set: None,
            steps: None,
            problem: None,
        });
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The list under `point`, by its path, and its row there: the topmost list's, the innermost first, unless a view
    /// over the list takes the pointer there.
    pub fn list_row_at(&self, point: Point) -> Option<(u64, u64)> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        for child in self.children.iter().rev() {
            if let Some(hit) = child.list_row_at(point) {
                return Some(hit);
            }
            if child.takes_pointer_at(point) {
                break;
            }
        }
        self.list.as_ref()?;
        Some((self.path, self.row_at(point)?))
    }

    /// The list of the path `path`.
    pub fn list_of_path(&self, path: u64) -> Option<&NodeList<A>> {
        if self.path == path {
            return self.list.as_ref();
        }
        self.children
            .iter()
            .find_map(|child| child.list_of_path(path))
    }

    /// The topmost view under `point` that takes a press: its path, its action, the haptic it plays with it,
    /// whether it is a list's row itself, and its held value.
    pub fn press_target_at(&self, point: Point) -> Option<PressTarget<'_, A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_target_at(point))
            .or_else(|| {
                self.press.as_ref().map(|press| PressTarget {
                    path: self.path,
                    action: &press.action,
                    haptic: self.press_taking.haptic,
                    is_row: self.row_key.is_some(),
                    held: self.held,
                })
            })
    }
}
