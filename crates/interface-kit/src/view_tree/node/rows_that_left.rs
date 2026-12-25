use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use drawing::Group;
use geometry::Rect;
use reactive_values::revision;

use crate::view_tree::layer::LayerTotals;
use crate::view_tree::node::Node;

#[derive(Default)]
struct LastDrawings {
    of_rows_just_left: HashMap<usize, Group>,
    fingerprints: HashMap<usize, u64>,
}

impl LastDrawings {
    fn keep_only_fingerprints(&mut self) {
        let just_left = self.of_rows_just_left.drain();
        (self.fingerprints)
            .extend(just_left.map(|(row_number, group)| (row_number, group.fingerprint())));
    }

    fn show_another_drawing_than(&self, row_number: usize, group: &Group) -> bool {
        (self.of_rows_just_left.get(&row_number))
            .map(Group::fingerprint)
            .or_else(|| self.fingerprints.get(&row_number).copied())
            .is_some_and(|last_drawn| last_drawn != group.fingerprint())
    }

    fn forget_all(&mut self) {
        self.of_rows_just_left.clear();
        self.fingerprints.clear();
    }
}

/// What a list keeps of the rows that were set up and have left: where those that left since the last frame lay, and
/// what the last row to leave each place drew there, which a renderer may still keep an image of. Of a drawing it keeps
/// a fingerprint, worked out only once the list's layer is drawn, since a frame that raises the content number, as one
/// that shows other rows, has them all forgotten: worked out as the rows left, they made switching notebooks take 0.4%
/// more instructions.
#[derive(Default)]
pub struct RowsThatLeft {
    covered_since_drawn: RefCell<Vec<Rect>>,
    last_drawings: RefCell<LastDrawings>,
}

impl RowsThatLeft {
    /// What each row that left the list since the last frame was drawn covered in the list's layer there.
    pub fn take_covered_since_drawn(&self) -> Vec<Rect> {
        self.covered_since_drawn.take()
    }

    /// Lets go of the drawings of the rows that left since the last frame, but for their fingerprints.
    pub fn keep_only_fingerprints(&self) {
        self.last_drawings.borrow_mut().keep_only_fingerprints();
    }

    /// Forgets what the rows that left drew.
    pub fn forget_drawings(&self) {
        self.last_drawings.borrow_mut().forget_all();
    }

    fn note_left(&self, row_number: usize, covered: Option<Rect>, group: &Group) {
        self.covered_since_drawn.borrow_mut().extend(covered);
        (self.last_drawings.borrow_mut().of_rows_just_left).insert(row_number, group.clone());
    }

    fn stamp_of_row_set_up(&self, row_number: usize, group: &Group) -> u64 {
        let mut last_drawings = self.last_drawings.borrow_mut();
        if !last_drawings.show_another_drawing_than(row_number, group) {
            return 0;
        }
        last_drawings.forget_all();
        revision()
    }
}

/// What the view at the head of a list's row keeps to add to its layer's content number only what changes the row's
/// place there.
pub struct RowInLayer {
    row_number: usize,
    newest_stamp_first_drawn: Option<u64>,
    rows_that_left: Rc<RowsThatLeft>,
}

impl RowInLayer {
    pub fn boxed(row_number: usize, rows_that_left: &Rc<RowsThatLeft>) -> Box<Self> {
        Box::new(Self {
            row_number,
            newest_stamp_first_drawn: None,
            rows_that_left: Rc::clone(rows_that_left),
        })
    }

    pub const fn set_row_number(&mut self, row_number: usize) {
        self.row_number = row_number;
    }

    /// What the row, which drew `group` and adds up to `totals`, adds to its layer. A row is set up as it comes into the
    /// drawn area, so its stamps are newer than the layer's others though nothing drawn before changed. So it adds no
    /// stamp until something in it changes after it was first drawn, unless its place drew something else before.
    pub fn totals_in_layer(&mut self, group: &Group, totals: LayerTotals) -> LayerTotals {
        let newest_stamp = match self.newest_stamp_first_drawn {
            Some(first_drawn) if totals.newest_stamp > first_drawn => totals.newest_stamp,
            Some(_) => 0,
            None => {
                self.newest_stamp_first_drawn = Some(totals.newest_stamp);
                (self.rows_that_left).stamp_of_row_set_up(self.row_number, group)
            }
        };
        LayerTotals {
            newest_stamp,
            ..totals
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn note_row_left(&self) {
        if let (Some(row), Some(drawn)) = (&self.row_in_layer, self.branch_last_drawn()) {
            (row.rows_that_left).note_left(row.row_number, drawn.covered, drawn.group);
        }
    }

    /// Forgets what the rows that left the list in this scrolled content drew, once no image of what was drawn before is
    /// used again.
    pub fn forget_drawings_of_rows_that_left(&self) {
        self.rows_placed_inside()
            .for_each(RowsThatLeft::forget_drawings);
    }

    /// Keeps only fingerprints of what the rows that left the list in this scrolled content drew.
    pub fn keep_only_fingerprints_of_rows_that_left(&self) {
        (self.rows_placed_inside()).for_each(RowsThatLeft::keep_only_fingerprints);
    }

    fn rows_placed_inside(&self) -> impl Iterator<Item = &RowsThatLeft> {
        (self.children.iter())
            .filter_map(|child| child.rows.as_ref())
            .map(|rows| &*rows.rows_that_left)
    }
}
