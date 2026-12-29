use std::cell::RefCell;
use std::collections::HashMap;

use geometry::Point;
use reactive_values::{Reactive, ValueData, scope};

use crate::view_tree::list::{ListRows, RowSource};
use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

pub(super) struct KeyedRows<A, D, P, S> {
    pub(super) name: &'static str,
    pub(super) rows: S,
    pub(super) row: ListRows<A, D, P>,
    pub(super) data: RefCell<HashMap<u64, Reactive<D>>>,
}

impl<A, D, P, S> RowSource<A> for KeyedRows<A, D, P, S>
where
    A: 'static,
    D: Clone + PartialEq + ValueData + 'static,
    P: Copy + 'static,
    S: Property<Vec<D>>,
{
    fn list_name(&self) -> &'static str {
        self.name
    }

    fn count(&self) -> usize {
        self.rows.read_with(Vec::len)
    }

    fn key_at(&self, index: usize) -> u64 {
        self.rows.read_with(|rows| (self.row.key_of)(&rows[index]))
    }

    fn index_of(&self, key: u64) -> Option<usize> {
        self.rows
            .read_with(|rows| rows.iter().position(|row| (self.row.key_of)(row) == key))
    }

    fn set_up_row(&self, index: usize) -> View<A> {
        let row_data = self.rows.read_with(|rows| rows[index].clone());
        let key = (self.row.key_of)(&row_data);
        let (mut view, owner) = scope(format!("{} row {key}", self.name), || {
            let data = Reactive::new("row data", row_data);
            self.data.borrow_mut().insert(key, data);
            (self.row.set_up)(key, data, self.row.props)
        });
        view.scope_owners.push(owner);
        view
    }

    fn write_row_data(&self, index: usize, key: u64) {
        let data = self.data.borrow().get(&key).copied();
        if let Some(data) = data {
            data.set(self.rows.read_with(|rows| rows[index].clone()));
        }
    }

    fn forget_row(&self, key: u64) {
        self.data.borrow_mut().remove(&key);
    }

    fn press(&self, key: u64) -> Option<Sent<A>> {
        self.row.on_press.map(|press| Sent::Action(press(key)))
    }

    fn menu(&self, key: u64, at: Point) -> Option<Sent<A>> {
        self.row.on_menu.map(|menu| Sent::Action(menu(key, at)))
    }
}
