use geometry::Point;

use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// Shows each view shown while its row is hovered whose row the pointer at `point` is over, and hides every other.
    /// At each level the pointer is over the topmost child that takes it there, or the topmost child under it where
    /// none does.
    pub fn show_views_of_hovered_row(&self, point: Option<Point>) {
        self.show_views_of_hovered_row_within(point, false);
    }

    fn show_views_of_hovered_row_within(&self, point: Option<Point>, row_hovered: bool) {
        let left = point.is_none() && self.holds.only_plain_views && !row_hovered;
        if self.last_walk.left_by_pointer.replace(left) && left {
            return;
        }
        let under =
            point.filter(|point| self.rect.contains(*point) && !self.reach.is_out_of_reach());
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
            child.show_views_of_hovered_row_within(
                under.filter(|_| topmost == Some(index)),
                row_hovered,
            );
        }
    }
}
