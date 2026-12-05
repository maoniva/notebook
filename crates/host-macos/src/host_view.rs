use std::cell::{Cell, RefCell};
use std::time::Instant;

use drawing::FontData;
use drawing_skia::GraphicsCardRenderer;
use host_contract::{App, HostAbilities, HostTime, Lifecycle, PointerButton, PointerPhase};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSMenuItem, NSResponder, NSTextInputClient, NSView};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSObject, NSPoint, NSRange, NSRect, NSTimer,
};

use super::application::stop_application;
use super::host_input::KeysToApp;
use super::host_views::{HostViews, lay_out_pass, preferences_of, view_size_of, window_growth_of};
use super::macos_abilities;
use super::menu_bar::action_of;
use super::pasteboard::Pasteboard;
use super::scroll_view::HostScrollView;
use super::text_input_client::marked_text_attributes;
use super::trackpad_haptics::TrackpadHaptics;
use host_apple::{
    MainThreadWake, ScrollerHost, StartingState, SyncedKeychain, signed_for_keychain,
};
use host_shared::FrameLog;

mod following;
mod input;
mod placing;

use following::Following;

/// What the content view starts with: the app, waiting for the first layout pass, when the program started, and
/// the renderer its frames are drawn with.
pub struct Starting {
    pub app: Box<dyn App>,
    pub timing: Timing,
    pub renderer: GraphicsCardRenderer,
    /// When given, the fonts of a warm-up frame drawn off the screen before the first frame.
    pub warm_up_fonts: Option<Vec<FontData>>,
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
    keys: KeysToApp,
}

pub struct ContentViewIvars {
    running: RefCell<Running>,
    ended: Cell<bool>,
    window_focused: Cell<bool>,
    lay_out_again: Cell<Option<MainThreadWake>>,
    following: RefCell<Following>,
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

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.press_key(event);
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            self.release_key(event);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Down, Some(PointerButton::Primary));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Move, None);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Up, Some(PointerButton::Primary));
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Down, Some(PointerButton::Secondary));
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Up, Some(PointerButton::Secondary));
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Move, None);
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Enter, None);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, event: &NSEvent) {
            self.send_mouse(event, PointerPhase::Leave, None);
        }

        #[unsafe(method(cursorUpdate:))]
        fn cursor_update(&self, _event: &NSEvent) {
            self.show_pointer_shape();
        }

        #[unsafe(method(wakeTimerFired:))]
        fn wake_timer_fired(&self, _timer: &NSTimer) {
            self.wake_app();
        }

        #[unsafe(method(windowGrowthStep:))]
        fn window_growth_step(&self, _timer: &NSTimer) {
            self.step_window_growth();
        }

        #[unsafe(method(menuBarItemChosen:))]
        fn menu_bar_item_chosen(&self, item: &NSMenuItem) {
            if let Some(action) = action_of(item) {
                self.with_host(|host, now| host.choose_menu_bar_item(action, now));
            }
        }
    }

    unsafe impl NSObjectProtocol for HostContentView {}

    unsafe impl NSTextInputClient for HostContentView {
        #[unsafe(method(insertText:replacementRange:))]
        unsafe fn insert_text_for_appkit(&self, string: &AnyObject, replacement_range: NSRange) {
            self.insert_text(string, replacement_range);
        }

        #[unsafe(method(doCommandBySelector:))]
        unsafe fn do_command_for_appkit(&self, selector: Sel) {
            self.do_command(selector);
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        unsafe fn set_marked_text_for_appkit(
            &self,
            string: &AnyObject,
            selected_range: NSRange,
            replacement_range: NSRange,
        ) {
            self.set_marked_text(string, selected_range, replacement_range);
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text_for_appkit(&self) {
            self.unmark_text();
        }

        #[unsafe(method(selectedRange))]
        fn selected_range_for_appkit(&self) -> NSRange {
            self.selected_range()
        }

        #[unsafe(method(markedRange))]
        fn marked_range_for_appkit(&self) -> NSRange {
            self.marked_range()
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text_for_appkit(&self) -> bool {
            self.has_marked_text()
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        unsafe fn attributed_substring_for_appkit(
            &self,
            range: NSRange,
            actual_range: *mut NSRange,
        ) -> Option<Retained<NSAttributedString>> {
            self.attributed_substring(range, actual_range)
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes_for_appkit(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            marked_text_attributes()
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        unsafe fn first_rect_for_appkit(
            &self,
            range: NSRange,
            actual_range: *mut NSRange,
        ) -> NSRect {
            self.first_rect_for_range(range, actual_range)
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index_for_appkit(&self, point: NSPoint) -> usize {
            self.character_index_for_point(point)
        }
    }
);

impl HostContentView {
    /// The window's content view, `frame` large, holding the layer the app's frames are drawn into and, over it, a
    /// transparent scroll view that takes the person's scrolling. The app is started at its first layout pass, and
    /// its frames are drawn with the renderer it starts with.
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect, starting: Starting) -> Retained<Self> {
        let Starting {
            app,
            timing,
            renderer,
            warm_up_fonts,
        } = starting;
        let bounds = NSRect::new(NSPoint::ZERO, frame.size);
        let (drawing_view, mut views) = HostViews::new(mtm, bounds, renderer);
        if let Some(fonts) = warm_up_fonts {
            let drawn = views.drawing.draw_warm_up_frame(&fonts);
            if let Some(frame_log) = &timing.frame_log {
                frame_log.warm_up_frame_drawn(
                    drawn.map_err(|not_presented| not_presented.reason()),
                    None,
                );
            }
        }
        let scroll_view = views.scroll_view.clone();
        let running = Running {
            waiting_app: Some(app),
            host: None,
            timing,
            views,
            visible: true,
            keys: KeysToApp::default(),
        };
        let this = Self::alloc(mtm).set_ivars(ContentViewIvars {
            running: RefCell::new(running),
            ended: Cell::new(false),
            window_focused: Cell::new(false),
            lay_out_again: Cell::new(None),
            following: RefCell::new(Following::default()),
        });
        // SAFETY: `initWithFrame:` is NSView's designated initialiser, and takes a rectangle.
        let content_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        content_view.setWantsLayer(true);
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&scroll_view);
        content_view.setNeedsLayout(true);
        content_view.track_the_mouse();
        let weak_content_view = Weak::new(&*content_view);
        content_view
            .ivars()
            .lay_out_again
            .set(Some(MainThreadWake::new(mtm, move || {
                if let Some(content_view) = weak_content_view.load() {
                    content_view.setNeedsLayout(true);
                }
            })));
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

    /// Tells the app the window gained or lost the keyboard's focus, or tells it when it starts if it has not yet.
    pub fn set_focus(&self, focused: bool) {
        self.ivars().window_focused.set(focused);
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

    fn with_host<R>(
        &self,
        change: impl FnOnce(&mut ScrollerHost<Box<dyn App>>, HostTime) -> R,
    ) -> Option<R> {
        self.with_running(|running, now| running.host.as_mut().map(|host| change(host, now)))
            .flatten()
    }

    fn with_running<R>(&self, change: impl FnOnce(&mut Running, HostTime) -> R) -> Option<R> {
        let (answer, wants_close) = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return None;
            };
            let now = HostTime(running.timing.started.elapsed());
            let answer = change(&mut running, now);
            let wants_close = running.host.as_ref().is_some_and(|host| {
                if host.wants_layout() {
                    self.setNeedsLayout(true);
                }
                host.wants_close()
            });
            (answer, wants_close)
        };
        self.follow_app();
        if wants_close {
            self.end_program();
        }
        Some(answer)
    }

    fn lay_out(&self) {
        let wants_close = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            self.lay_out_running(&mut running)
        };
        self.follow_app();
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
        let keeps_secrets = starting.abilities.secrets == host_contract::Secrets::Shared;
        let mut host = ScrollerHost::new(app, starting, now);
        host.use_clipboard(Box::new(Pasteboard::general()));
        if keeps_secrets {
            host.use_key_store(Box::new(SyncedKeychain));
        }
        host.use_haptics(Box::new(TrackpadHaptics::of_default_performer()));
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
        let window_growth = window_growth_of(self);
        let host = match (running.host.as_mut(), running.waiting_app.take()) {
            (Some(host), _) => {
                host.resize(view, now);
                host.set_preferences(preferences, now);
                host.set_window_growth(window_growth, now);
                host
            }
            (None, Some(app)) => {
                let mut host = self.start_host(
                    app,
                    StartingState {
                        view,
                        abilities: HostAbilities {
                            window_growth,
                            ..macos_abilities(signed_for_keychain())
                        },
                        preferences,
                        window_focused: self.ivars().window_focused.get(),
                    },
                    now,
                );
                if let Some(place) = self.window_place_now() {
                    host.report_window_place(place, now);
                }
                running.host.insert(host)
            }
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
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            let Running { views, timing, .. } = &mut *running;
            views.report_frames_left(timing.frame_log.as_ref());
        } else {
            eprintln!("notebook: the frames left to finish went uncounted: the window was busy");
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
