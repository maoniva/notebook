use host_contract::{Scroller, ScrollerMotion};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindowOrderingMode};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::scroll_view::{HostDocumentView, HostScrollView, apply};
use host_apple::ChildScrollView;
use host_shared::FrameLog;

/// The scroll views of the scrollers laid over the window's scroll view, one for each child scroller the app sets,
/// each over its region, handing the gestures across its axis to the window's scroll view.
pub type ChildScrollViews = host_apple::ChildScrollViews<AppKitChild>;

/// The `NSScrollView` of one child scroller, with its document view.
pub struct AppKitChild {
    scroll_view: Retained<HostScrollView>,
    document_view: Retained<HostDocumentView>,
}

impl std::fmt::Debug for AppKitChild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppKitChild").finish_non_exhaustive()
    }
}

impl AppKitChild {
    /// The scroll view.
    pub fn scroll_view(&self) -> &HostScrollView {
        &self.scroll_view
    }
}

impl ChildScrollView for AppKitChild {
    fn scroller_offset(&self) -> f64 {
        self.scroll_view.scroller_offset()
    }

    fn motion(&self) -> ScrollerMotion {
        self.scroll_view.motion()
    }

    fn take_away(&self) {
        self.scroll_view.removeFromSuperview();
    }
}

/// Makes the scroll view of `scroller` over `parent` if there is none, puts it over its region, and applies the
/// change.
pub fn set_child(
    children: &mut ChildScrollViews,
    parent: &HostScrollView,
    (scroller, offset_moved): (Scroller, bool),
    frame_log: Option<&FrameLog>,
) {
    let child = children.set(&scroller, || make_child(parent, scroller));
    child.scroll_view.setFrame(frame_of(parent, scroller));
    apply(
        (&child.scroll_view, &child.document_view),
        scroller,
        offset_moved,
        frame_log,
    );
}

fn make_child(parent: &HostScrollView, scroller: Scroller) -> AppKitChild {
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
    AppKitChild {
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
