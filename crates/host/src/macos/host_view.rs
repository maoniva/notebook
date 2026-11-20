use std::cell::{Cell, RefCell};
use std::time::Instant;

use drawing_vello::{GraphicsCardRenderer, GraphicsCardUnavailable};
use host_contract::{App, HostTime, Lifecycle};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSResponder, NSView};
use objc2_foundation::{NSObject, NSPoint, NSRect};

use super::MACOS_ABILITIES;
use super::application::stop_application;
use super::host_views::{HostViews, lay_out_pass, preferences_of, view_size_of};
use super::scroll_view::HostScrollView;
use crate::apple::{MainThreadWake, ScrollerHost, StartingState};
use crate::frame_log::FrameLog;

/// What the content view starts with: the app, waiting for the first layout pass, when the program started, and
/// the renderer its frames are drawn with.
pub struct Starting {
    pub app: Box<dyn App>,
    pub timing: Timing,
    pub renderer: GraphicsCardRenderer,
}

/// When the program started, and the frame log, if there is one.
pub struct Timing {
    pub started: Instant,
    pub frame_log: Option<FrameLog>,
}

struct Running {
    waiting_app: Option<Box<dyn App>>,
    host: Option<ScrollerHost<Box<dyn App>>>,
    timing: Timing,
    views: HostViews,
    visible: bool,
}

pub struct ContentViewIvars {
    running: RefCell<Running>,
    ended: Cell<bool>,
    lay_out_again: Cell<Option<MainThreadWake>>,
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
    /// transparent scroll view that takes the person's scrolling. The app is started at its first layout pass, and
    /// its frames are drawn with the renderer it starts with.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when the graphics card cannot draw onto the drawing layer.
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        starting: Starting,
    ) -> Result<Retained<Self>, GraphicsCardUnavailable> {
        let Starting {
            app,
            timing,
            renderer,
        } = starting;
        let bounds = NSRect::new(NSPoint::ZERO, frame.size);
        let (drawing_view, views) = HostViews::new(mtm, bounds, renderer)?;
        let scroll_view = views.scroll_view.clone();
        let running = Running {
            waiting_app: Some(app),
            host: None,
            timing,
            views,
            visible: true,
        };
        let this = Self::alloc(mtm).set_ivars(ContentViewIvars {
            running: RefCell::new(running),
            ended: Cell::new(false),
            lay_out_again: Cell::new(None),
        });
        // SAFETY: `initWithFrame:` is NSView's designated initialiser, and takes a rectangle.
        let content_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        content_view.setWantsLayer(true);
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&scroll_view);
        content_view.setNeedsLayout(true);
        let weak_content_view = Weak::new(&*content_view);
        content_view
            .ivars()
            .lay_out_again
            .set(Some(MainThreadWake::new(mtm, move || {
                if let Some(content_view) = weak_content_view.load() {
                    content_view.setNeedsLayout(true);
                }
            })));
        Ok(content_view)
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
        self.with_host(|host, now| {
            host.set_focus(focused, now);
        });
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
            if visible {
                self.setNeedsLayout(true);
            }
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

    fn note_happening(&self, happening: &str, details: &str) {
        if let Ok(running) = self.ivars().running.try_borrow()
            && let Some(frame_log) = running.timing.frame_log.as_ref()
        {
            frame_log.happening(happening, details);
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
                content_view.note_happening("woken by a thread", "");
                content_view.with_host(ScrollerHost::pass_thread_wakes);
                content_view.layoutSubtreeIfNeeded();
            }
        });
        host.signal_thread_wakes_with(move || wake.wake());
        host
    }

    fn lay_out_running(&self, running: &mut Running) -> bool {
        let Some(view) = view_size_of(self) else {
            return false;
        };
        let now = HostTime(running.timing.started.elapsed());
        let preferences = preferences_of(self);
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
        let _ = lay_out_pass(
            host,
            &mut running.views,
            now,
            running.timing.frame_log.as_mut(),
        );
        if host.wants_layout()
            && let Some(lay_out_again) = self.ivars().lay_out_again.get()
        {
            lay_out_again.wake();
        }
        host.wants_close()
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
        stop_application(self.mtm());
    }

    /// The scroll view that takes the person's scrolling.
    pub fn scroll_view(&self) -> Retained<HostScrollView> {
        self.ivars().running.borrow().views.scroll_view.clone()
    }
}
