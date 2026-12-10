use geometry::Point;
use host_contract::{Haptic, PointerKind};
use reactive_values::Reactive;

use crate::view_tree::node::Node;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{FingerPresses, PressSends};

/// What a press of the pointer on a view does: the action it sends, the haptic it plays with it, and the view's held
/// value, which the press sets until the pointer lets go, when it sends its action, and where the view is.
pub struct ViewPress<'tree, A> {
    pub action: &'tree Sent<A>,
    pub haptic: Option<Haptic>,
    pub held: Reactive<bool>,
    pub sends: PressSends,
    pub path: u64,
    /// Whether the view takes its press now.
    pub enabled: bool,
}

impl<A: Clone + 'static> Node<A> {
    /// The press of the topmost view under `point` that takes one, or for a finger on a view that shares its presses
    /// out by column, of the view in whose column the point is.
    pub fn press_at(&self, point: Point, kind: PointerKind) -> Option<ViewPress<'_, A>> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        if self.shares_presses_by_column(kind)
            && let Some(nearest) = self.view_in_whose_column(point)
        {
            return nearest.own_press();
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_at(point, kind))
            .or_else(|| self.own_press())
    }

    /// Whether a pointer of `kind` at `point` is over the view at `path` as its press counts it, or `None` when that
    /// view is not in the tree or not shown.
    pub fn press_of_path_is_over(
        &self,
        path: u64,
        point: Point,
        kind: PointerKind,
    ) -> Option<bool> {
        if self.is_hidden() {
            return None;
        }
        if self.path == path {
            return Some(self.rect.contains(point));
        }
        let over = self
            .children
            .iter()
            .find_map(|child| child.press_of_path_is_over(path, point, kind))?;
        if !self.shares_presses_by_column(kind) {
            return Some(over);
        }
        Some(
            self.rect.contains(point)
                && self
                    .view_in_whose_column(point)
                    .is_some_and(|nearest| nearest.path == path),
        )
    }

    /// Whether the view at `path`, in this view's subtree, is disabled.
    pub fn view_of_path_is_disabled(&self, path: u64) -> bool {
        (self.path == path && !self.is_enabled())
            || self
                .children
                .iter()
                .any(|child| child.view_of_path_is_disabled(path))
    }

    pub(super) fn is_enabled(&self) -> bool {
        self.press_taking
            .enabled_from
            .as_ref()
            .is_none_or(|enabled| enabled())
    }

    fn own_press(&self) -> Option<ViewPress<'_, A>> {
        self.press
            .as_ref()
            .zip(self.held)
            .map(|(press, held)| ViewPress {
                action: &press.action,
                haptic: self.press_taking.haptic,
                held,
                sends: press.sends_when,
                path: self.path,
                enabled: self.is_enabled(),
            })
    }

    fn shares_presses_by_column(&self, kind: PointerKind) -> bool {
        kind == PointerKind::Finger
            && self.press_taking.finger_presses == FingerPresses::InTheNearestColumn
    }

    fn view_in_whose_column(&self, point: Point) -> Option<&Self> {
        let mut pressed = Vec::new();
        for child in &self.children {
            child.gather_views_taking_presses(&mut pressed);
        }
        let last = pressed.len().checked_sub(1)?;
        let column = pressed
            .windows(2)
            .position(|pair| {
                let (left, right) = (pair[0].rect, pair[1].rect);
                point.x < f32::midpoint(left.origin.x + left.size.width, right.origin.x)
            })
            .unwrap_or(last);
        Some(pressed[column])
    }

    fn gather_views_taking_presses<'tree>(&'tree self, pressed: &mut Vec<&'tree Self>) {
        if self.is_hidden() {
            return;
        }
        if self.press.is_some() {
            pressed.push(self);
            return;
        }
        for child in &self.children {
            child.gather_views_taking_presses(pressed);
        }
    }
}
