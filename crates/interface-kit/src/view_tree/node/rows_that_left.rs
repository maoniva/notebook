use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use drawing::Group;
use geometry::Rect;
use reactive_values::revision;

use crate::view_tree::layer::{FrameDrawing, LayerTotals};
use crate::view_tree::node::Node;

const ROWS_REMEMBERED: usize = 200;

#[derive(Default)]
struct RememberedDrawings {
    by_row_number: BTreeMap<usize, Group>,
    forgotten: HashSet<usize>,
}

impl RememberedDrawings {
    fn remember(&mut self, row_number: usize, group: Group) {
        self.forgotten.remove(&row_number);
        self.by_row_number.insert(row_number, group);
        if self.by_row_number.len() > ROWS_REMEMBERED {
            self.forget_the_farthest_from(row_number);
        }
    }

    fn forget_the_farthest_from(&mut self, row_number: usize) {
        let first = self
            .by_row_number
            .first_key_value()
            .map(|(first, _)| *first);
        let last = self.by_row_number.last_key_value().map(|(last, _)| *last);
        let farthest = (first.into_iter().chain(last))
            .max_by_key(|remembered| remembered.abs_diff(row_number));
        if let Some(farthest) = farthest {
            self.by_row_number.remove(&farthest);
            self.forgotten.insert(farthest);
        }
    }

    fn may_differ_from(&self, row_number: usize, group: &Group) -> bool {
        self.forgotten.contains(&row_number)
            || (self.by_row_number.get(&row_number)).is_some_and(|remembered| remembered != group)
    }
}

/// What a list keeps of the rows that were set up and have left: where those that left since the last frame lay, and
/// what the last row to leave each place drew there, which a renderer may still keep an image of.
#[derive(Default)]
pub struct RowsThatLeft {
    covered_since_drawn: RefCell<Vec<Rect>>,
    drawings: RefCell<RememberedDrawings>,
}

impl RowsThatLeft {
    /// What each row that left the list since the last frame was drawn covered in the list's layer there.
    pub fn take_covered_since_drawn(&self) -> Vec<Rect> {
        self.covered_since_drawn.take()
    }
}

/// What the view at the head of a list's row keeps to add to its layer's content number only what changes the row's
/// place there.
pub struct RowInLayer {
    row_number: usize,
    newest_stamp_first_drawn: Option<u64>,
    left_before: Rc<RowsThatLeft>,
}

impl RowInLayer {
    pub fn boxed(row_number: usize, left_before: &Rc<RowsThatLeft>) -> Box<Self> {
        Box::new(Self {
            row_number,
            newest_stamp_first_drawn: None,
            left_before: Rc::clone(left_before),
        })
    }

    pub const fn set_row_number(&mut self, row_number: usize) {
        self.row_number = row_number;
    }

    /// What the row, which drew `group` and adds up to `totals`, adds to its layer. A row is set up as it comes into the
    /// drawn area, so its stamps are newer than the layer's others though nothing drawn before changed. So it adds no
    /// stamp until something in it changes after it was first drawn, unless its place drew something else before, or
    /// may have: that is a change of the layer's content, after which no image of what was drawn before is used again,
    /// so all that was remembered is forgotten.
    pub fn totals_in_layer(&mut self, group: &Group, totals: LayerTotals) -> LayerTotals {
        let newest_stamp = match self.newest_stamp_first_drawn {
            Some(first_drawn) if totals.newest_stamp > first_drawn => totals.newest_stamp,
            Some(_) => 0,
            None => {
                self.newest_stamp_first_drawn = Some(totals.newest_stamp);
                self.stamp_as_first_drawn(group)
            }
        };
        LayerTotals {
            newest_stamp,
            ..totals
        }
    }

    fn stamp_as_first_drawn(&self, group: &Group) -> u64 {
        let mut drawings = self.left_before.drawings.borrow_mut();
        if !drawings.may_differ_from(self.row_number, group) {
            return 0;
        }
        *drawings = RememberedDrawings::default();
        revision()
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Keeps what the row last drew and covered, as it leaves its list.
    pub(super) fn note_row_left(&self) {
        let (Some(row), Some(drawn)) = (&self.row_in_layer, self.branch_last_drawn()) else {
            return;
        };
        let left = &row.left_before;
        (left.covered_since_drawn.borrow_mut()).extend(drawn.covered);
        (left.drawings.borrow_mut()).remember(row.row_number, drawn.group.clone());
    }

    /// `frame` with the whole of the row in its drawn area. A row in only part of that area would otherwise leave out
    /// the views outside it, and would seem to have changed when it comes back whole.
    pub(super) fn frame_with_whole_row(&self, frame: &FrameDrawing) -> FrameDrawing {
        FrameDrawing {
            drawn_area: frame.drawn_area.union(self.rect),
            ..*frame
        }
    }
}
