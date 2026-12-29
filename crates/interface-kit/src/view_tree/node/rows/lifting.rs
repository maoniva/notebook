use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Vector};
use reactive_values::Readable;

use crate::view_tree::node::Node;
use crate::view_tree::node::rows::{NodeList, NodeRows};

impl<A> NodeRows<A> {
    /// The row the platform shows lifted from the list, which the list leaves out of what it draws.
    pub fn lifted_row(&self) -> Option<u64> {
        self.lifted.get_untracked_for_kit()
    }
}

impl<A> NodeList<A> {
    /// Leaves the row of `key` out of what the list draws, or none, while the platform shows it lifted from the list.
    pub fn leave_out_lifted(&self, key: Option<u64>) {
        if self.parts.lifted.is_live() {
            self.parts.lifted.set(key);
        }
    }

    /// Whether a row of `key` is among the list's rows.
    pub fn has_row(&self, key: u64) -> bool {
        self.parts.source.index_of(key).is_some()
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Where the mounted row of `key` in the list of the path `list` was drawn last or would have been.
    pub fn place_of_row(&self, list: u64, key: u64) -> Option<Rect> {
        let row = self.node_of_path(list)?.row_of_key(key)?;
        Some(row.drawn_rect())
    }

    /// Where that row lies, and what it draws with the views inside it, from its own top left corner.
    pub fn picture_of_row(&self, list: u64, key: u64) -> Option<(Rect, Group)> {
        let row = self.node_of_path(list)?.row_of_key(key)?;
        Some((row.drawn_rect(), row.picture()))
    }

    fn node_of_path(&self, path: u64) -> Option<&Self> {
        if self.path == path {
            return Some(self);
        }
        self.children
            .iter()
            .find_map(|child| child.node_of_path(path))
    }

    fn row_of_key(&self, key: u64) -> Option<&Self> {
        if self.row_key == Some(key) {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.row_of_key(key))
    }

    fn picture(&self) -> Group {
        let mut items = self.drawing.get();
        let mut inside = DisplayList::new();
        for child in &self.children {
            let offset = Vector::new(
                child.drawn_place.x - self.drawn_place.x,
                child.drawn_place.y - self.drawn_place.y,
            );
            inside.push(DisplayItem::Group(child.picture().moved(offset)));
        }
        if self.clips_children() {
            items.push(DisplayItem::Clip {
                rect: Rect::new(Point::new(0.0, 0.0), self.rect.size),
                corner_radius: self.clip_corner_radius(),
                items: inside,
            });
        } else {
            items.push_all_of(&inside);
        }
        self.layering.with_group_numbers(items)
    }
}
