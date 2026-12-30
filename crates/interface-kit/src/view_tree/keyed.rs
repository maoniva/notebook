use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use reactive_values::{Derived, ValueData, derived_for_kit};

use crate::view_tree::keyed_rows::KeyedRows;
use crate::view_tree::list::{ListRows, RowSource};
use crate::view_tree::property::Property;
use crate::view_tree::style::Style;
use crate::view_tree::view::View;

/// What the kit keeps of a view that holds a view for each item by key: where the items come from, and their keys,
/// a derived value read so that a change of the items lays the views out again.
pub struct KeyedParts<A> {
    pub(crate) source: Rc<dyn RowSource<A>>,
    pub(crate) keys: Derived<Vec<u64>>,
}

impl<A> KeyedParts<A> {
    /// Whether the items changed after the stamp `stamp`.
    pub fn changed_after(&self, stamp: u64) -> bool {
        self.keys.newest_read_stamp() > stamp
    }
}

/// A view holding a view for each item of a property's list, by key, in the list's order, each laid out by its own
/// style among the others, as a view placed by the app's model is.
///
/// Each item's view is set up as a list's row is, by `row`'s `set_up`, given its key, a reactive value of its item
/// that this view writes and `row`'s props, in a scope of its own named after `name` and the key, kept while an item
/// of that key stays and dropped when it goes. A view is named after `name`, `row` and its key, so an item that moves
/// or changes only in what its view does not draw draws nothing again. A press on an item's view sends `row`'s
/// `on_press` unless a view inside it takes the press; `on_menu` is a list's alone and is not used here.
#[must_use]
pub fn views_by_key<A, D, P>(
    name: &'static str,
    items: impl Property<Vec<D>>,
    row: ListRows<A, D, P>,
) -> View<A>
where
    A: 'static,
    D: Clone + PartialEq + ValueData + 'static,
    P: Copy + 'static,
{
    let source: Rc<dyn RowSource<A>> = Rc::new(KeyedRows {
        name,
        rows: items,
        row,
        data: RefCell::new(HashMap::new()),
    });
    let read = Rc::clone(&source);
    let keys = derived_for_kit(name, move || {
        (0..read.count()).map(|index| read.key_at(index)).collect()
    });
    let mut view = View::new("views by key", Style::COLUMN, Vec::new());
    view.keyed = Some(KeyedParts { source, keys });
    view
}
