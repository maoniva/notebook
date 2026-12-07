use std::collections::HashMap;
use std::rc::Rc;

use reactive_values::Readable;

use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::node::rows::check_row_key;
use crate::view_tree::node::{Layouts, Mounting, Node};

/// What a node that holds a view for each item by key keeps.
pub struct NodeKeyed<A> {
    pub(super) source: Rc<dyn crate::view_tree::list::RowSource<A>>,
    pub(super) keys: reactive_values::Derived<Vec<u64>>,
}

impl<A> NodeKeyed<A> {
    pub fn new(parts: KeyedParts<A>) -> Self {
        Self {
            source: parts.source,
            keys: parts.keys,
        }
    }

    /// Whether the items changed after the stamp `stamp`.
    pub fn changed_after(&self, stamp: u64) -> bool {
        self.keys.newest_read_stamp() > stamp
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Keeps a view for each item by key: the views of keys still there, with their items written, a view set up
    /// for each new key, and the views of keys gone dropped.
    pub(super) fn update_keyed_views(&mut self, layouts: &mut Layouts, mounting: Mounting) {
        let Some(keyed) = &self.keyed else {
            return;
        };
        let source = Rc::clone(&keyed.source);
        let keys = keyed.keys.get();
        let mut kept: HashMap<u64, Self> = self
            .children
            .drain(..)
            .filter_map(|view| view.row_key.map(|key| (key, view)))
            .collect();
        let mut placed: Vec<(usize, Self)> = Vec::with_capacity(keys.len());
        for (index, key) in keys.into_iter().enumerate() {
            check_row_key(source.list_name(), key, &placed);
            let view = kept
                .remove(&key)
                .unwrap_or_else(|| self.mount_row(&source, index, key, mounting));
            source.write_row_data(index, key);
            placed.push((index, view));
        }
        for (key, gone) in kept {
            source.forget_row(key);
            gone.forget_layout(layouts, &mut self.removed_scroller_requests);
        }
        self.children = placed.into_iter().map(|(_, view)| view).collect();
    }
}
