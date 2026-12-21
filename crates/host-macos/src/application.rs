use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;
use std::time::Instant;

use drawing_skia::RendererPreparation;
use host_contract::{App, ScreenPosition};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSMenuItem,
    NSScreen, NSTitlebarSeparatorStyle, NSToolbar, NSWindow, NSWindowDelegate,
    NSWindowOcclusionState, NSWindowStyleMask, NSWindowTitleVisibility, NSWindowToolbarStyle,
    NSWorkspace,
};
use objc2_foundation::{
    NSDictionary, NSIntersectsRect, NSKeyValueObservingOptions, NSNotification,
    NSNotificationCenter, NSObject, NSObjectNSKeyValueObserverRegistration, NSObjectProtocol,
    NSPoint, NSRect, NSSize, NSString, NSSystemTimeZoneDidChangeNotification, ns_string,
};

use super::host_view::{HostContentView, Starting, Timing};
use super::host_window::HostWindow;
use super::window_placing::frame_top_left;
use super::window_watcher::tell_watcher;
use super::{RunError, ScreenRegion, WINDOW_REGION_VARIABLE, WindowOptions};
use host_apple::note_graphics_card_ready;
use host_shared::{FirstUse, FrameLog};

struct Launch {
    app: Box<dyn App>,
    timing: Timing,
    title: String,
    size: NSSize,
    renderer_preparation: RendererPreparation,
    first_use: FirstUse,
}

pub struct AppDelegateIvars {
    launch: RefCell<Option<Launch>>,
    graphics_card_unavailable: RefCell<Option<String>>,
    window: OnceCell<Retained<HostWindow>>,
    content_view: OnceCell<Retained<HostContentView>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostAppDelegate"]
    #[ivars = AppDelegateIvars]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    impl AppDelegate {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_voiceover(
            &self,
            _key_path: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&NSDictionary>,
            _context: *mut c_void,
        ) {
            if let Some(window) = self.ivars().window.get() {
                window.follow_voiceover();
            }
        }

        #[unsafe(method(systemTimeZoneDidChange:))]
        fn system_time_zone_did_change(&self, _notification: &NSNotification) {
            if let Some(content_view) = self.ivars().content_view.get() {
                content_view.follow_system_time_zone();
            }
        }
    }

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn application_did_finish_launching(&self, _notification: &NSNotification) {
            self.open_window();
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn application_should_terminate(
            &self,
            _sender: &NSApplication,
        ) -> NSApplicationTerminateReply {
            self.terminate_reply()
        }
    }

    unsafe impl NSWindowDelegate for AppDelegate {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            self.request_close();
            false
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _notification: &NSNotification) {
            self.set_focus(true);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            self.set_focus(false);
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn window_did_change_occlusion_state(&self, _notification: &NSNotification) {
            self.note_occlusion();
        }

        #[unsafe(method(windowWillEnterFullScreen:))]
        fn window_will_enter_full_screen(&self, _notification: &NSNotification) {
            if let Some(window) = self.ivars().window.get() {
                window.setToolbar(None);
                window.apply_chrome_opacity_again();
            }
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn window_did_enter_full_screen(&self, _notification: &NSNotification) {
            if let Some(window) = self.ivars().window.get() {
                window.apply_chrome_opacity_again();
            }
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn window_did_exit_full_screen(&self, _notification: &NSNotification) {
            self.show_empty_window_toolbar_again();
        }

        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn window_did_fail_to_enter_full_screen(&self, _window: &NSWindow) {
            self.show_empty_window_toolbar_again();
        }

        #[unsafe(method(windowDidMove:))]
        fn window_did_move(&self, _notification: &NSNotification) {
            self.report_window_place();
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, _notification: &NSNotification) {
            self.report_window_place();
        }
    }
);

/// Runs `app` in one window until it closes, telling the window watcher, if there is one, when it opens. The graphics
/// card is made ready on a thread of its own from the start, while `AppKit` launches.
pub fn run(app: Box<dyn App>, options: WindowOptions) -> Result<(), RunError> {
    let started = Instant::now();
    let renderer_preparation = RendererPreparation::start();
    let mtm = MainThreadMarker::new().expect("the macOS host is run on the main thread");
    let frame_log = options.frame_log.map(FrameLog::new);
    if let Some(frame_log) = &frame_log {
        frame_log.program_started();
        frame_log.app_made(started);
    }
    let quit_title = format!("Quit {}", options.title);
    let launch = Launch {
        app,
        timing: Timing { started, frame_log },
        title: options.title,
        size: NSSize::new(
            f64::from(options.surface_size.width),
            f64::from(options.surface_size.height),
        ),
        renderer_preparation,
        first_use: options.first_use,
    };
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = AppDelegate::new(mtm, launch);
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    application.setMainMenu(Some(&main_menu(mtm, &quit_title)));
    application.run();
    delegate.stop_watching_voiceover();
    delegate
        .ivars()
        .graphics_card_unavailable
        .take()
        .map_or(Ok(()), |why| Err(RunError::GraphicsCardUnavailable(why)))
}

/// A window with no title bar, whose content reaches its top, `size` points inside.
///
/// Its empty toolbar gives it the larger corners of current Mac apps and moves its buttons in from them.
///
/// It is centred on the screen, or at the top left corner of the region `HOST_WINDOW_REGION` names and fitted into
/// it, when it names one.
#[must_use]
pub fn make_window(mtm: MainThreadMarker, title: &str, size: NSSize) -> Retained<HostWindow> {
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::FullSizeContentView;
    let frame = NSRect::new(NSPoint::ZERO, size);
    let window = HostWindow::new(mtm, frame, style);
    // SAFETY: whoever makes the window keeps it for as long as the program runs, so AppKit must not also release
    // it when it closes.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(title));
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setTitlebarAppearsTransparent(true);
    show_empty_window_toolbar(&window, mtm);
    window.center();
    if let Some(region) = std::env::var(WINDOW_REGION_VARIABLE)
        .ok()
        .and_then(|text| ScreenRegion::parse(&text))
    {
        place_in(&window, region, mtm);
    }
    window
}

fn show_empty_window_toolbar(window: &NSWindow, mtm: MainThreadMarker) {
    let toolbar = NSToolbar::new(mtm);
    toolbar.setAllowsUserCustomization(false);
    window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
    window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    window.setToolbar(Some(&toolbar));
}

fn place_in(window: &NSWindow, region: ScreenRegion, mtm: MainThreadMarker) {
    let Some(main_display) = NSScreen::screens(mtm).firstObject() else {
        return;
    };
    let size = window.frame().size;
    let (x, y, width, height) =
        region.window_frame(size.width, size.height, main_display.frame().size.height);
    window.setFrame_display(
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height)),
        true,
    );
}

fn place_at_saved_position(window: &NSWindow, position: ScreenPosition, mtm: MainThreadMarker) {
    if std::env::var_os(WINDOW_REGION_VARIABLE).is_some() {
        return;
    }
    let screens = NSScreen::screens(mtm);
    let Some(main_display) = screens.firstObject() else {
        return;
    };
    let (x, y) = frame_top_left(position, main_display.frame().size.height);
    window.setFrameTopLeftPoint(NSPoint::new(x, y));
    let frame = window.frame();
    let on_a_screen = screens
        .iter()
        .any(|screen| NSIntersectsRect(screen.visibleFrame(), frame));
    if !on_a_screen {
        window.center();
    }
}

/// Asks the application to stop once the event it handles now is done, and wakes its event loop so that it does.
pub fn stop_application(mtm: MainThreadMarker) {
    let application = NSApplication::sharedApplication(mtm);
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

impl AppDelegate {
    fn new(mtm: MainThreadMarker, launch: Launch) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppDelegateIvars {
            launch: RefCell::new(Some(launch)),
            graphics_card_unavailable: RefCell::new(None),
            window: OnceCell::new(),
            content_view: OnceCell::new(),
        });
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    fn open_window(&self) {
        let mtm = self.mtm();
        let Some(launch) = self.ivars().launch.take() else {
            return;
        };
        if let Some(frame_log) = &launch.timing.frame_log {
            frame_log.event_loop_made(Instant::now());
        }
        let mut app = launch.app;
        let place = app.window_place_at_open();
        let size = place.map_or(launch.size, |place| {
            NSSize::new(f64::from(place.size.width), f64::from(place.size.height))
        });
        let window = make_window(mtm, &launch.title, size);
        if let Some(position) = place.and_then(|place| place.position) {
            place_at_saved_position(&window, position, mtm);
        }
        let frame = NSRect::new(NSPoint::ZERO, size);
        let prepared = launch.renderer_preparation.finish();
        if let (Some(frame_log), Ok(renderer)) = (&launch.timing.frame_log, &prepared) {
            note_graphics_card_ready(frame_log, renderer);
        }
        let content_view = match prepared.map(|renderer| {
            let starting = Starting {
                app,
                timing: launch.timing,
                renderer,
                first_use: launch.first_use,
            };
            HostContentView::new(mtm, frame, starting)
        }) {
            Ok(content_view) => content_view,
            Err(unavailable) => {
                self.ivars()
                    .graphics_card_unavailable
                    .replace(Some(unavailable.reason));
                stop_application(mtm);
                return;
            }
        };
        window.setContentView(Some(&content_view));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.makeKeyAndOrderFront(None);
        if let Some(place) = place.filter(|place| place.maximised) {
            content_view.note_place_before_zoomed(place);
            if !window.isZoomed() {
                window.zoom(None);
            }
        }
        content_view.note_window_opened();
        if window.isKeyWindow() {
            content_view.set_focus(true);
        }
        tell_watcher(|watcher| watcher.window_opened(&window, &content_view.scroll_view()));
        let _ = self.ivars().window.set(window);
        let _ = self.ivars().content_view.set(content_view);
        self.watch_voiceover();
        self.watch_system_time_zone();
    }

    fn watch_system_time_zone(&self) {
        let observer: &AnyObject = self.as_ref();
        // SAFETY: the delegate answers `systemTimeZoneDidChange:` with the notification as its one argument, and
        // returns nothing, as the selector of a notification observer must. The centre does not retain the observer,
        // and the delegate lives until the process ends. The name is a constant Foundation defines and never frees.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                observer,
                sel!(systemTimeZoneDidChange:),
                Some(NSSystemTimeZoneDidChangeNotification),
                None,
            );
        }
    }

    fn watch_voiceover(&self) {
        // SAFETY: the delegate answers `observeValueForKeyPath:ofObject:change:context:`, observes nothing else, and
        // the context is null. `run` keeps it until it has called `stop_watching_voiceover`, or until the process ends
        // where Quit ends it inside the event loop.
        unsafe {
            NSWorkspace::sharedWorkspace().addObserver_forKeyPath_options_context(
                self,
                ns_string!("voiceOverEnabled"),
                NSKeyValueObservingOptions::Initial,
                std::ptr::null_mut(),
            );
        }
    }

    fn stop_watching_voiceover(&self) {
        if self.ivars().window.get().is_none() {
            return;
        }
        // SAFETY: a delegate that holds its window began observing this key path as it opened the window, with no
        // context, and stops once, after the event loop has ended.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .removeObserver_forKeyPath(self, ns_string!("voiceOverEnabled"));
        }
    }

    fn show_empty_window_toolbar_again(&self) {
        if let Some(window) = self.ivars().window.get() {
            show_empty_window_toolbar(window, self.mtm());
            window.apply_chrome_opacity_again();
        }
    }

    fn request_close(&self) {
        if let Some(content_view) = self.ivars().content_view.get() {
            content_view.report_window_place();
            content_view.request_close();
        }
    }

    fn report_window_place(&self) {
        if let Some(content_view) = self.ivars().content_view.get() {
            content_view.report_window_place();
        }
    }

    fn terminate_reply(&self) -> NSApplicationTerminateReply {
        let Some(content_view) = self.ivars().content_view.get() else {
            return NSApplicationTerminateReply::TerminateNow;
        };
        content_view.report_window_place();
        content_view.request_close();
        if content_view.has_ended() {
            NSApplicationTerminateReply::TerminateNow
        } else {
            NSApplicationTerminateReply::TerminateCancel
        }
    }

    fn set_focus(&self, focused: bool) {
        if let Some(content_view) = self.ivars().content_view.get() {
            content_view.set_focus(focused);
        }
    }

    fn note_occlusion(&self) {
        let (Some(window), Some(content_view)) =
            (self.ivars().window.get(), self.ivars().content_view.get())
        else {
            return;
        };
        let visible = window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible);
        if !visible {
            content_view.report_window_place();
        }
        content_view.set_visible(visible);
    }
}

fn main_menu(mtm: MainThreadMarker, quit_title: &str) -> Retained<NSMenu> {
    let menu_bar = NSMenu::new(mtm);
    let app_item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    // SAFETY: the item is made on the main thread with a title, the selector of `NSApplication`'s `terminate:`,
    // which reaches the application through the responder chain since the item has no target, and a key
    // equivalent, which is what the initialiser takes.
    let quit_item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(quit_title),
            Some(sel!(terminate:)),
            &NSString::from_str("q"),
        )
    };
    app_menu.addItem(&quit_item);
    app_item.setSubmenu(Some(&app_menu));
    menu_bar.addItem(&app_item);
    menu_bar
}
