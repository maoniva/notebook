use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use host_contract::{App, Appearance, HostTime, Lifecycle, Preferences};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSAutoresizingMaskOptions, NSEvent, NSEventModifierFlags, NSEventType,
    NSResponder, NSView, NSWorkspace,
};
use objc2_foundation::{NSArray, NSObject, NSPoint, NSRect};
use objc2_quartz_core::{CALayer, CATransaction, kCAGravityTopLeft};

use super::scroll_view::{HostDocumentView, HostScrollView, apply, fit_width};
use super::{MACOS_ABILITIES, covered_by_title_bar};
use crate::apple::{MainThreadWake, ScrollerHost, StartingState, ViewSize, present};
use crate::fallback_preferences::fallback_preferences;
use crate::frame_log::FrameLog;

/// When the program started, and the frame log, if there is one.
pub struct Timing {
    pub started: Instant,
    pub frame_log: Option<FrameLog>,
}

struct Running {
    waiting_app: Option<Box<dyn App>>,
    host: Option<ScrollerHost<Box<dyn App>>>,
    timing: Timing,
    drawing_layer: Retained<CALayer>,
    scroll_view: Retained<HostScrollView>,
    document_view: Retained<HostDocumentView>,
    visible: bool,
}

pub struct ContentViewIvars {
    running: RefCell<Running>,
    ended: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostContentView"]
    #[ivars = ContentViewIvars]
    pub struct HostContentView;

    impl HostContentView {
        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: `layout` takes no arguments and returns nothing, on NSView as here.
            let () = unsafe { msg_send![super(self), layout] };
            self.lay_out();
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn view_did_change_backing_properties(&self) {
            self.setNeedsLayout(true);
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn view_did_change_effective_appearance(&self) {
            self.setNeedsLayout(true);
        }
    }
);

impl HostContentView {
    /// The window's content view, `frame` large, holding the layer the app's frames are drawn into and, over it, a
    /// transparent scroll view that takes the person's scrolling. The app is started at its first layout pass.
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        app: Box<dyn App>,
        timing: Timing,
    ) -> Retained<Self> {
        let filling = NSAutoresizingMaskOptions::ViewWidthSizable
            | NSAutoresizingMaskOptions::ViewHeightSizable;
        let bounds = NSRect::new(NSPoint::ZERO, frame.size);
        let drawing_layer = CALayer::new();
        drawing_layer.setContentsGravity(
            // SAFETY: `kCAGravityTopLeft` is a constant string that Core Animation defines and never frees.
            unsafe { kCAGravityTopLeft },
        );
        let drawing_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        drawing_view.setLayer(Some(&drawing_layer));
        drawing_view.setWantsLayer(true);
        drawing_view.setAutoresizingMask(filling);
        let scroll_view = HostScrollView::new(mtm, bounds);
        scroll_view.setAutoresizingMask(filling);
        let document_view = HostDocumentView::new(mtm, bounds.size.width);
        scroll_view.setDocumentView(Some(&document_view));
        let running = Running {
            waiting_app: Some(app),
            host: None,
            timing,
            drawing_layer,
            scroll_view: scroll_view.clone(),
            document_view,
            visible: true,
        };
        let this = Self::alloc(mtm).set_ivars(ContentViewIvars {
            running: RefCell::new(running),
            ended: Cell::new(false),
        });
        // SAFETY: `initWithFrame:` is NSView's designated initialiser, and takes a rectangle.
        let content_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        content_view.setWantsLayer(true);
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&scroll_view);
        content_view.setNeedsLayout(true);
        content_view
    }

    /// Writes the moment the window is made to the frame log, if there is one.
    pub fn note_window_opened(&self) {
        if let Some(frame_log) = self.ivars().running.borrow().timing.frame_log.as_ref() {
            frame_log.window_opened();
        }
    }

    /// Tells the app the person asked to close the window, and closes it if the app agrees.
    pub fn request_close(&self) {
        self.with_host(ScrollerHost::request_close);
    }

    /// Tells the app the window gained or lost the keyboard's focus.
    pub fn set_focus(&self, focused: bool) {
        self.with_host(|host, now| host.set_focus(focused, now));
    }

    /// Tells the app the window became hidden or visible, if that changed.
    pub fn set_visible(&self, visible: bool) {
        let changed = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            let changed = running.visible != visible;
            running.visible = visible;
            changed
        };
        if changed {
            let lifecycle = if visible {
                Lifecycle::Foreground
            } else {
                Lifecycle::Background
            };
            self.with_host(|host, now| host.set_lifecycle(lifecycle, now));
        }
    }

    fn with_host(&self, change: impl FnOnce(&mut ScrollerHost<Box<dyn App>>, HostTime)) {
        let wants_close = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            let now = HostTime(running.timing.started.elapsed());
            let Some(host) = running.host.as_mut() else {
                return;
            };
            change(host, now);
            if host.wants_layout() {
                self.setNeedsLayout(true);
            }
            host.wants_close()
        };
        if wants_close {
            self.end_program();
        }
    }

    fn lay_out(&self) {
        let wants_close = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            self.lay_out_running(&mut running)
        };
        if wants_close {
            self.end_program();
        }
    }

    fn start_host(
        &self,
        app: Box<dyn App>,
        starting: StartingState,
        now: HostTime,
    ) -> ScrollerHost<Box<dyn App>> {
        let host = ScrollerHost::new(app, starting, now);
        let content_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.with_host(ScrollerHost::pass_thread_wakes);
            }
        });
        host.signal_thread_wakes_with(move || wake.wake());
        host
    }

    fn lay_out_running(&self, running: &mut Running) -> bool {
        let Some(view) = self.view_size() else {
            return false;
        };
        let now = HostTime(running.timing.started.elapsed());
        let preferences = self.preferences();
        let host = match (running.host.as_mut(), running.waiting_app.take()) {
            (Some(host), _) => {
                host.resize(view, now);
                host.set_preferences(preferences, now);
                host
            }
            (None, Some(app)) => running.host.insert(self.start_host(
                app,
                StartingState {
                    view,
                    abilities: MACOS_ABILITIES,
                    preferences,
                },
                now,
            )),
            (None, None) => return false,
        };
        let clip_bounds = running.scroll_view.contentView().bounds();
        fit_width(&running.document_view, clip_bounds.size.width);
        let offset = clip_bounds.origin.y;
        let motion = running.scroll_view.motion();
        if let Some(frame_log) = running.timing.frame_log.as_ref() {
            frame_log.happening(
                "scroller moved",
                &format!("offset={offset:.1} motion={motion:?}"),
            );
        }
        host.move_scroller(offset, motion, now);
        if host.wants_frame() {
            draw_frame(
                host,
                &running.drawing_layer,
                now,
                running.timing.frame_log.as_mut(),
            );
        }
        if let Some(change) = host.take_scroller_change() {
            apply(
                &running.scroll_view,
                &running.document_view,
                change,
                running.timing.frame_log.as_ref(),
            );
        }
        host.end_layout_pass(now);
        if host.wants_layout() {
            self.setNeedsLayout(true);
        }
        host.wants_close()
    }

    fn view_size(&self) -> Option<ViewSize> {
        let bounds = self.bounds();
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return None;
        }
        let window = self.window()?;
        let scale = window.backingScaleFactor();
        Some(ViewSize {
            width: bounds.size.width,
            height: bounds.size.height,
            scale: if scale > 0.0 { scale } else { 1.0 },
            covered: covered_by_title_bar(
                bounds.size.height,
                window.contentLayoutRect().size.height,
            ),
        })
    }

    fn preferences(&self) -> Preferences {
        let appearance = appearance_of(&self.effectiveAppearance());
        let double_click_interval =
            Duration::try_from_secs_f64(NSEvent::doubleClickInterval()).unwrap_or_default();
        Preferences {
            double_click_interval,
            reduce_motion: NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
            ..fallback_preferences(appearance)
        }
    }

    /// Whether the app agreed to close the window and the program is ending.
    pub fn has_ended(&self) -> bool {
        self.ivars().ended.get()
    }

    fn end_program(&self) {
        if self.ivars().ended.replace(true) {
            return;
        }
        if let Some(window) = self.window() {
            window.close();
        }
        let application = NSApplication::sharedApplication(self.mtm());
        application.stop(None);
        let wake = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        );
        if let Some(wake) = wake {
            application.postEvent_atStart(&wake, true);
        }
    }
}

fn draw_frame(
    host: &mut ScrollerHost<Box<dyn App>>,
    drawing_layer: &CALayer,
    now: HostTime,
    frame_log: Option<&mut FrameLog>,
) {
    let frame_started = Instant::now();
    let frame = host.frame(now);
    let frame_drawn = Instant::now();
    let image = host.render(&frame);
    let image_drawn = Instant::now();
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let presented = present(drawing_layer, &image, f64::from(frame.scale.0));
    CATransaction::commit();
    if let Some(frame_log) = frame_log {
        match presented {
            Ok(()) => frame_log.frame_presented(frame_started, frame_drawn, image_drawn),
            Err(not_presented) => {
                frame_log.happening("frame not presented", not_presented.reason());
            }
        }
    }
}

fn appearance_of(appearance: &NSAppearance) -> Appearance {
    // SAFETY: the two names are constant strings that AppKit defines and never frees.
    let names = unsafe { NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]) };
    let best = appearance.bestMatchFromAppearancesWithNames(&names);
    // SAFETY: as above, for the dark name.
    let dark = unsafe { NSAppearanceNameDarkAqua };
    if best.is_some_and(|name| &*name == dark) {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}
