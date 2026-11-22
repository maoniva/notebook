use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSAutoresizingMaskOptions, NSFont, NSTextView,
    NSView, NSWindow, NSWindowDelegate,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};

use super::application::{make_window, stop_application};
use super::scroll_input::ScrollTraceOptions;
use super::scroll_tracer::ScrollTracer;
use super::scroll_tracing;
use super::scroll_view::HostScrollView;
use super::window_watcher::{WindowWatcher, watch_windows};

const UNBOUNDED: f64 = 1.0e7;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostNativeReferenceDelegate"]
    struct ReferenceDelegate;

    unsafe impl NSObjectProtocol for ReferenceDelegate {}

    unsafe impl NSWindowDelegate for ReferenceDelegate {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            stop_application(self.mtm());
            true
        }
    }
);

impl ReferenceDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        unsafe { msg_send![super(this), init] }
    }
}

/// The window the native reference opens: its title, its inside in points, and the size of its text in points.
pub struct ReferenceWindow<'a> {
    pub title: &'a str,
    pub size: NSSize,
    pub text_size: f64,
}

/// Shows `text` in the platform's own `NSTextView`, in the same scroll view and window as the host's, at
/// `text_size` points, and records a scroll trace of it until the window closes.
pub fn run(
    text: &str,
    window: &ReferenceWindow<'_>,
    trace: ScrollTraceOptions,
) -> std::io::Result<()> {
    let ReferenceWindow {
        title,
        size,
        text_size,
    } = *window;
    let mtm = MainThreadMarker::new().expect("the native reference is run on the main thread");
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let window = make_window(mtm, title, size);
    let delegate = ReferenceDelegate::new(mtm);
    window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let bounds = NSRect::new(NSPoint::ZERO, size);
    let filling =
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
    let content_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
    let scroll_view = HostScrollView::new(mtm, bounds);
    scroll_view.setAutoresizingMask(filling);
    scroll_view.setDocumentView(Some(&text_view(mtm, text, size.width, text_size)));
    content_view.addSubview(&scroll_view);
    window.setContentView(Some(&content_view));
    window.makeKeyAndOrderFront(None);
    let tracer = ScrollTracer::new(trace);
    watch_windows(std::rc::Rc::<ScrollTracer>::clone(&tracer));
    tracer.window_opened(&window, &scroll_view);
    application.run();
    scroll_tracing::finish().map(|_| ())
}

fn text_view(
    mtm: MainThreadMarker,
    text: &str,
    width: f64,
    text_size: f64,
) -> Retained<NSTextView> {
    let frame = NSRect::new(NSPoint::ZERO, NSSize::new(width, 0.0));
    let text_view = NSTextView::initWithFrame(NSTextView::alloc(mtm), frame);
    text_view.setMinSize(NSSize::new(0.0, 0.0));
    text_view.setMaxSize(NSSize::new(UNBOUNDED, UNBOUNDED));
    text_view.setVerticallyResizable(true);
    text_view.setHorizontallyResizable(false);
    text_view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    // SAFETY: the text container is read on the main thread from a text view that was just made with one.
    if let Some(container) = unsafe { text_view.textContainer() } {
        container.setContainerSize(NSSize::new(width, UNBOUNDED));
        container.setWidthTracksTextView(true);
    }
    text_view.setFont(Some(&NSFont::systemFontOfSize(text_size)));
    text_view.setString(&NSString::from_str(text));
    text_view
}
