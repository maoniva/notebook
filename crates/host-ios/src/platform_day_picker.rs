use std::cell::Cell;
use std::ptr::NonNull;

use block2::RcBlock;
use host_contract::{DaysSinceEpoch, PlatformDayPicker};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSDate, NSObject, NSObjectProtocol, NSString, NSTimeZone};
use objc2_ui_kit::{
    NSLayoutConstraint, NSObjectUIAccessibility as _, UIAction,
    UIAdaptivePresentationControllerDelegate, UIBarButtonItem, UIBarButtonItemStyle, UIColor,
    UIDatePicker, UIDatePickerMode, UIDatePickerStyle, UILayoutFittingCompressedSize,
    UINavigationController, UIPresentationController, UIScrollView,
    UISheetPresentationControllerDelegate, UISheetPresentationControllerDetent,
    UISheetPresentationControllerDetentResolutionContext, UIViewController,
};

use crate::day_in_zone::{day_at, noon_of_day};
use crate::scroll_view::HostScrollView;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostDayPickerDelegate"]
    #[ivars = Weak<HostScrollView>]
    struct DayPickerDelegate;

    unsafe impl NSObjectProtocol for DayPickerDelegate {}

    unsafe impl UIAdaptivePresentationControllerDelegate for DayPickerDelegate {
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn did_dismiss(&self, _controller: &UIPresentationController) {
            if let Some(scroll_view) = self.ivars().load() {
                scroll_view.platform_day_picker_closed();
            }
        }
    }

    unsafe impl UISheetPresentationControllerDelegate for DayPickerDelegate {}
);

/// A button of the day picker's sheet.
#[derive(Clone, Copy)]
pub enum DayPickerButton {
    /// Lowers the sheet and sets nothing.
    Cancel,
    /// Lowers the sheet and sets the day it shows.
    Done,
}

/// `UIKit`'s own calendar in a small sheet with Cancel and Done, which tells `scroll_view` which of them is pressed and
/// when the person drags the sheet away.
///
/// Where the screen is too low for the whole calendar, as on an iPhone on its side, the calendar scrolls in the sheet.
///
/// It keeps to the zone the system is set to as it opens, so that the day it shows is the day it gives.
pub struct DayPickerOnScreen {
    controller: Retained<UINavigationController>,
    calendar: Retained<UIDatePicker>,
    zone: Retained<NSTimeZone>,
    day_set: Cell<Option<DaysSinceEpoch>>,
    _delegate: Retained<DayPickerDelegate>,
}

impl DayPickerOnScreen {
    /// The day picker for `scroll_view`'s app, which [`Self::present`] shows. It is `None` where `UIKit` gives no page
    /// or no sheet.
    pub fn new(scroll_view: &HostScrollView, described: &PlatformDayPicker) -> Option<Self> {
        let mtm = scroll_view.mtm();
        let label = NSString::from_str(&described.label);
        let zone = NSTimeZone::systemTimeZone();
        let calendar = calendar_on(described.day, &zone, mtm);
        calendar.setAccessibilityLabel(Some(&label), mtm);
        let page = page_with(&calendar, mtm)?;
        page.setTitle(Some(&label));
        put_buttons_on(&page, scroll_view, mtm);
        let controller = UINavigationController::initWithRootViewController(
            UINavigationController::alloc(mtm),
            &page,
        );
        let presentation = controller.sheetPresentationController()?;
        let detent = detent_that_fits(&controller, &calendar, mtm);
        presentation.setDetents(&NSArray::from_retained_slice(&[detent]));
        presentation.setPrefersEdgeAttachedInCompactHeight(true);
        let delegate = DayPickerDelegate::alloc(mtm).set_ivars(Weak::from(scroll_view));
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        let delegate: Retained<DayPickerDelegate> = unsafe { msg_send![super(delegate), init] };
        // SAFETY: the presentation holds its delegate weakly, and this value keeps it as long as it keeps the
        // controller that owns the presentation.
        unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        Some(Self {
            controller,
            calendar,
            zone,
            day_set: Cell::new(None),
            _delegate: delegate,
        })
    }

    /// `UIKit`'s controller of the sheet.
    pub fn controller(&self) -> &UIViewController {
        &self.controller
    }

    /// Raises the sheet over what `presenting` shows, and says whether `UIKit` took it.
    pub fn present(&self, presenting: &UIViewController) -> bool {
        presenting.presentViewController_animated_completion(&self.controller, true, None);
        self.controller.presentingViewController().is_some()
    }

    /// Takes the day the calendar shows as the one the person set with Done.
    pub fn set_the_day_shown(&self) {
        let shown = self.calendar.date().timeIntervalSince1970();
        self.day_set.set(Some(day_at(shown, offset_in(&self.zone))));
    }

    /// The day the person set, or `None` before they press Done.
    pub const fn day_set(&self) -> Option<DaysSinceEpoch> {
        self.day_set.get()
    }
}

fn offset_in(zone: &NSTimeZone) -> impl Fn(f64) -> i32 {
    |since_1970| {
        let date = NSDate::dateWithTimeIntervalSince1970(since_1970);
        i32::try_from(zone.secondsFromGMTForDate(&date))
            .expect("a time zone lies within a day of UTC")
    }
}

fn calendar_on(
    day: DaysSinceEpoch,
    zone: &NSTimeZone,
    mtm: MainThreadMarker,
) -> Retained<UIDatePicker> {
    let calendar = UIDatePicker::new(mtm);
    calendar.setDatePickerMode(UIDatePickerMode::Date);
    calendar.setPreferredDatePickerStyle(UIDatePickerStyle::Inline);
    calendar.setTimeZone(Some(zone));
    let noon = noon_of_day(day, offset_in(zone));
    calendar.setDate(&NSDate::dateWithTimeIntervalSince1970(noon));
    calendar
}

fn page_with(calendar: &UIDatePicker, mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    let page = UIViewController::new(mtm);
    let view = page.view()?;
    view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
    let scroller = UIScrollView::new(mtm);
    view.addSubview(&scroller);
    scroller.addSubview(calendar);
    scroller.setTranslatesAutoresizingMaskIntoConstraints(false);
    calendar.setTranslatesAutoresizingMaskIntoConstraints(false);
    let (margins, content) = (view.layoutMarginsGuide(), scroller.contentLayoutGuide());
    NSLayoutConstraint::activateConstraints(
        &NSArray::from_retained_slice(&[
            (scroller.topAnchor()).constraintEqualToAnchor(&view.topAnchor()),
            (scroller.bottomAnchor()).constraintEqualToAnchor(&view.bottomAnchor()),
            (scroller.leadingAnchor()).constraintEqualToAnchor(&view.leadingAnchor()),
            (scroller.trailingAnchor()).constraintEqualToAnchor(&view.trailingAnchor()),
            (content.widthAnchor()).constraintEqualToAnchor(&scroller.widthAnchor()),
            (calendar.topAnchor()).constraintEqualToAnchor(&content.topAnchor()),
            (calendar.bottomAnchor()).constraintEqualToAnchor(&content.bottomAnchor()),
            (calendar.leadingAnchor()).constraintEqualToAnchor(&margins.leadingAnchor()),
            (calendar.trailingAnchor()).constraintEqualToAnchor(&margins.trailingAnchor()),
        ]),
        mtm,
    );
    Some(page)
}

fn put_buttons_on(page: &UIViewController, scroll_view: &HostScrollView, mtm: MainThreadMarker) {
    let button = |title: &str, pressed: DayPickerButton| {
        let scroll_view = Weak::from(scroll_view);
        let press = RcBlock::new(move |_action: NonNull<UIAction>| {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.platform_day_picker_button_pressed(pressed);
            }
        });
        // SAFETY: the handler is called on the main thread with the action, as `UIAction` says, and takes nothing else.
        let action = unsafe {
            UIAction::actionWithTitle_image_identifier_handler(
                &NSString::from_str(title),
                None,
                None,
                RcBlock::as_ptr(&press),
                mtm,
            )
        };
        UIBarButtonItem::initWithPrimaryAction(UIBarButtonItem::alloc(mtm), Some(&action))
    };
    let (cancel, done) = (
        button("Cancel", DayPickerButton::Cancel),
        button("Done", DayPickerButton::Done),
    );
    done.setStyle(UIBarButtonItemStyle::Prominent);
    let bar = page.navigationItem();
    bar.setLeftBarButtonItem(Some(&cancel));
    bar.setRightBarButtonItem(Some(&done));
}

fn detent_that_fits(
    controller: &Retained<UINavigationController>,
    calendar: &Retained<UIDatePicker>,
    mtm: MainThreadMarker,
) -> Retained<UISheetPresentationControllerDetent> {
    let (controller, calendar) = (Weak::from(&**controller), Weak::from(&**calendar));
    let height = move || {
        let (controller, calendar) = (controller.load()?, calendar.load()?);
        // SAFETY: the size is a constant UIKit defines and never changes.
        let least = unsafe { UILayoutFittingCompressedSize };
        let bar = controller.navigationBar().frame();
        Some(bar.origin.y + bar.size.height + calendar.systemLayoutSizeFittingSize(least).height)
    };
    let resolver = RcBlock::new(
        move |_: NonNull<
            ProtocolObject<dyn UISheetPresentationControllerDetentResolutionContext>,
        >|
              -> CGFloat { height().unwrap_or_default() },
    );
    UISheetPresentationControllerDetent::customDetentWithIdentifier_resolver(None, &resolver, mtm)
}
