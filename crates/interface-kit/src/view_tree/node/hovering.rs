use std::cell::Cell;

use geometry::Point;

use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// Marks hovered the views under `point`, at each level the topmost child that takes the pointer there, or the
    /// topmost child under it where none does, and every other view not hovered.
    /// A view shown while its row is hovered shows while the pointer is over the row it is in, `row_hovered`.
    pub fn set_hovered(&self, point: Option<Point>, row_hovered: bool) {
        let left = point.is_none() && self.holds.only_plain_views && !row_hovered;
        if self.last_walk.left_by_pointer.replace(left) && left {
            return;
        }
        let under =
            point.filter(|point| self.rect.contains(*point) && !self.reach.is_out_of_reach());
        self.mark_hovered(under.is_some());
        self.set_awaits_hover(false);
        let row_hovered = if self.row_key.is_some() {
            under.is_some()
        } else {
            row_hovered
        };
        if let Some(shown) = self.hover_shown {
            shown.set(row_hovered);
        }
        let topmost = under.and_then(|point| {
            self.children
                .iter()
                .rposition(|child| child.takes_pointer_at(point))
                .or_else(|| {
                    self.children.iter().rposition(|child| {
                        child.rect.contains(point) && !child.reach.is_out_of_reach()
                    })
                })
        });
        for (index, child) in self.children.iter().enumerate() {
            child.set_hovered(under.filter(|_| topmost == Some(index)), row_hovered);
        }
    }

    pub(super) fn mark_hovered(&self, hovered: bool) {
        if self.last_walk.hovered.replace(hovered) != hovered {
            self.hovered.set(hovered);
        }
    }

    fn awaits_hover(&self) -> bool {
        (self.shown_when.as_ref())
            .and_then(|shown_when| shown_when.awaits_hover.as_ref())
            .is_some_and(Cell::get)
    }

    pub(super) fn set_awaits_hover(&self, awaits: bool) {
        if let Some(shown_when) = &self.shown_when
            && let Some(awaits_hover) = &shown_when.awaits_hover
        {
            awaits_hover.set(awaits);
        }
    }

    /// Whether a view under `point` that hovers what it shows as it shows it has shown it since the pointer last
    /// hovered the views.
    pub fn shows_views_unhovered_at(&self, point: Point) -> bool {
        if self.holds.only_plain_views {
            return false;
        }
        self.rect.contains(point)
            && (self.awaits_hover()
                || self
                    .children
                    .iter()
                    .any(|child| child.shows_views_unhovered_at(point)))
    }
}
