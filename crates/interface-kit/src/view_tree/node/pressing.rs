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
    pub rect: Rect,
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
                        action: &press.sent,
                        haptic: self.haptic_on_press,
                        held,
                        sends: press.sends,
                        rect: self.rect,
                    })
            })
    }
}
