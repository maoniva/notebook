use std::cell::{Cell, RefCell};

use geometry::{Point, Rect, Size, pixels_from_f64};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadOnly, Message};
use objc2_foundation::{NSArray, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::UIView;

const STILL_REFRESHES_TO_STOP: u8 = 2;

/// A move of the on-screen keyboard: the part of the app area it covers now, or `None` when it covers none.
pub struct KeyboardMove {
    pub covered: Option<Rect>,
}

/// Where the on-screen keyboard is, read at each screen refresh while it moves.
///
/// A hidden view in the root view reaches from the top of the root's `keyboardLayoutGuide` to the root's bottom, so
/// its layer's presentation follows the keyboard frame by frame as UIKit animates it, and as an interactive dismissal
/// drags it. A display link reads it at each refresh from the moment the keyboard is about to move, or a drag of the
/// scroll view begins, until it has stayed still for two refreshes.
pub struct KeyboardFollowing {
    root: Retained<UIView>,
    spacer: Retained<UIView>,
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
    still_refreshes: Cell<u8>,
    last_top: Cell<Option<f64>>,
}

impl KeyboardFollowing {
    /// Follows the keyboard over `root`, whose bounds are the app area.
    pub fn install(root: &UIView) -> Self {
        let mtm = root.mtm();
        let spacer = UIView::new(mtm);
        spacer.setHidden(true);
        spacer.setUserInteractionEnabled(false);
        spacer.setTranslatesAutoresizingMaskIntoConstraints(false);
        root.addSubview(&spacer);
        let guide = root.keyboardLayoutGuide();
        guide.setUsesBottomSafeArea(false);
        let constraints = [
            spacer
                .leadingAnchor()
                .constraintEqualToAnchor(&root.leadingAnchor()),
            spacer
                .trailingAnchor()
                .constraintEqualToAnchor(&root.trailingAnchor()),
            spacer
                .topAnchor()
                .constraintEqualToAnchor(&guide.topAnchor()),
            spacer
                .bottomAnchor()
                .constraintEqualToAnchor(&root.bottomAnchor()),
        ];
        objc2_ui_kit::NSLayoutConstraint::activateConstraints(
            &NSArray::from_retained_slice(&constraints),
            mtm,
        );
        Self {
            root: root.retain(),
            spacer,
            display_link: RefCell::new(None),
            still_refreshes: Cell::new(0),
            last_top: Cell::new(None),
        }
    }

    /// Reads the keyboard at each screen refresh from now until it stays still, calling `tick` on `target` at each.
    pub fn start(&self, target: &AnyObject, tick: Sel) {
        self.still_refreshes.set(0);
        if self.display_link.borrow().is_some() {
            return;
        }
        // SAFETY: the display link calls `tick` on `target` with itself as the one argument, and `target` is the
        // scroll view, which defines that method taking a display link; the link holds the scroll view strongly
        // until `stop` invalidates it.
        let display_link = unsafe { CADisplayLink::displayLinkWithTarget_selector(target, tick) };
        // SAFETY: `NSRunLoopCommonModes` is a constant string that Foundation defines and never frees, and the link
        // is added to the main run loop, on whose thread it then calls `tick`.
        unsafe {
            display_link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        };
        self.display_link.replace(Some(display_link));
    }

    /// The part of the app area the keyboard covers as it is on screen now, if it moved since the last call, and
    /// `None` inside when no keyboard covers any of it. At the second refresh in a row with no move, the display
    /// link stops, unless `keep_reading` asks to read on, as while the person drags the scroll view.
    pub fn moved(&self, keep_reading: bool) -> Option<KeyboardMove> {
        let top = self.top_on_screen();
        let moved = self.last_top.get() != Some(top);
        if moved {
            self.last_top.set(Some(top));
            self.still_refreshes.set(0);
        } else {
            let still = self.still_refreshes.get().saturating_add(1);
            self.still_refreshes.set(still);
            if still >= STILL_REFRESHES_TO_STOP && !keep_reading {
                self.stop();
            }
        }
        moved.then(|| KeyboardMove {
            covered: self.covered(top),
        })
    }

    /// Forgets where the keyboard was last read, so that the next refresh reports it again, as when the app could
    /// not be told.
    pub fn forget_last_move(&self) {
        self.last_top.set(None);
    }

    /// Stops reading the keyboard at each refresh.
    pub fn stop(&self) {
        if let Some(display_link) = self.display_link.take() {
            display_link.invalidate();
        }
    }

    /// How far from the top of the app area the keyboard's top is on screen now: the app area's height when no
    /// keyboard is up.
    pub fn top_on_screen(&self) -> f64 {
        let layer = self.spacer.layer();
        // SAFETY: the presentation layer is read on the main thread, where the spacer lives, and only its frame is
        // read from it, at once; it is a copy Core Animation makes for this call and is not changed.
        let presented = unsafe { layer.presentationLayer() };
        presented
            .map_or_else(|| layer.frame(), |presented| presented.frame())
            .origin
            .y
    }

    fn covered(&self, top: f64) -> Option<Rect> {
        let size = self.root.bounds().size;
        let height = size.height - top.max(0.0);
        (height >= 1.0).then(|| {
            Rect::new(
                Point::new(0.0, pixels_from_f64(top.max(0.0))),
                Size::new(pixels_from_f64(size.width), pixels_from_f64(height)),
            )
        })
    }
}
