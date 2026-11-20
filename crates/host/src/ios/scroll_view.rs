use std::cell::{OnceCell, RefCell};
use std::time::Instant;

use drawing_vello::GraphicsCardRenderer;
use geometry::{Insets, pixels_from_f64};
use host_contract::{
    App, Appearance, HostTime, Lifecycle, ScrollReason, ScrollerMotion, TextInputRequest,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSTimer};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    UIColor, UIEdgeInsets, UIKeyboardWillChangeFrameNotification, UIResponder, UIScrollView,
    UIScrollViewContentInsetAdjustmentBehavior, UIScrollViewDelegate,
    UIScrollViewKeyboardDismissMode, UITraitEnvironment, UIUserInterfaceStyle, UIView,
    UIViewAutoresizing,
};

use super::IOS_ABILITIES;
use super::frame_drawing::FrameDrawing;
use super::keyboard_following::KeyboardFollowing;
use super::platform_services::{GeneralPasteboard, ImpactHaptics};
use super::text_input_view::TextInputView;
use crate::apple::{
    MainThreadWake, ScrollerChange, ScrollerHost, StartingState, ViewSize, WakeTimer,
};
use crate::fallback_preferences::fallback_preferences;
use crate::frame_log::FrameLog;
use host_contract::Preferences;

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
    drawing: FrameDrawing,
}

pub struct ScrollViewIvars {
    running: RefCell<Running>,
    text_input_view: OnceCell<Retained<TextInputView>>,
    keyboard: KeyboardFollowing,
    wake_timer: RefCell<WakeTimer>,
}

struct AfterLayout {
    text_input: Vec<TextInputRequest>,
    content_moved: bool,
    wake_at: Option<HostTime>,
    now: HostTime,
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

        #[unsafe(method(keyboardWillChangeFrame:))]
        fn keyboard_will_change_frame(&self, _notification: &NSNotification) {
            self.start_following_keyboard();
        }

        #[unsafe(method(wakeTimerFired:))]
        fn wake_timer_fired(&self, _timer: &NSTimer) {
            self.wake_app();
        }

        #[unsafe(method(followKeyboard:))]
        fn follow_keyboard(&self, _display_link: &CADisplayLink) {
            self.report_keyboard();
        }
    }

    unsafe impl NSObjectProtocol for HostScrollView {}

    unsafe impl UIScrollViewDelegate for HostScrollView {
        #[unsafe(method(scrollViewWillBeginDragging:))]
        fn will_begin_dragging(&self, _scroll_view: &UIScrollView) {
            self.start_following_keyboard();
        }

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
            drawing: FrameDrawing::new(drawing_view.clone()),
        };
        let keyboard = KeyboardFollowing::install(&root);
        let this = Self::alloc(mtm).set_ivars(ScrollViewIvars {
            running: RefCell::new(running),
            text_input_view: OnceCell::new(),
            keyboard,
            wake_timer: RefCell::new(WakeTimer::default()),
        });
        // SAFETY: `initWithFrame:` is UIScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        scroll_view.setAutoresizingMask(filling);
        scroll_view.setBackgroundColor(Some(&UIColor::clearColor()));
        scroll_view.setAlwaysBounceVertical(true);
        scroll_view.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        scroll_view
            .setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
        // SAFETY: the scroll view holds its delegate weakly, so the delegate must live as long as the scroll view
        // uses it. Here the delegate is the scroll view itself, so the two are one object and live exactly as long.
        unsafe { scroll_view.setDelegate(Some(ProtocolObject::from_ref(&*scroll_view))) };
        let text_input_view = TextInputView::new(mtm, &scroll_view);
        scroll_view.addSubview(&text_input_view);
        let _ = scroll_view.ivars().text_input_view.set(text_input_view);
        root.insertSubview_atIndex(&drawing_view, 0);
        root.insertSubview_atIndex(&scroll_view, 1);
        // SAFETY: the notification centre holds its observer weakly and stops calling it once it is freed, and the
        // scroll view defines `keyboardWillChangeFrame:`, taking the notification as its one argument.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &scroll_view,
                sel!(keyboardWillChangeFrame:),
                Some(UIKeyboardWillChangeFrameNotification),
                None,
            );
        }
        (root, scroll_view)
    }

    fn start_following_keyboard(&self) {
        let target: &AnyObject = self.as_ref();
        self.ivars().keyboard.start(target, sel!(followKeyboard:));
    }

    fn report_keyboard(&self) {
        let keyboard = &self.ivars().keyboard;
        if let Some(covered) = keyboard.moved(self.isTracking()) {
            self.note_happening("keyboard moved", &format!("covered={covered:?}"));
            if self
                .with_host(|host, now| host.set_keyboard(covered, now))
                .is_none()
            {
                keyboard.forget_last_move();
            }
        }
    }

    /// Writes `happening` with `details` to the frame log, if there is one.
    pub fn note_happening(&self, happening: &str, details: &str) {
        if let Ok(running) = self.ivars().running.try_borrow()
            && let Some(frame_log) = running.timing.frame_log.as_ref()
        {
            frame_log.happening(happening, details);
        }
    }

    /// Writes the moment the scene's window is made to the frame log, if there is one.
    pub fn note_window_opened(&self) {
        if let Some(frame_log) = self.ivars().running.borrow().timing.frame_log.as_ref() {
            frame_log.window_opened();
        }
    }

    /// Draws the app's frames with `renderer` from now on, on the graphics card.
    pub fn use_renderer(&self, renderer: GraphicsCardRenderer) {
        let mut running = self.ivars().running.borrow_mut();
        let running = &mut *running;
        running
            .drawing
            .use_renderer(renderer, running.timing.frame_log.as_ref());
        self.setNeedsLayout();
    }

    /// The frame log, if there is one, for `call` to write to.
    pub fn with_frame_log(&self, call: impl FnOnce(Option<&FrameLog>)) {
        call(self.ivars().running.borrow().timing.frame_log.as_ref());
    }

    /// Tells the app it is leaving the screen or is back, and draws only while it can be seen: a frame the app
    /// asks for in the background is drawn once it is back.
    pub fn set_lifecycle(&self, lifecycle: Lifecycle) {
        let mut running = self.ivars().running.borrow_mut();
        let now = HostTime(running.timing.started.elapsed());
        match lifecycle {
            Lifecycle::Background => running.drawing.set_visible(false),
            Lifecycle::Foreground => {
                running.drawing.set_visible(true);
                self.setNeedsLayout();
            }
            _ => {}
        }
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
        haptics_log: Option<FrameLog>,
        now: HostTime,
    ) -> ScrollerHost<Box<dyn App>> {
        let mut host = ScrollerHost::new(app, starting, now);
        host.use_clipboard(Box::new(GeneralPasteboard::new()));
        host.use_haptics(Box::new(ImpactHaptics::for_view(self, haptics_log)));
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
        if let Some(frame_log) = running.timing.frame_log.as_ref() {
            frame_log.happening("woken by a thread", "");
        }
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
        let wake_at = host.wake_at();
        drop(running);
        self.set_wake_timer(wake_at, now);
        Some(answer)
    }

    fn set_wake_timer(&self, wake_at: Option<HostTime>, now: HostTime) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: the scroll view answers `wakeTimerFired:` with the timer as its one argument, on the main thread.
        unsafe {
            self.ivars()
                .wake_timer
                .borrow_mut()
                .set(wake_at, now, target, sel!(wakeTimerFired:));
        }
    }

    fn wake_app(&self) {
        self.ivars().wake_timer.borrow_mut().fired();
        let _ = self.with_host(ScrollerHost::wake_if_due);
    }

    fn lay_out(&self) {
        let Some(after) = self.lay_out_pass() else {
            return;
        };
        self.set_wake_timer(after.wake_at, after.now);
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
        running
            .drawing
            .draw_if_wanted(host, running.timing.frame_log.as_mut(), now);
        let change = host.take_scroller_change();
        if let Some(change) = change {
            self.apply(change, running.timing.frame_log.as_ref());
        }
        host.end_layout_pass(now);
        let text_input = host.take_text_input_requests();
        if host.wants_layout() && !(running.drawing.holds_frames_back() && host.wants_frame()) {
            self.setNeedsLayout();
        }
        self.cover_content_with_text_input_view();
        Some(AfterLayout {
            text_input,
            content_moved: change.is_some(),
            wake_at: host.wake_at(),
            now,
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
                host.set_preferences(ios_preferences(appearance), now);
            }
            (None, Some(app)) => {
                let haptics_log = running
                    .timing
                    .frame_log
                    .as_ref()
                    .map(|_| FrameLog::new(running.timing.started));
                let host = self.start_host(
                    app,
                    StartingState {
                        view,
                        abilities: IOS_ABILITIES,
                        preferences: ios_preferences(appearance),
                    },
                    haptics_log,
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

/// The preferences the iOS host reports: the platform's appearance, the fallbacks for the rest, and body text at 17
/// points, the size of UIKit's body text at the default Dynamic Type setting.
fn ios_preferences(appearance: Appearance) -> Preferences {
    Preferences {
        body_text_size: IOS_BODY_TEXT_SIZE,
        ..fallback_preferences(appearance)
    }
}

const IOS_BODY_TEXT_SIZE: u16 = 17;
