use std::cell::{Cell, RefCell};
use std::time::Instant;

use drawing_skia::GraphicsCardRenderer;
use host_contract::{App, HostTime, PointerPhase, TimeZoneOffsets};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSControl, NSControlTextEditingDelegate, NSEvent, NSMenu, NSMenuDelegate, NSMenuItem,
    NSPasteboard, NSPasteboardType, NSResponder, NSServicesMenuRequestor, NSTextFieldDelegate,
    NSTextInputClient, NSTextView, NSView,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSNotification, NSObject, NSPoint, NSRange,
    NSRect, NSString, NSTimer,
};

use super::application::stop_application;
use super::host_input::KeysToApp;
use super::host_views::HostViews;
use super::platform_menu::show_highlight;
use super::scroll_view::HostScrollView;
use super::text_input_client::marked_text_attributes;
use host_apple::{MainThreadWake, ScrollerHost, system_time_zone_offsets};
use host_shared::{FirstUse, FrameLog, WarmUp};

mod following;
mod input;
mod laying_out;
mod menu_bar_items;
mod mouse;
mod placing;
mod platform_alerts;
mod platform_menus;
mod platform_services;
mod text_services;
mod warming_up;

use following::Following;
use text_services::register_for_text_services;

/// What the content view starts with: the app, waiting for the first layout pass, when the program started, and
/// the renderer its frames are drawn with.
pub struct Starting {
    pub app: Box<dyn App>,
    pub timing: Timing,
    pub renderer: GraphicsCardRenderer,
    pub first_use: FirstUse,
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
    warm_up: WarmUp,
}

pub struct ContentViewIvars {
    running: RefCell<Running>,
    ended: Cell<bool>,
    window_focused: Cell<bool>,
    lay_out_again: Cell<Option<MainThreadWake>>,
    warm_up_step: Cell<Option<MainThreadWake>>,
    following: RefCell<Following>,
    time_zone: RefCell<TimeZoneOffsets>,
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

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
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
            self.press_main_button(event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.drag_mouse(event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.release_main_button(event);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.press_secondary_button(event);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.release_secondary_button(event);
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
            self.choose_menu_bar_item(item);
        }

        #[unsafe(method(platformMenuItemChosen:))]
        fn platform_menu_item_chosen(&self, item: &NSMenuItem) {
            self.choose_platform_menu_item(item);
        }

        #[unsafe(method(alertFieldSelectionChanged:))]
        fn alert_field_selection_changed(&self, _notification: &NSNotification) {
            self.follow_selection_in_alert_field();
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            self.menu_bar_item_is_enabled(item)
        }

        #[unsafe(method_id(validRequestorForSendType:returnType:))]
        fn valid_requestor(
            &self,
            send_type: Option<&NSString>,
            return_type: Option<&NSString>,
        ) -> Option<Retained<AnyObject>> {
            self.requestor_for_service(send_type, return_type)
        }
    }

    unsafe impl NSObjectProtocol for HostContentView {}

    unsafe impl NSMenuDelegate for HostContentView {
        #[unsafe(method(menu:willHighlightItem:))]
        fn menu_will_highlight_item(&self, menu: &NSMenu, item: Option<&NSMenuItem>) {
            show_highlight(menu, item);
        }
    }

    unsafe impl NSControlTextEditingDelegate for HostContentView {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            self.tell_of_alert_text();
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_text_view_do_command(
            &self,
            _control: &NSControl,
            _text_view: &NSTextView,
            selector: Sel,
        ) -> bool {
            self.press_alert_button_for(selector)
        }
    }

    unsafe impl NSTextFieldDelegate for HostContentView {}

    unsafe impl NSServicesMenuRequestor for HostContentView {
        #[unsafe(method(writeSelectionToPasteboard:types:))]
        fn write_selection_to_pasteboard(
            &self,
            pasteboard: &NSPasteboard,
            _types: &NSArray<NSPasteboardType>,
        ) -> bool {
            self.write_selection_for_service(pasteboard)
        }

        #[unsafe(method(readSelectionFromPasteboard:))]
        fn read_selection_from_pasteboard(&self, pasteboard: &NSPasteboard) -> bool {
            self.read_selection_from_service(pasteboard)
        }
    }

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
            first_use,
        } = starting;
        let bounds = NSRect::new(NSPoint::ZERO, frame.size);
        let (drawing_view, views) = HostViews::new(mtm, bounds, renderer);
        let scroll_view = views.scroll_view.clone();
        let running = Running {
            waiting_app: Some(app),
            host: None,
            timing,
            views,
            visible: true,
            keys: KeysToApp::default(),
            warm_up: WarmUp::new(&first_use),
        };
        let this = Self::alloc(mtm).set_ivars(ContentViewIvars {
            running: RefCell::new(running),
            ended: Cell::new(false),
            window_focused: Cell::new(false),
            lay_out_again: Cell::new(None),
            warm_up_step: Cell::new(None),
            following: RefCell::new(Following::default()),
            time_zone: RefCell::new(system_time_zone_offsets()),
        });
        // SAFETY: `initWithFrame:` is NSView's designated initialiser, and takes a rectangle.
        let content_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        content_view.setWantsLayer(true);
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&scroll_view);
        content_view.setNeedsLayout(true);
        content_view.track_the_mouse();
        content_view.follow_system_changes();
        register_for_text_services(mtm);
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
            .ivars()
            .warm_up_step
            .set(Some(content_view.warm_up_step_wake()));
        content_view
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
        self.close_open_menu();
        self.close_open_alert();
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
