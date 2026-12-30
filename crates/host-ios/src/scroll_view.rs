use std::cell::{Cell, OnceCell, RefCell};
use std::time::Instant;

use drawing_skia::GraphicsCardRenderer;
use host_contract::{App, HostTime, Lifecycle, ScrollerMotion, ScrollerName};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSTimer};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    UIColor, UIGestureRecognizer, UIKeyboardWillChangeFrameNotification, UIResponder, UIScrollView,
    UIScrollViewContentInsetAdjustmentBehavior, UIScrollViewDelegate,
    UIScrollViewKeyboardDismissMode, UITextField, UIView, UIViewAutoresizing,
};

mod child_scroll_views;
mod held_frames;
mod layout_pass;
mod moving_refreshes;
mod notebook_pan;
mod over_selection_view;
mod platform_alerts;
mod platform_day_pickers;
mod platform_following;
mod platform_menus;
mod root_view;
mod scroller_applying;
mod sheet_showing;
mod shown_over_app;
mod text_input_answering;
mod text_scrolling;
mod warming_up;

use super::IOS_ABILITIES;
use super::commit_ends::CommitEnds;
use super::frame_drawing::FrameDrawing;
use super::frame_watcher::{FrameCause, tell_frame_watcher};
use super::held_row_lifting::HeldRowLifting;
use super::keyboard_following::KeyboardFollowing;
use super::platform_services::{GeneralPasteboard, ImpactHaptics};
use super::platform_views_in_place::{PlatformViewsInPlace, SegmentedControlSizes};
use super::system_text_checker::SystemTextChecker;
use super::text_input_place::TextInputAnswering;
use super::text_input_view::TextInputView;
use super::typing_turn::TypingTurn;
use child_scroll_views::{ChildScrollViews, UiKitChildScrollViews};
use host_apple::{
    MainThreadWake, ScrollerHost, StartingState, SyncedKeychain, ViewSize, WakeTimer,
};
use host_shared::{FirstUse, FrameLog, WarmUp};
use moving_refreshes::MovingRefreshes;
pub use notebook_pan::{is_pan_of_a_scroll_view, is_pan_of_the_window, pan_is_across};
use platform_following::SystemPreferences;
pub use platform_following::{insets, moved_rect};
use platform_menus::MenuShowing;
use root_view::HostRootView;
use sheet_showing::SheetShowing;
use shown_over_app::ShownOverApp;

/// The app, waiting for the scroll view's first layout pass, and what the host needs to start it.
pub struct Launch {
    pub app: Box<dyn App>,
    pub first_use: FirstUse,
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
    warm_up: WarmUp,
}

pub struct ScrollViewIvars {
    running: RefCell<Running>,
    over_selection_view: Retained<UIView>,
    text_input_view: OnceCell<Retained<TextInputView>>,
    text_input_answering: Cell<TextInputAnswering>,
    views_in_place: OnceCell<PlatformViewsInPlace>,
    menu: MenuShowing,
    held_row_lifting: OnceCell<Retained<HeldRowLifting>>,
    shown_over_app: ShownOverApp,
    keyboard: KeyboardFollowing,
    wake_timer: RefCell<WakeTimer>,
    scroller: Cell<Option<ScrollerName>>,
    children: RefCell<ChildScrollViews>,
    moving_refreshes: MovingRefreshes,
    held_frame_refresh: MovingRefreshes,
    commit_ends: OnceCell<CommitEnds>,
    typing_turn: Cell<TypingTurn>,
    before_commits: OnceCell<CommitEnds>,
    warm_up_step: OnceCell<MainThreadWake>,
    system_preferences: RefCell<SystemPreferences>,
    sheet: RefCell<SheetShowing>,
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
            self.keep_over_selection_view_on_screen();
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            self.lets_pan_begin_where_the_notebook_takes_it(recognizer)
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn trait_collection_did_change(&self, _previous: Option<&objc2_ui_kit::UITraitCollection>) {
            self.need_layout();
        }

        #[unsafe(method(keyboardWillChangeFrame:))]
        fn keyboard_will_change_frame(&self, notification: &NSNotification) {
            self.follow_announced_keyboard_move(notification);
            self.start_following_keyboard();
        }

        #[unsafe(method(alertFieldChanged:))]
        fn alert_field_changed(&self, _field: &UITextField) {
            self.tell_of_alert_text();
        }

        #[unsafe(method(wakeTimerFired:))]
        fn wake_timer_fired(&self, _timer: &NSTimer) {
            self.wake_app();
        }

        #[unsafe(method(wakeForShownOverApp:))]
        fn wake_after_a_pause(&self, _argument: Option<&AnyObject>) {
            self.wake_for_shown_over_app();
        }

        #[unsafe(method(followKeyboard:))]
        fn follow_keyboard(&self, display_link: &CADisplayLink) {
            self.report_keyboard(display_link);
        }

        #[unsafe(method(keepMovingRefreshRate:))]
        fn keep_moving_refresh_rate(&self, _display_link: &CADisplayLink) {}

        #[unsafe(method(presentHeldFrame:))]
        fn present_held_frame(&self, _display_link: &CADisplayLink) {
            self.ivars().held_frame_refresh.stop();
            tell_frame_watcher(|watcher| watcher.frame_asked(FrameCause::HeldFrame));
            self.need_layout();
        }
    }

    unsafe impl NSObjectProtocol for HostScrollView {}

    unsafe impl UIScrollViewDelegate for HostScrollView {
        #[unsafe(method(scrollViewDidScroll:))]
        fn did_scroll(&self, _scroll_view: &UIScrollView) {
            tell_frame_watcher(|watcher| watcher.frame_asked(FrameCause::Scroll));
            self.need_layout();
        }

        #[unsafe(method(scrollViewWillBeginDragging:))]
        fn will_begin_dragging(&self, _scroll_view: &UIScrollView) {
            self.ivars().keyboard.end_announced_move();
            self.start_following_keyboard();
            self.start_moving_refreshes();
        }

        #[unsafe(method(scrollViewDidEndDecelerating:))]
        fn did_end_decelerating(&self, _scroll_view: &UIScrollView) {
            self.ivars().moving_refreshes.stop();
            self.need_layout();
        }

        #[unsafe(method(scrollViewDidEndDragging:willDecelerate:))]
        fn did_end_dragging(&self, _scroll_view: &UIScrollView, will_decelerate: bool) {
            if !will_decelerate {
                self.ivars().moving_refreshes.stop();
            }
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
        let over_selection_view = UIView::initWithFrame(UIView::alloc(mtm), frame);
        over_selection_view.setUserInteractionEnabled(false);
        let running = Running {
            waiting_app: Some(launch.app),
            host: None,
            timing: launch.timing,
            drawing: FrameDrawing::new(drawing_view.clone()),
            warm_up: WarmUp::new(&launch.first_use),
        };
        let keyboard = KeyboardFollowing::install(&root);
        let this = Self::alloc(mtm).set_ivars(ScrollViewIvars {
            running: RefCell::new(running),
            over_selection_view,
            text_input_view: OnceCell::new(),
            text_input_answering: Cell::new(TextInputAnswering::default()),
            views_in_place: OnceCell::new(),
            menu: MenuShowing::default(),
            held_row_lifting: OnceCell::new(),
            shown_over_app: ShownOverApp::default(),
            keyboard,
            wake_timer: RefCell::new(WakeTimer::default()),
            scroller: Cell::new(None),
            children: RefCell::new(ChildScrollViews::default()),
            moving_refreshes: MovingRefreshes::default(),
            held_frame_refresh: MovingRefreshes::default(),
            commit_ends: OnceCell::new(),
            typing_turn: Cell::new(TypingTurn::default()),
            before_commits: OnceCell::new(),
            warm_up_step: OnceCell::new(),
            system_preferences: RefCell::new(SystemPreferences::read()),
            sheet: RefCell::new(SheetShowing::default()),
        });
        // SAFETY: `initWithFrame:` is UIScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        scroll_view.setAutoresizingMask(filling);
        scroll_view.setBackgroundColor(Some(&UIColor::clearColor()));
        scroll_view.scroll_as_the_app_expects();
        // SAFETY: the scroll view holds its delegate weakly, so the delegate must live as long as the scroll view
        // uses it. Here the delegate is the scroll view itself, so the two are one object and live exactly as long.
        unsafe { scroll_view.setDelegate(Some(ProtocolObject::from_ref(&*scroll_view))) };
        let text_input_view = TextInputView::new(mtm, &scroll_view);
        scroll_view.addSubview(&text_input_view);
        scroll_view.addSubview(&scroll_view.ivars().over_selection_view);
        root.insertSubview_atIndex(&drawing_view, 0);
        root.insertSubview_atIndex(&scroll_view, 1);
        root.lay_out_with(&scroll_view);
        let ivars = scroll_view.ivars();
        let _ = (ivars.views_in_place).set(PlatformViewsInPlace::on(&root, &text_input_view, mtm));
        let _ = (ivars.held_row_lifting).set(HeldRowLifting::on(&root, &scroll_view, mtm));
        scroll_view.install_wakes_for_shown_by_platform();
        let _ = ivars.text_input_view.set(text_input_view);
        scroll_view.install_warm_up_step_wake();
        scroll_view.present_frames_held_at_commit_ends(mtm);
        scroll_view.lay_out_typing_turns_before_commit(mtm);
        scroll_view.follow_system_changes();
        (Retained::into_super(root), scroll_view)
    }

    fn install_wakes_for_shown_by_platform(&self) {
        self.install_next_menu_wake();
        self.install_wake_for_shown_over_app();
    }

    fn scroll_as_the_app_expects(&self) {
        self.setAlwaysBounceVertical(true);
        self.setDelaysContentTouches(false);
        self.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        self.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
    }

    fn follow_system_changes(&self) {
        self.hear_of_keyboard_moves();
        self.follow_system_time_zone_changes();
    }

    fn hear_of_keyboard_moves(&self) {
        let center = NSNotificationCenter::defaultCenter();
        let (observer, selector) = (self, sel!(keyboardWillChangeFrame:));
        // SAFETY: the name is a constant string that UIKit defines and never frees.
        let name = unsafe { UIKeyboardWillChangeFrameNotification };
        // SAFETY: the notification centre holds its observer weakly and stops calling it once it is freed, and the
        // scroll view defines `keyboardWillChangeFrame:`, taking the notification as its one argument.
        unsafe { center.addObserver_selector_name_object(observer, selector, Some(name), None) };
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
                self.read_capitals_switch();
                self.need_layout();
            }
            Lifecycle::CloseRequested => {}
        }
        if let Some(host) = running.host.as_mut() {
            host.set_lifecycle(lifecycle, now);
            if host.wants_layout() {
                self.need_layout();
            }
            let to_follow = host.take_shown_by_platform_to_follow();
            drop(running);
            self.follow_shown_by_platform(to_follow);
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
        host.use_key_store(Box::new(SyncedKeychain));
        host.use_segmented_controls(Box::new(SegmentedControlSizes::new(self.mtm())));
        host.use_spelling_suggester(Box::new(SystemTextChecker::default()));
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
            tell_frame_watcher(|watcher| watcher.frame_asked(FrameCause::ThreadWake));
            host.pass_thread_wakes(now);
            if host.wants_layout() {
                self.need_layout();
            }
            let to_follow = host.take_shown_by_platform_to_follow();
            drop(running);
            self.follow_shown_by_platform(to_follow);
        }
    }

    fn start_moving_refreshes(&self) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: the scroll view defines `keepMovingRefreshRate:` taking the display link as its one argument.
        unsafe { (self.ivars().moving_refreshes).start(target, sel!(keepMovingRefreshRate:)) };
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
        let call_started = Instant::now();
        let answer = call(host, now);
        tell_frame_watcher(|watcher| watcher.events_passed(call_started.elapsed()));
        if host.wants_layout() {
            self.need_layout();
        }
        let wake_at = host.wake_at();
        let to_follow = host.take_shown_by_platform_to_follow();
        drop(running);
        self.set_wake_timer(wake_at, now);
        self.follow_shown_by_platform(to_follow);
        Some(answer)
    }

    fn start_or_update_host(
        &self,
        running: &mut Running,
        view: ViewSize,
        now: HostTime,
    ) -> Option<()> {
        let preferences = self.preferences();
        match (running.host.as_mut(), running.waiting_app.take()) {
            (Some(host), _) => {
                host.resize(view, now);
                host.set_preferences(preferences, now);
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
                        preferences,
                        window_focused: false,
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
}
