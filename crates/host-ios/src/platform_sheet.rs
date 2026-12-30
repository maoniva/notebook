use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIPresentationController,
    UISheetPresentationControllerDelegate, UISheetPresentationControllerDetent,
    UISheetPresentationControllerDetentResolutionContext, UIViewController,
};

use super::scroll_view::HostScrollView;

mod sheet_view;

pub use sheet_view::SheetView;

const DETENT: &str = "the app's height";

struct DelegateIvars {
    scroll_view: Weak<HostScrollView>,
    number: u64,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostSheetDelegate"]
    #[ivars = DelegateIvars]
    struct SheetDelegate;

    unsafe impl NSObjectProtocol for SheetDelegate {}

    unsafe impl UIAdaptivePresentationControllerDelegate for SheetDelegate {
        #[unsafe(method(presentationControllerShouldDismiss:))]
        fn should_dismiss(&self, controller: &UIPresentationController) -> bool {
            !takes_the_keyboard(controller)
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn did_dismiss(&self, _controller: &UIPresentationController) {
            if let Some(scroll_view) = self.ivars().scroll_view.load() {
                scroll_view.person_dismissed_sheet(self.ivars().number);
            }
        }
    }

    unsafe impl UISheetPresentationControllerDelegate for SheetDelegate {}
);

fn takes_the_keyboard(controller: &UIPresentationController) -> bool {
    let view = controller.presentedViewController().view();
    view.and_then(|view| view.downcast::<SheetView>().ok())
        .is_some_and(|sheet| {
            sheet
                .text_input_view()
                .is_some_and(|text_input| text_input.isFirstResponder())
        })
}

/// `UIKit`'s sheet over the app, with the view inside it that the app draws in.
///
/// It has one height, the app's, at which it leaves what is behind it undimmed and in reach of a finger. `UIKit` adds
/// the home indicator's part below that height.
pub struct PlatformSheet {
    controller: Retained<UIViewController>,
    view: Retained<SheetView>,
    height: Rc<Cell<f64>>,
    number: u64,
    _delegate: Retained<SheetDelegate>,
}

impl PlatformSheet {
    /// The sheet numbered `number` for `scroll_view`'s app, with this `height` inside, which [`Self::present`] shows.
    /// It is `None` where `UIKit` gives no sheet.
    pub fn new(scroll_view: &HostScrollView, height: f32, number: u64) -> Option<Self> {
        let mtm = scroll_view.mtm();
        let controller = UIViewController::new(mtm);
        let view = SheetView::new(mtm, scroll_view);
        controller.setView(Some(&view));
        let presentation = controller.sheetPresentationController()?;
        let height = Rc::new(Cell::new(f64::from(height)));
        let identifier = NSString::from_str(DETENT);
        let detent = detent_of(&identifier, Rc::clone(&height), mtm);
        presentation.setDetents(&NSArray::from_retained_slice(&[detent]));
        presentation.setLargestUndimmedDetentIdentifier(Some(&identifier));
        presentation.setPrefersEdgeAttachedInCompactHeight(true);
        let delegate = SheetDelegate::alloc(mtm).set_ivars(DelegateIvars {
            scroll_view: Weak::from(scroll_view),
            number,
        });
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        let delegate: Retained<SheetDelegate> = unsafe { msg_send![super(delegate), init] };
        // SAFETY: the presentation holds its delegate weakly, and this value keeps it as long as it keeps the
        // controller that owns the presentation.
        unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        Some(Self {
            controller,
            view,
            height,
            number,
            _delegate: delegate,
        })
    }

    /// The number it was made with.
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// The view inside the sheet that the app draws in.
    pub fn view(&self) -> &SheetView {
        &self.view
    }

    /// Raises the sheet over what `presenting` shows, and says whether `UIKit` took it.
    pub fn present(&self, presenting: &UIViewController) -> bool {
        presenting.presentViewController_animated_completion(&self.controller, true, None);
        self.controller.presentingViewController().is_some()
    }

    /// Moves the sheet to this height.
    pub fn give_height(&self, height: f32) {
        self.height.set(f64::from(height));
        if let Some(presentation) = self.controller.sheetPresentationController() {
            let sheet = presentation.clone();
            presentation.animateChanges(&RcBlock::new(move || sheet.invalidateDetents()));
        }
    }

    /// Moves the sheet away with the picture it has, taking no more fingers, and calls `gone` once it is off the
    /// screen. Its presenting controller dismisses it, and with it what `UIKit` shows over the sheet, such as an open
    /// menu: asked itself, the sheet's controller would dismiss that alone.
    pub fn dismiss(&self, gone: impl Fn() + 'static) {
        self.view.leave();
        let presenting = self.controller.presentingViewController();
        presenting
            .as_ref()
            .unwrap_or(&self.controller)
            .dismissViewControllerAnimated_completion(true, Some(&RcBlock::new(gone)));
    }
}

fn detent_of(
    identifier: &NSString,
    height: Rc<Cell<f64>>,
    mtm: MainThreadMarker,
) -> Retained<UISheetPresentationControllerDetent> {
    let resolver = RcBlock::new(
        move |_: NonNull<
            ProtocolObject<dyn UISheetPresentationControllerDetentResolutionContext>,
        >|
              -> CGFloat { height.get() },
    );
    UISheetPresentationControllerDetent::customDetentWithIdentifier_resolver(
        Some(identifier),
        &resolver,
        mtm,
    )
}
