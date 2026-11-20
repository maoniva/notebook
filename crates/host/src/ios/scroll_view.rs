use std::cell::{OnceCell, RefCell};
use std::time::Instant;

use drawing::FrameRenderer;
use drawing_vello::{Image, ProcessorRenderer};
use geometry::{Insets, pixels_from_f64};
use host_contract::{
    App, Appearance, HostTime, Lifecycle, ScrollReason, ScrollerMotion, TextInputRequest,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIColor, UIEdgeInsets, UIResponder, UIScrollView, UIScrollViewContentInsetAdjustmentBehavior,
    UIScrollViewDelegate, UITraitEnvironment, UIUserInterfaceStyle, UIView, UIViewAutoresizing,
};

use super::IOS_ABILITIES;
use super::text_input_view::TextInputView;
use crate::apple::{
    MainThreadWake, ScrollerChange, ScrollerHost, StartingState, ViewSize, present,
};
use crate::fallback_preferences::fallback_preferences;
use crate::frame_log::FrameLog;

/// The app, waiting for the scroll view's first layout pass, and what the host needs to start it.
pub struct Launch {
    pub app: Box<dyn App>,
    pub timing: Timing,
}

/// When the program started, and the frame log, if there is one.
pub struct Timing {
    pub started: Instant,
    pub frame_log: Option<FrameLog>,
}

pub struct Running {
    waiting_app: Option<Box<dyn App>>,
    host: Option<ScrollerHost<Box<dyn App>>>,
    timing: Timing,
    drawing: ProcessorDrawing,
}

struct ProcessorDrawing {
    drawing_view: Retained<UIView>,
    renderer: ProcessorRenderer,
}

const RENDERER_WORKER_THREADS: u16 = 4;

pub struct ScrollViewIvars {
    running: RefCell<Running>,
    text_input_view: OnceCell<Retained<TextInputView>>,
}

struct AfterLayout {
    text_input: Vec<TextInputRequest>,
    content_moved: bool,
}

define_class!(
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostScrollView"]
    #[ivars = ScrollViewIvars]
    pub struct HostScrollView;

    impl HostScrollView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: `layoutSubviews` takes no arguments and returns nothing, on UIScrollView as here.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            self.lay_out();
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn trait_collection_did_change(&self, _previous: Option<&objc2_ui_kit::UITraitCollection>) {
            self.setNeedsLayout();
        }
    }

    unsafe impl NSObjectProtocol for HostScrollView {}

    unsafe impl UIScrollViewDelegate for HostScrollView {
        #[unsafe(method(scrollViewDidEndDecelerating:))]
        fn did_end_decelerating(&self, _scroll_view: &UIScrollView) {
            self.setNeedsLayout();
        }

        #[unsafe(method(scrollViewDidEndDragging:willDecelerate:))]
        fn did_end_dragging(&self, _scroll_view: &UIScrollView, _will_decelerate: bool) {
            self.setNeedsLayout();
        }
    }
);

impl HostScrollView {
    /// The root view of the app's scene, `frame` large: the view the app's frames are drawn into, with a
    /// transparent scroll view over it that takes the person's gestures and lays out each frame.
    pub fn new_root(
        mtm: MainThreadMarker,
        frame: CGRect,
        launch: Launch,
    ) -> (Retained<UIView>, Retained<Self>) {
        let root = UIView::initWithFrame(UIView::alloc(mtm), frame);
        let drawing_view = UIView::initWithFrame(UIView::alloc(mtm), frame);
        drawing_view.setUserInteractionEnabled(false);
        drawing_view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        let filling = UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight;
        drawing_view.setAutoresizingMask(filling);
        let running = Running {
            waiting_app: Some(launch.app),
            host: None,
            timing: launch.timing,
            drawing: ProcessorDrawing {
                drawing_view: drawing_view.clone(),
                renderer: ProcessorRenderer::new(RENDERER_WORKER_THREADS),
            },
        };
        let this = Self::alloc(mtm).set_ivars(ScrollViewIvars {
            running: RefCell::new(running),
            text_input_view: OnceCell::new(),
        });
        // SAFETY: `initWithFrame:` is UIScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        scroll_view.setAutoresizingMask(filling);
        scroll_view.setBackgroundColor(Some(&UIColor::clearColor()));
        scroll_view.setAlwaysBounceVertical(true);
        scroll_view
            .setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
        // SAFETY: the scroll view holds its delegate weakly, so the delegate must live as long as the scroll view
        // uses it. Here the delegate is the scroll view itself, so the two are one object and live exactly as long.
        unsafe { scroll_view.setDelegate(Some(ProtocolObject::from_ref(&*scroll_view))) };
        let text_input_view = TextInputView::new(mtm, &scroll_view);
        scroll_view.addSubview(&text_input_view);
        let _ = scroll_view.ivars().text_input_view.set(text_input_view);
        root.addSubview(&drawing_view);
        root.addSubview(&scroll_view);
        (root, scroll_view)
    }

    /// Writes the moment the scene's window is made to the frame log, if there is one.
    pub fn note_window_opened(&self) {
        if let Some(frame_log) = self.ivars().running.borrow().timing.frame_log.as_ref() {
            frame_log.window_opened();
        }
    }

    /// Tells the app it is leaving the screen or is back.
    pub fn set_lifecycle(&self, lifecycle: Lifecycle) {
        let mut running = self.ivars().running.borrow_mut();
        let now = HostTime(running.timing.started.elapsed());
        if let Some(host) = running.host.as_mut() {
            host.set_lifecycle(lifecycle, now);
            if host.wants_layout() {
                self.setNeedsLayout();
            }
        }
    }

    fn start_host(
        &self,
        app: Box<dyn App>,
        starting: StartingState,
        now: HostTime,
    ) -> ScrollerHost<Box<dyn App>> {
        let host = ScrollerHost::new(app, starting, now);
        let scroll_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.pass_thread_wakes();
            }
        });
        host.signal_thread_wakes_with(move || wake.wake());
        host
    }

    fn pass_thread_wakes(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        let now = HostTime(running.timing.started.elapsed());
        if let Some(host) = running.host.as_mut() {
            host.pass_thread_wakes(now);
            if host.wants_layout() {
                self.setNeedsLayout();
            }
        }
    }

    /// Shows the start of the scroll view's content, at once, and lays it out.
    pub fn show_start(&self) {
        self.show_content_at(-self.contentOffset().y);
    }

    /// Moves the scroll view down by `distance` points, or as far as it goes, at once, and lays it out.
    pub fn show_content_at(&self, distance: f64) {
        let furthest = (self.contentSize().height - self.bounds().size.height).max(0.0);
        let offset = self.contentOffset().y + distance;
        self.setContentOffset_animated(CGPoint::new(0.0, offset.clamp(0.0, furthest)), false);
        self.setNeedsLayout();
        self.layoutIfNeeded();
    }

    /// The text input view, in the scroll view's content.
    pub fn text_input_view(&self) -> Option<&TextInputView> {
        self.ivars().text_input_view.get().map(|view| &**view)
    }

    /// Calls `call` with the host and the time now, unless the host is not started or is busy with a call from
    /// further out, and asks for a layout pass when the host then has something to do.
    pub fn with_host<R>(
        &self,
        call: impl FnOnce(&mut ScrollerHost<Box<dyn App>>, HostTime) -> R,
    ) -> Option<R> {
        let mut running = self.ivars().running.try_borrow_mut().ok()?;
        let now = HostTime(running.timing.started.elapsed());
        let host = running.host.as_mut()?;
        let answer = call(host, now);
        if host.wants_layout() {
            self.setNeedsLayout();
        }
        Some(answer)
    }

    fn lay_out(&self) {
        let Some(after) = self.lay_out_pass() else {
            return;
        };
        if let Some(view) = self.text_input_view() {
            if after.content_moved {
                view.redraw_selection();
            }
            view.follow(after.text_input);
        }
    }

    fn lay_out_pass(&self) -> Option<AfterLayout> {
        let mut running = self.ivars().running.try_borrow_mut().ok()?;
        let bounds = self.bounds();
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return None;
        }
        let now = HostTime(running.timing.started.elapsed());
        let view = self.view_size();
        let running = &mut *running;
        self.start_or_update_host(running, view, now)?;
        let host = running.host.as_mut()?;
        let offset = self.contentOffset().y;
        let motion = self.motion();
        if let Some(frame_log) = running.timing.frame_log.as_ref() {
            frame_log.happening(
                "scroller moved",
                &format!("offset={offset:.1} motion={motion:?}"),
            );
        }
        host.move_scroller(offset, motion, now);
        if host.wants_frame() {
            running
                .drawing
                .draw_frame(host, running.timing.frame_log.as_mut(), now);
        }
        let change = host.take_scroller_change();
        if let Some(change) = change {
            self.apply(change, running.timing.frame_log.as_ref());
        }
        host.end_layout_pass(now);
        let text_input = host.take_text_input_requests();
        if host.wants_layout() {
            self.setNeedsLayout();
        }
        self.cover_content_with_text_input_view();
        Some(AfterLayout {
            text_input,
            content_moved: change.is_some(),
        })
    }

    fn start_or_update_host(
        &self,
        running: &mut Running,
        view: ViewSize,
        now: HostTime,
    ) -> Option<()> {
        let appearance = self.appearance();
        match (running.host.as_mut(), running.waiting_app.take()) {
            (Some(host), _) => {
                host.resize(view, now);
                host.set_preferences(fallback_preferences(appearance), now);
            }
            (None, Some(app)) => {
                let host = self.start_host(
                    app,
                    StartingState {
                        view,
                        abilities: IOS_ABILITIES,
                        preferences: fallback_preferences(appearance),
                    },
                    now,
                );
                running.host = Some(host);
            }
            (None, None) => return None,
        }
        Some(())
    }

    fn cover_content_with_text_input_view(&self) {
        let Some(view) = self.text_input_view() else {
            return;
        };
        let bounds = self.bounds();
        let frame = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(
                bounds.size.width,
                self.contentSize().height + bounds.size.height,
            ),
        );
        if view.frame() != frame {
            view.setFrame(frame);
        }
    }

    fn apply(&self, change: ScrollerChange, frame_log: Option<&FrameLog>) {
        let width = self.bounds().size.width;
        let decelerating_before = self.isDecelerating();
        self.setContentSize(CGSize::new(width, change.extent));
        let offset = CGPoint::new(0.0, change.offset);
        match change.reason {
            ScrollReason::KeepAnchor => self.setContentOffset(offset),
            ScrollReason::Reveal | ScrollReason::Jump => {
                self.setContentOffset_animated(offset, false);
            }
        }
        if let Some(frame_log) = frame_log {
            frame_log.happening(
                "scroller set",
                &format!(
                "reason={:?} extent={:.1} offset={:.1} decelerating_before={} decelerating_after={}",
                change.reason,
                change.extent,
                change.offset,
                decelerating_before,
                    self.isDecelerating()
                ),
            );
        }
    }

    fn motion(&self) -> ScrollerMotion {
        if self.isDecelerating() {
            ScrollerMotion::Decelerating
        } else if self.isDragging() || self.isTracking() {
            ScrollerMotion::Dragging
        } else {
            ScrollerMotion::Settled
        }
    }

    fn view_size(&self) -> ViewSize {
        let bounds = self.bounds();
        // SAFETY: `traitCollection` is read on the main thread, which `MainThreadOnly` guarantees for `self`, from
        // a valid view, and returns a valid trait collection whose `displayScale` is a plain number.
        let scale = unsafe { self.traitCollection().displayScale() };
        ViewSize {
            width: bounds.size.width,
            height: bounds.size.height,
            scale: if scale > 0.0 { scale } else { 1.0 },
            covered: insets(self.safeAreaInsets()),
        }
    }

    fn appearance(&self) -> Appearance {
        // SAFETY: `traitCollection` is read on the main thread, which `MainThreadOnly` guarantees for `self`, from
        // a valid view, and returns a valid trait collection whose `userInterfaceStyle` is a plain enumeration.
        let style = unsafe { self.traitCollection().userInterfaceStyle() };
        if style == UIUserInterfaceStyle::Dark {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }
}

fn insets(edges: UIEdgeInsets) -> Insets {
    Insets {
        top: pixels_from_f64(edges.top),
        right: pixels_from_f64(edges.right),
        bottom: pixels_from_f64(edges.bottom),
        left: pixels_from_f64(edges.left),
    }
}

impl ProcessorDrawing {
    fn draw_frame(
        &mut self,
        host: &mut ScrollerHost<Box<dyn App>>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        let frame_started = Instant::now();
        let frame = host.frame(now);
        let frame_drawn = Instant::now();
        let mut image = Image::blank(host.frame_size().into());
        let Ok(()) = self
            .renderer
            .draw_frame(&frame.display_list, frame.scale, &mut image);
        let image_drawn = Instant::now();
        let presented = present(&self.drawing_view.layer(), &image, f64::from(frame.scale.0));
        if let Some(frame_log) = frame_log {
            match presented {
                Ok(()) => frame_log.frame_presented(frame_started, frame_drawn, image_drawn),
                Err(not_presented) => {
                    frame_log.happening("frame not presented", not_presented.reason());
                }
            }
        }
    }
}
