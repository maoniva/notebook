use geometry::{Point, Rect};
use host_contract::{App, HostTime, Scroller, ScrollerName};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindowOrderingMode};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::scroll_view::{HostDocumentView, HostScrollView, apply};
use crate::apple::{ScrollViewPlace, ScrollerHost};
use crate::frame_log::FrameLog;

/// The scroll views of the scrollers laid over the window's scroll view, one for each child scroller the app sets,
/// each over its region, handing the gestures across its axis to the window's scroll view.
#[derive(Default)]
pub struct ChildScrollViews {
    views: Vec<ChildScrollView>,
}

struct ChildScrollView {
    name: ScrollerName,
    region: Rect,
    scroll_view: Retained<HostScrollView>,
    document_view: Retained<HostDocumentView>,
}

impl ChildScrollViews {
    /// Tells the app where each child scroll view is and how it moves.
    pub fn report<A: App>(&self, host: &mut ScrollerHost<A>, now: HostTime) {
        for child in &self.views {
            let _ = host.move_scroller(
                ScrollViewPlace {
                    scroller: child.name,
                    scroller_offset: child.scroll_view.scroller_offset(),
                    motion: child.scroll_view.motion(),
                },
                now,
            );
        }
    }

    /// Makes the scroll view of `scroller` over `parent` if there is none, puts it over its region, and applies the
    /// change.
    pub fn set(
        &mut self,
        parent: &HostScrollView,
        (scroller, offset_moved): (Scroller, bool),
        frame_log: Option<&FrameLog>,
    ) {
        if !self.views.iter().any(|child| child.name == scroller.name) {
            self.views.push(make_child(parent, scroller));
        }
        let Some(child) = self
            .views
            .iter_mut()
            .find(|child| child.name == scroller.name)
        else {
            return;
        };
        child.region = scroller.region;
        child.scroll_view.setFrame(frame_of(parent, scroller));
        apply(
            (&child.scroll_view, &child.document_view),
            scroller,
            offset_moved,
            frame_log,
        );
    }

    /// Takes the scroll view of `name` away, if there is one.
    pub fn remove(&mut self, name: ScrollerName) {
        self.views.retain(|child| {
            let kept = child.name != name;
            if !kept {
                child.scroll_view.removeFromSuperview();
            }
            kept
        });
    }

    /// Takes every scroll view away, as when another app starts in the window.
    pub fn remove_all(&mut self) {
        for child in self.views.drain(..) {
            child.scroll_view.removeFromSuperview();
        }
    }

    /// The scroll view of `name`, if there is one.
    pub fn scroll_view(&self, name: ScrollerName) -> Option<&HostScrollView> {
        self.views
            .iter()
            .find(|child| child.name == name)
            .map(|child| &*child.scroll_view)
    }

    /// The last made of the scroll views whose region holds `point` of the app area.
    pub fn scroll_view_at(&self, point: Point) -> Option<&HostScrollView> {
        self.views
            .iter()
            .rev()
            .find(|child| child.region.contains(point))
            .map(|child| &*child.scroll_view)
    }
}

fn make_child(parent: &HostScrollView, scroller: Scroller) -> ChildScrollView {
    let mtm = parent.mtm();
    let scroll_view = HostScrollView::child_of(mtm, parent, scroller.axis, scroller.scroll_bar);
    let document_view = HostDocumentView::new(mtm, 0.0);
    scroll_view.setDocumentView(Some(&document_view));
    // SAFETY: `superview` is read on the main thread, which `MainThreadOnly` guarantees for the view, and gives the
    // view that holds the window's scroll view, or nothing.
    if let Some(holder) = unsafe { parent.superview() } {
        holder.addSubview_positioned_relativeTo(
            &scroll_view,
            NSWindowOrderingMode::Above,
            Some(parent),
        );
    }
    ChildScrollView {
        name: scroller.name,
        region: scroller.region,
        scroll_view,
        document_view,
    }
}

fn frame_of(parent: &HostScrollView, scroller: Scroller) -> NSRect {
    let region = scroller.region;
    let size = NSSize::new(f64::from(region.size.width), f64::from(region.size.height));
    // SAFETY: as in `make_child`.
    let holder: Option<Retained<NSView>> = unsafe { parent.superview() };
    let flipped = holder.as_ref().is_none_or(|holder| holder.isFlipped());
    let holder_height = holder.map_or(0.0, |holder| holder.bounds().size.height);
    let top = f64::from(region.origin.y);
    let y = if flipped {
        top
    } else {
        holder_height - top - size.height
    };
    NSRect::new(NSPoint::new(f64::from(region.origin.x), y), size)
}
