use geometry::{Point, Rect};
use host_contract::{App, HostTime, Scroller, ScrollerMotion, ScrollerName, SheetArea};

use super::{ScrollViewPlace, ScrollerHost};

/// A platform's scroll view for one child scroller, as the Apple hosts' [`ChildScrollViews`] holds it.
pub trait ChildScrollView {
    /// How far it is moved from its start along its axis.
    fn scroller_offset(&self) -> f64;
    /// Whether it is dragged, decelerating or settled.
    fn motion(&self) -> ScrollerMotion;
    /// Takes it out of the window.
    fn take_away(&self);
}

/// The scroll views of the child scrollers the app sets, one for each, in the order they were made, each with the
/// region the app last gave it.
#[derive(Debug)]
pub struct ChildScrollViews<V> {
    children: Vec<Child<V>>,
}

#[derive(Debug)]
struct Child<V> {
    name: ScrollerName,
    region: Rect,
    view: V,
}

impl<V> Default for ChildScrollViews<V> {
    fn default() -> Self {
        Self {
            children: Vec::new(),
        }
    }
}

impl<V: ChildScrollView> ChildScrollViews<V> {
    /// Tells the app where each child scroll view is and how it moves.
    pub fn report<A: App>(&self, host: &mut ScrollerHost<A>, now: HostTime) {
        for child in &self.children {
            let _ = host.move_scroller(
                ScrollViewPlace {
                    scroller: child.name,
                    scroller_offset: child.view.scroller_offset(),
                    motion: child.view.motion(),
                },
                now,
            );
        }
    }

    /// Tells the app the area of the sheet that shows, as [`ScrollerHost::set_sheet_under_keyboard`] does, and before
    /// that where each child scroll view is and how it moves. So an app told of a sheet that a finger drags down knows by
    /// then that the finger drags what the sheet holds, and scrolls nothing there from under it.
    pub fn report_with_sheet<A: App>(
        &self,
        host: &mut ScrollerHost<A>,
        sheet: SheetArea,
        height_under_keyboard: f32,
        now: HostTime,
    ) {
        self.report(host, now);
        host.set_sheet_under_keyboard(sheet, height_under_keyboard, now);
    }

    /// The scroll view of `scroller`, made by `make` if there is none, with the region `scroller` gives it.
    pub fn set(&mut self, scroller: &Scroller, make: impl FnOnce() -> V) -> &V {
        let found = self
            .children
            .iter()
            .position(|child| child.name == scroller.name);
        let place = found.unwrap_or_else(|| {
            self.children.push(Child {
                name: scroller.name,
                region: scroller.region,
                view: make(),
            });
            self.children.len() - 1
        });
        let child = &mut self.children[place];
        child.region = scroller.region;
        &child.view
    }

    /// Takes the scroll view of `name` away, if there is one.
    pub fn remove(&mut self, name: ScrollerName) {
        self.children.retain(|child| {
            let kept = child.name != name;
            if !kept {
                child.view.take_away();
            }
            kept
        });
    }

    /// Takes every scroll view away, as when another app starts in the window.
    pub fn remove_all(&mut self) {
        for child in self.children.drain(..) {
            child.view.take_away();
        }
    }

    /// The scroll view of `name`, if there is one.
    #[must_use]
    pub fn scroll_view(&self, name: ScrollerName) -> Option<&V> {
        self.children
            .iter()
            .find(|child| child.name == name)
            .map(|child| &child.view)
    }

    /// The last made of the scroll views whose region holds `point` of the app area.
    #[must_use]
    pub fn scroll_view_at(&self, point: Point) -> Option<&V> {
        self.children
            .iter()
            .rev()
            .find(|child| child.region.contains(point))
            .map(|child| &child.view)
    }

    /// Each scroll view with the region the app last gave it, in the order they were made.
    pub fn with_regions(&self) -> impl Iterator<Item = (&V, Rect)> {
        self.children
            .iter()
            .map(|child| (&child.view, child.region))
    }

    /// Each scroll view's scroller, with how far it is moved from its start.
    #[must_use]
    pub fn offsets(&self) -> Vec<(ScrollerName, f64)> {
        self.children
            .iter()
            .map(|child| (child.name, child.view.scroller_offset()))
            .collect()
    }
}
