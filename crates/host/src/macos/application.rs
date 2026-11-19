use std::cell::{OnceCell, RefCell};
use std::time::Instant;

use host_contract::App;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSBackingStoreType, NSMenu, NSMenuItem, NSWindow,
    NSWindowDelegate, NSWindowOcclusionState, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};

use super::WindowOptions;
use super::host_view::{HostContentView, Timing};
use crate::frame_log::FrameLog;

struct Launch {
    app: Box<dyn App>,
    timing: Timing,
    title: String,
    size: NSSize,
}

pub struct AppDelegateIvars {
    launch: RefCell<Option<Launch>>,
    window: OnceCell<Retained<NSWindow>>,
    content_view: OnceCell<Retained<HostContentView>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostAppDelegate"]
    #[ivars = AppDelegateIvars]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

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
    }
);

pub fn run(app: Box<dyn App>, options: WindowOptions) {
    let started = Instant::now();
    let mtm = MainThreadMarker::new().expect("the macOS host is run on the main thread");
    let frame_log = options.frame_log.map(FrameLog::new);
    if let Some(frame_log) = &frame_log {
        frame_log.program_started();
        frame_log.app_made(started);
    }
    let launch = Launch {
        app,
        timing: Timing { started, frame_log },
        title: options.title,
        size: NSSize::new(
            f64::from(options.surface_size.width),
            f64::from(options.surface_size.height),
        ),
    };
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = AppDelegate::new(mtm, launch);
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    application.setMainMenu(Some(&main_menu(mtm)));
    application.run();
}

impl AppDelegate {
    fn new(mtm: MainThreadMarker, launch: Launch) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppDelegateIvars {
            launch: RefCell::new(Some(launch)),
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
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let frame = NSRect::new(NSPoint::ZERO, launch.size);
        // SAFETY: the window is made on the main thread with a rectangle, a style made of AppKit's own flags, a
        // buffered backing store and no deferring, which is what the initialiser takes.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the delegate keeps the window in its ivars for as long as the program runs, so AppKit must not
        // also release it when it closes.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(&launch.title));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        let content_view = HostContentView::new(mtm, frame, launch.app, launch.timing);
        window.setContentView(Some(&content_view));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.center();
        window.makeKeyAndOrderFront(None);
        content_view.note_window_opened();
        let _ = self.ivars().window.set(window);
        let _ = self.ivars().content_view.set(content_view);
    }

    fn request_close(&self) {
        if let Some(content_view) = self.ivars().content_view.get() {
            content_view.request_close();
        }
    }

    fn terminate_reply(&self) -> NSApplicationTerminateReply {
        let Some(content_view) = self.ivars().content_view.get() else {
            return NSApplicationTerminateReply::TerminateNow;
        };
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
        content_view.set_visible(
            window
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible),
        );
    }
}

fn main_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu_bar = NSMenu::new(mtm);
    let app_item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    // SAFETY: the item is made on the main thread with a title, the selector of `NSApplication`'s `terminate:`,
    // which reaches the application through the responder chain since the item has no target, and a key
    // equivalent, which is what the initialiser takes.
    let quit_item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str("Quit Notebook Rust"),
            Some(sel!(terminate:)),
            &NSString::from_str("q"),
        )
    };
    app_menu.addItem(&quit_item);
    app_item.setSubmenu(Some(&app_menu));
    menu_bar.addItem(&app_item);
    menu_bar
}
