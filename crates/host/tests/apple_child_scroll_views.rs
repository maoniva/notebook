use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Rect, Size};
use host::apple::{ChildScrollView, ChildScrollViews};
use host_contract::{ScrollAxis, ScrollBar, Scroller, ScrollerMotion, ScrollerMove, ScrollerName};

#[derive(Debug, Default)]
struct StandInView {
    made_as: u32,
    taken_away: Rc<Cell<u32>>,
}

impl ChildScrollView for StandInView {
    fn scroller_offset(&self) -> f64 {
        f64::from(self.made_as) * 10.0
    }

    fn motion(&self) -> ScrollerMotion {
        ScrollerMotion::Settled
    }

    fn take_away(&self) {
        self.taken_away.set(self.taken_away.get() + 1);
    }
}

const fn row(name: &'static str, x: f32) -> Scroller {
    Scroller {
        name: ScrollerName(name),
        axis: ScrollAxis::Horizontal,
        region: Rect::new(Point::new(x, 0.0), Size::new(100.0, 40.0)),
        extent: 400.0,
        scroller_offset: 0.0,
        scroll_bar: ScrollBar::Hidden,
        moved: ScrollerMove::KeepMotion,
    }
}

#[test]
fn a_child_scroll_view_is_made_once_and_follows_its_region() {
    let mut children = ChildScrollViews::default();
    let _ = children.set(&row("row", 0.0), || StandInView {
        made_as: 1,
        ..StandInView::default()
    });
    let again = children.set(&row("row", 50.0), || StandInView {
        made_as: 2,
        ..StandInView::default()
    });
    assert_eq!(again.made_as, 1);
    assert_eq!(children.offsets(), [(ScrollerName("row"), 10.0)]);
    assert!(children.scroll_view_at(Point::new(10.0, 10.0)).is_none());
    assert_eq!(
        children
            .scroll_view_at(Point::new(60.0, 10.0))
            .map(|view| view.made_as),
        Some(1)
    );
}

#[test]
fn the_last_made_child_scroll_view_takes_a_point_both_regions_hold() {
    let mut children = ChildScrollViews::default();
    let _ = children.set(&row("first", 0.0), || StandInView {
        made_as: 1,
        ..StandInView::default()
    });
    let _ = children.set(&row("second", 50.0), || StandInView {
        made_as: 2,
        ..StandInView::default()
    });
    assert_eq!(
        children
            .scroll_view_at(Point::new(60.0, 10.0))
            .map(|view| view.made_as),
        Some(2)
    );
}

#[test]
fn removing_a_child_scroll_view_takes_it_out_of_the_window() {
    let taken_away = Rc::new(Cell::new(0));
    let mut children = ChildScrollViews::default();
    for name in ["first", "second"] {
        let _ = children.set(&row(name, 0.0), || StandInView {
            made_as: 1,
            taken_away: Rc::clone(&taken_away),
        });
    }
    children.remove(ScrollerName("first"));
    assert_eq!(taken_away.get(), 1);
    assert_eq!(children.offsets(), [(ScrollerName("second"), 10.0)]);
    children.remove_all();
    assert_eq!(taken_away.get(), 2);
    assert_eq!(children.offsets(), []);
}
