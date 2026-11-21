use std::cell::{Cell, OnceCell, RefCell};
use std::time::Instant;

use drawing_vello::GraphicsCardRenderer;
use geometry::{Insets, pixels_from_f64};
use host_contract::{
    App, Appearance, HostTime, Lifecycle, ScrollerMotion, ScrollerName, TextInputRequest,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSTimer};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    UIColor, UIEdgeInsets, UIGestureRecognizer, UIKeyboardWillChangeFrameNotification, UIResponder,
    UIScrollView, UIScrollViewContentInsetAdjustmentBehavior, UIScrollViewDelegate,
    UIScrollViewKeyboardDismissMode, UITraitEnvironment, UIUserInterfaceStyle, UIView,
    UIViewAutoresizing,
};

mod child_scroll_views;
mod platform_following;
mod root_view;
mod scroller_applying;

use super::IOS_ABILITIES;
use super::frame_drawing::FrameDrawing;
use super::keyboard_following::KeyboardFollowing;
use super::paste_control::PlatformPasteControl;
use super::platform_services::{GeneralPasteboard, ImpactHaptics};
use super::text_input_view::TextInputView;
use crate::apple::{
    MainThreadWake, ScrollViewPlace, ScrollerHost, StartingState, ViewSize, WakeTimer,
};
use crate::frame_log::FrameLog;
use child_scroll_views::ChildScrollViews;
use platform_following::ios_preferences;
use root_view::HostRootView;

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
    paste_control: OnceCell<PlatformPasteControl>,
    keyboard: KeyboardFollowing,
    wake_timer: RefCell<WakeTimer>,
    scroller: Cell<Option<ScrollerName>>,
    children: RefCell<ChildScrollViews>,
}

struct AfterLayout {
    text_input: Vec<TextInputRequest>,
    edit_menu_wanted: bool,
    pasted_formats: Option<Vec<String>>,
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
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            self.lets_gesture_begin(recognizer)
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn trait_collection_did_change(&self, _previous: Option<&objc2_ui_kit::UITraitCollection>) {
            self.need_layout();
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
        #[unsafe(method(scrollViewDidScroll:))]
        fn did_scroll(&self, _scroll_view: &UIScrollView) {
            self.need_layout();
        }

        #[unsafe(method(scrollViewWillBeginDragging:))]
        fn will_begin_dragging(&self, _scroll_view: &UIScrollView) {
            self.start_following_keyboard();
        }

        #[unsafe(method(scrollViewDidEndDecelerating:))]
        fn did_end_decelerating(&self, _scroll_view: &UIScrollView) {
            self.need_layout();
        }

        #[unsafe(method(scrollViewDidEndDragging:willDecelerate:))]
        fn did_end_dragging(&self, _scroll_view: &UIScrollView, _will_decelerate: bool) {
            self.need_layout();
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
        let root = HostRootView::new(mtm, frame);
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
            paste_control: OnceCell::new(),
            keyboard,
            wake_timer: RefCell::new(WakeTimer::default()),
            scroller: Cell::new(None),
            children: RefCell::new(ChildScrollViews::default()),
        });
        // SAFETY: `initWithFrame:` is UIScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        scroll_view.setAutoresizingMask(filling);
        scroll_view.setBackgroundColor(Some(&UIColor::clearColor()));
        scroll_view.setAlwaysBounceVertical(true);
        scroll_view.setDelaysContentTouches(false);
        scroll_view.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        scroll_view
            .setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
        // SAFETY: the scroll view holds its delegate weakly, so the delegate must live as long as the scroll view
        // uses it. Here the delegate is the scroll view itself, so the two are one object and live exactly as long.
        unsafe { scroll_view.setDelegate(Some(ProtocolObject::from_ref(&*scroll_view))) };
        let text_input_view = TextInputView::new(mtm, &scroll_view);
        scroll_view.addSubview(&text_input_view);
        root.insertSubview_atIndex(&drawing_view, 0);
        root.insertSubview_atIndex(&scroll_view, 1);
        root.lay_out_with(&scroll_view);
        let paste_control = PlatformPasteControl::on(&root, &text_input_view, mtm);
        let _ = scroll_view.ivars().paste_control.set(paste_control);
        let _ = scroll_view.ivars().text_input_view.set(text_input_view);
        let center = NSNotificationCenter::defaultCenter();
        let (observer, selector) = (&*scroll_view, sel!(keyboardWillChangeFrame:));
        // SAFETY: the name is a constant string that UIKit defines and never frees.
        let name = unsafe { UIKeyboardWillChangeFrameNotification };
        // SAFETY: the notification centre holds its observer weakly and stops calling it once it is freed, and the
        // scroll view defines `keyboardWillChangeFrame:`, taking the notification as its one argument.
        unsafe { center.addObserver_selector_name_object(observer, selector, Some(name), None) };
        (Retained::into_super(root), scroll_view)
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
        self.need_layout();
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
                self.need_layout();
            }
            Lifecycle::CloseRequested => {}
        }
        if let Some(host) = running.host.as_mut() {
            host.set_lifecycle(lifecycle, now);
            if host.wants_layout() {
                self.need_layout();
            }
        }
    }

    fn start_host(
        &self,
        app: Box<dyn App>,
        starting: StartingState,
        now: HostTime,
    ) -> ScrollerHost<Box<dyn App>> {
        let mut host = ScrollerHost::new(app, starting, now);
        host.use_clipboard(Box::new(GeneralPasteboard::new()));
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
                self.need_layout();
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
        self.need_layout();
        if let Some(root) = self.root() {
            root.layoutIfNeeded();
        }
    }

    /// Whether `recognizer` may begin: the scroll view's own pan never begins where the app answers
    /// `HitKind::Toolbar`, so a finger's pan that starts on the toolbar, on its row's scroll view as on the rest of
    /// it, leaves the notebook where it is.
    fn lets_gesture_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
        let pan = self.panGestureRecognizer();
        let pan: &UIGestureRecognizer = &pan;
        let toolbar_holds_notebook = std::ptr::eq(pan, recognizer)
            && self
                .text_input_view()
                .is_some_and(|view| view.gesture_starts_on_toolbar(recognizer));
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView as
        // here, and is called with the argument UIKit passed.
        !toolbar_holds_notebook
            && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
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
            self.need_layout();
        }
        let wake_at = host.wake_at();
        drop(running);
        self.set_wake_timer(wake_at, now);
        Some(answer)
    }

    pub(super) fn lay_out(&self) {
        let Some(after) = self.lay_out_pass() else {
            return;
        };
        self.set_wake_timer(after.wake_at, after.now);
        if let Some(view) = self.text_input_view() {
            if after.content_moved {
                view.redraw_selection();
            }
            view.follow(after.text_input);
            if let Some(formats) = after.pasted_formats {
                view.accept_pasted_formats(&formats);
            }
            if after.edit_menu_wanted {
                view.show_edit_menu();
            }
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
        if let Some(name) = self.ivars().scroller.get() {
            let place = ScrollViewPlace {
                scroller: name,
                scroller_offset: offset,
                motion,
            };
            host.move_scroller(place, now);
        }
        self.ivars().children.borrow().report(host, now);
        running
            .drawing
            .draw_if_wanted(host, running.timing.frame_log.as_mut(), now);
        let changes = host.take_scroller_changes();
        let mut content_moved = false;
        for change in changes {
            content_moved |= self.apply(change, running.timing.frame_log.as_ref());
        }
        self.ivars().children.borrow().place(self.contentOffset());
        host.end_layout_pass(now);
        let text_input = host.take_text_input_requests();
        if host.wants_layout() && !(running.drawing.holds_frames_back() && host.wants_frame()) {
            self.need_layout();
        }
        self.cover_content_with_text_input_view();
        if let Some(paste_control) = self.ivars().paste_control.get() {
            paste_control.place(host.paste_control());
        }
        Some(AfterLayout {
            text_input,
            edit_menu_wanted: host.take_edit_menu_wanted(),
            pasted_formats: host.take_pasted_formats(),
            content_moved,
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
                let mut host = self.start_host(
                    app,
                    StartingState {
                        view,
                        abilities: IOS_ABILITIES,
                        preferences: ios_preferences(appearance),
                    },
                    now,
                );
                host.use_haptics(Box::new(ImpactHaptics::for_view(self, haptics_log)));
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

    fn motion(&self) -> ScrollerMotion {
        if self.isDecelerating() {
            ScrollerMotion::Decelerating
        } else if self.isDragging()
            || (self.isTracking()
                && !self.toolbar_holds_finger()
                && !self.ivars().children.borrow().any_held_or_moving())
        {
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
