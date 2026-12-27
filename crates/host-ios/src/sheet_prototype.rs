//! Prototype for issue 965, not for `main`: a second [`HostScrollView`] with an app of its own, shown in a
//! `UISheetPresentationController` over the notebook, and a recording of where both are at each refresh.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::time::Instant;

use block2::RcBlock;
use drawing_skia::RendererPreparation;
use host_contract::App;
use host_shared::FirstUse;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIPresentationController,
    UISheetPresentationControllerDelegate, UISheetPresentationControllerDetent,
    UISheetPresentationControllerDetentResolutionContext, UIView, UIViewController,
};

use crate::scroll_view::{HostScrollView, Launch, Timing};

const DETENT: &str = "prototype";

struct Shown {
    controller: Retained<UIViewController>,
    root: Retained<UIView>,
    sheet: Retained<HostScrollView>,
    _delegate: Retained<SheetDelegate>,
}

struct Recording {
    notebook: Weak<HostScrollView>,
    until: f64,
    lines: String,
    file: PathBuf,
    link: Retained<CADisplayLink>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
}

fn note(event: &str) {
    eprintln!("sheet {:.4} {event}", CACurrentMediaTime());
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrototypeSheetDelegate"]
    struct SheetDelegate;

    unsafe impl NSObjectProtocol for SheetDelegate {}

    unsafe impl UIAdaptivePresentationControllerDelegate for SheetDelegate {
        #[unsafe(method(presentationControllerWillDismiss:))]
        fn will_dismiss(&self, _controller: &UIPresentationController) {
            note("will dismiss");
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn did_dismiss(&self, _controller: &UIPresentationController) {
            note("did dismiss");
            SHOWN.with(RefCell::take);
        }
    }

    unsafe impl UISheetPresentationControllerDelegate for SheetDelegate {}

    impl SheetDelegate {
        #[unsafe(method(refresh:))]
        fn refresh(&self, link: &CADisplayLink) {
            refreshed(link.timestamp(), link.targetTimestamp());
        }
    }
);

fn new_delegate(mtm: MainThreadMarker) -> Retained<SheetDelegate> {
    let this = SheetDelegate::alloc(mtm).set_ivars(());
    // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
    unsafe { msg_send![super(this), init] }
}

/// Shows `app` in a sheet `height` points tall over the notebook. `plain` leaves the sheet the platform's own look.
pub fn present(notebook: &HostScrollView, app: Box<dyn App>, height: f64) -> Option<()> {
    let mtm = notebook.mtm();
    let window = notebook.window()?;
    let presenting = window.rootViewController()?;
    let asked = Instant::now();
    let frame = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(window.bounds().size.width, height),
    );
    let launch = Launch {
        app,
        first_use: FirstUse::default(),
        timing: Timing { started: Instant::now(), frame_log: None },
    };
    let (root, sheet) = HostScrollView::new_root(mtm, frame, launch);
    match RendererPreparation::start().finish() {
        Ok(renderer) => sheet.use_renderer(renderer),
        Err(error) => note(&format!("no renderer: {error}")),
    }
    let controller = UIViewController::new(mtm);
    controller.setView(Some(&root));
    let presentation = controller.sheetPresentationController()?;
    let identifier = NSString::from_str(DETENT);
    let resolver = RcBlock::new(
        move |_: NonNull<ProtocolObject<dyn UISheetPresentationControllerDetentResolutionContext>>| -> CGFloat {
            height
        },
    );
    let detent = UISheetPresentationControllerDetent::customDetentWithIdentifier_resolver(
        Some(&identifier),
        &resolver,
        mtm,
    );
    presentation.setDetents(&NSArray::from_retained_slice(&[detent]));
    presentation.setLargestUndimmedDetentIdentifier(Some(&identifier));
    let delegate = new_delegate(mtm);
    // SAFETY: the sheet holds its delegate weakly, and `SHOWN` keeps it until the sheet is gone.
    unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
    presenting.presentViewController_animated_completion(
        &controller,
        true,
        Some(&RcBlock::new(|| note("did present"))),
    );
    note(&format!("present called after {:.1} ms", asked.elapsed().as_secs_f64() * 1000.0));
    SHOWN.with(|shown| {
        shown.replace(Some(Shown { controller, root, sheet, _delegate: delegate }));
    });
    Some(())
}

/// Closes the sheet as a tick would.
pub fn close() {
    if let Some(shown) = SHOWN.with(RefCell::take) {
        shown
            .controller
            .dismissViewControllerAnimated_completion(true, Some(&RcBlock::new(|| note("closed by the app"))));
    }
}

/// The sheet's scroll view, for its text.
pub fn sheet_scroll_view() -> Option<Retained<HostScrollView>> {
    SHOWN.with_borrow(|shown| shown.as_ref().map(|shown| shown.sheet.clone()))
}

/// Records both scroll views and the sheet at each refresh for `seconds`, then writes them to `file`.
pub fn record(notebook: &HostScrollView, seconds: f64, file: PathBuf) {
    let target = new_delegate(notebook.mtm());
    let object: &AnyObject = &target;
    // SAFETY: the target defines `refresh:`, taking the display link, and the link retains it.
    let link = unsafe { CADisplayLink::displayLinkWithTarget_selector(object, sel!(refresh:)) };
    // SAFETY: the mode is a constant of Foundation's, and this is the main thread's run loop.
    unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
    RECORDING.with(|recording| {
        recording.replace(Some(Recording {
            notebook: Weak::from(notebook),
            until: CACurrentMediaTime() + seconds,
            lines: "link target called notebook_offset notebook_frames sheet_top sheet_height sheet_offset sheet_frames sheet_layouts\n".to_owned(),
            file,
            link,
        }));
    });
}

fn place_on_screen(root: &UIView) -> CGRect {
    let layer = root.layer();
    let Some(window) = root.window() else {
        return CGRect::ZERO;
    };
    // SAFETY: both presentation layers are read on the main thread, at once, and only for their geometry.
    unsafe {
        match (layer.presentationLayer(), window.layer().presentationLayer()) {
            (Some(layer), Some(window)) => layer.convertRect_toLayer(layer.bounds(), Some(&window)),
            _ => CGRect::ZERO,
        }
    }
}

fn refreshed(link: f64, target: f64) {
    let finished = RECORDING.with_borrow_mut(|slot| {
        let recording = slot.as_mut()?;
        let now = CACurrentMediaTime();
        let (offset, frames, _) = recording
            .notebook
            .load()
            .map_or((0.0, 0, 0), |view| view.prototype_reading());
        let (place, sheet) = SHOWN.with_borrow(|shown| {
            shown.as_ref().map_or((CGRect::ZERO, (0.0, 0, 0)), |shown| {
                (place_on_screen(&shown.root), shown.sheet.prototype_reading())
            })
        });
        let _ = writeln!(
            recording.lines,
            "{link:.5} {target:.5} {now:.5} {offset:.2} {frames} {:.2} {:.2} {:.2} {} {}",
            place.origin.y, place.size.height, sheet.0, sheet.1, sheet.2
        );
        (now >= recording.until).then(|| slot.take()).flatten()
    });
    if let Some(recording) = finished {
        recording.link.invalidate();
        let _ = std::fs::write(&recording.file, recording.lines);
    }
}
