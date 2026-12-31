use geometry::Point;

use crate::view_tree::node::Node;

/// What a search for the topmost view at a point comes to in one view and the views inside it.
pub enum TopmostAt<T> {
    /// It is found.
    Found(T),
    /// It is not there, and one of the views declares a gesture there, so what lies behind them takes no part.
    BehindAGesture,
    /// It is not there.
    Nothing,
}

impl<T> TopmostAt<T> {
    /// What was found.
    pub fn found(self) -> Option<T> {
        match self {
            Self::Found(found) => Some(found),
            Self::BehindAGesture | Self::Nothing => None,
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn search_topmost_at<'tree, T>(
        &'tree self,
        point: Point,
        own: &impl Fn(&'tree Self) -> Option<T>,
    ) -> TopmostAt<T> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return TopmostAt::Nothing;
        }
        self.search_inside_and_own(|child| child.search_topmost_at(point, own), || own(self))
    }

    pub(super) fn search_inside_and_own<'tree, T>(
        &'tree self,
        inside: impl Fn(&'tree Self) -> TopmostAt<T>,
        own: impl FnOnce() -> Option<T>,
    ) -> TopmostAt<T> {
        let mut is_behind = self.gestures.is_some();
        for child in self.children.iter().rev() {
            match inside(child) {
                TopmostAt::Nothing => {}
                TopmostAt::BehindAGesture => {
                    is_behind = true;
                    break;
                }
                found @ TopmostAt::Found(_) => return found,
            }
        }
        match own() {
            Some(found) => TopmostAt::Found(found),
            None if is_behind => TopmostAt::BehindAGesture,
            None => TopmostAt::Nothing,
        }
    }
}
