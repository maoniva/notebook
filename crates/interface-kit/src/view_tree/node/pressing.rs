use geometry::{Point, Rect};
use host_contract::Haptic;
use reactive_values::Reactive;

use crate::view_tree::node::Node;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::PressSends;

/// What a press of the pointer on a view does: the action it sends, the haptic it plays with it, and the view's held
/// value, which the press sets until the pointer lets go, when it sends its action, and where the view is.
pub struct ViewPress<'tree, A> {
    pub action: &'tree Sent<A>,
    pub haptic: Option<Haptic>,
    pub held: Reactive<bool>,
    pub sends: PressSends,
    pub path: u64,
}

impl<A: Clone + 'static> Node<A> {
    /// The press of the topmost view under `point` that takes one: the children from the last, then this view.
    pub fn press_at(&self, point: Point) -> Option<ViewPress<'_, A>> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_at(point))
            .or_else(|| {
                self.press
                    .as_ref()
                    .zip(self.held)
                    .map(|(press, held)| ViewPress {
                        action: &press.action,
                        haptic: self.haptic_on_press,
                        held,
                        sends: press.sends_when,
                        path: self.path,
                    })
            })
    }

    /// Where the view of the path `path` shows in the app area, cut to the views around it that clip it, while it is
    /// mounted and not hidden, or `None` where none of it shows.
    pub fn shown_rect_of_path(&self, path: u64) -> Option<Rect> {
        if self.is_hidden() {
            return None;
        }
        if self.path == path {
            return self.rect.overlap(self.shown_area);
        }
        self.children
            .iter()
            .find_map(|child| child.shown_rect_of_path(path))
    }
}
