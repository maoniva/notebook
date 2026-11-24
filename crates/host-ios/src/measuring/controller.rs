//! The measuring screen and the object UIKit calls for the two passes. It is throwaway code for one measured run.

use std::cell::{Cell, RefCell};

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer,
};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    NSTextAlignment, UIApplication, UIButton, UIButtonType, UIColor, UIControlEvents,
    UIControlState, UIFont, UILabel, UIPasteboard, UIView, UIViewAutoresizing,
};

mod pass;

use super::device::low_power_and_heat;
use super::options;
use super::plan::LinkRates;
use super::records::note_tick;
use crate::refresh_rate::moving_display_link;
use crate::scroll_view::HostScrollView;
use pass::{Pass, State};

const POLL_SECONDS: f64 = 0.25;
const STARTS_ITSELF_AFTER: std::time::Duration = std::time::Duration::from_secs(4);

thread_local! {
    static CONTROLLER: RefCell<Option<Retained<MeasuringController>>> = const { RefCell::new(None) };
}

struct Views {
    screen: Retained<UIView>,
    words: Retained<UILabel>,
    banner: Retained<UILabel>,
    next: Retained<UIButton>,
}

/// What the measuring controller holds.
pub struct ControllerIvars {
    scroll_view: Weak<HostScrollView>,
    views: Views,
    state: RefCell<State>,
    link: RefCell<Option<Retained<CADisplayLink>>>,
    link_rates: Cell<Option<LinkRates>>,
    words_shown: RefCell<String>,
    banner_shown: RefCell<Option<String>>,
    low_power_shown: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostMeasuringController"]
    #[ivars = ControllerIvars]
    struct MeasuringController;

    impl MeasuringController {
        #[unsafe(method(runItself:))]
        fn run_itself(&self, _sender: Option<&AnyObject>) {
            self.begin(Pass::Itself);
        }

        #[unsafe(method(runByHand:))]
        fn run_by_hand(&self, _sender: Option<&AnyObject>) {
            self.begin(Pass::ByHand);
        }

        #[unsafe(method(next:))]
        fn next(&self, _sender: Option<&AnyObject>) {
            let goes_on = self.ivars().state.borrow_mut().next_hand_step();
            if goes_on {
                self.show_banner();
            } else {
                self.finish();
            }
        }

        #[unsafe(method(copyNumbers:))]
        fn copy_numbers(&self, _sender: Option<&AnyObject>) {
            let whole = self.ivars().state.borrow().whole.clone();
            let Some(whole) = whole else {
                return;
            };
            // SAFETY: `setString:` takes a string or nil, and is given a string.
            unsafe { UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(&whole))) };
            let words = format!("Copied {} bytes of numbers.\n{}", whole.len(), self.words());
            self.say(&words);
        }

        #[unsafe(method(sendAgain:))]
        fn send_again(&self, _sender: Option<&AnyObject>) {
            let mut state = self.ivars().state.borrow_mut();
            if state.whole.is_some() {
                state.post_whole();
            }
            drop(state);
            self.say(&self.words());
        }

        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            note_tick(link.timestamp(), link.targetTimestamp());
            self.refresh();
        }

        #[unsafe(method(poll:))]
        fn poll(&self, _timer: &NSTimer) {
            let mut state = self.ivars().state.borrow_mut();
            let any = state.take_results();
            let shows_screen = state.pass.is_none();
            let starts = shows_screen
                && state.options.starts_itself
                && state.launched.elapsed() >= STARTS_ITSELF_AFTER;
            if starts {
                state.options.starts_itself = false;
            }
            drop(state);
            if starts {
                self.begin(Pass::Itself);
            } else if shows_screen {
                let low_power = low_power_and_heat().0;
                if any || self.ivars().low_power_shown.replace(low_power) != low_power {
                    self.say(&self.words());
                }
            }
        }
    }

    unsafe impl NSObjectProtocol for MeasuringController {}
);

impl MeasuringController {
    fn words(&self) -> String {
        self.ivars().state.borrow().words()
    }

    fn say(&self, words: &str) {
        let mut shown = self.ivars().words_shown.borrow_mut();
        if *shown != words {
            words.clone_into(&mut shown);
            self.ivars()
                .views
                .words
                .setText(Some(&NSString::from_str(words)));
        }
    }

    /// Shows what the pass says goes over the app now, such as a test mode's name, and nothing when it says nothing.
    fn show_banner(&self) {
        let state = self.ivars().state.borrow();
        let wanted = state.banner().map(str::to_owned);
        let next_title = state.next_button_title();
        let by_hand = state.pass == Some(Pass::ByHand);
        drop(state);
        let mut shown = self.ivars().banner_shown.borrow_mut();
        if *shown == wanted {
            return;
        }
        let views = &self.ivars().views;
        views.banner.setHidden(wanted.is_none());
        views
            .banner
            .setText(wanted.as_deref().map(NSString::from_str).as_deref());
        views.next.setHidden(!by_hand);
        views.next.setTitle_forState(
            Some(&NSString::from_str(next_title)),
            UIControlState::Normal,
        );
        *shown = wanted;
    }

    fn begin(&self, pass: Pass) {
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        self.ivars().state.borrow_mut().begin(pass);
        UIApplication::sharedApplication(self.mtm()).setIdleTimerDisabled(true);
        self.ivars().views.screen.setHidden(true);
        self.show_banner();
        scroll_view.need_layout();
        self.use_link(Some(LinkRates::Plain));
    }

    fn refresh(&self) {
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        let mut state = self.ivars().state.borrow_mut();
        if state.pass != Some(Pass::Itself) {
            return;
        }
        let goes_on = state.refresh(&scroll_view);
        let rates = state.rates;
        drop(state);
        self.show_banner();
        if goes_on {
            self.use_link(Some(rates));
        } else {
            self.finish();
        }
    }

    fn finish(&self) {
        self.use_link(None);
        let mut state = self.ivars().state.borrow_mut();
        state.post_whole();
        state.pass = None;
        drop(state);
        UIApplication::sharedApplication(self.mtm()).setIdleTimerDisabled(false);
        self.show_banner();
        self.ivars().views.next.setHidden(true);
        self.ivars().views.screen.setHidden(false);
        self.say(&self.words());
    }

    fn use_link(&self, rates: Option<LinkRates>) {
        if self.ivars().link_rates.get() == rates {
            return;
        }
        if let Some(link) = self.ivars().link.take() {
            link.invalidate();
        }
        self.ivars().link_rates.set(rates);
        let target: &AnyObject = self.as_ref();
        let link = match rates {
            None => return,
            // SAFETY: the controller defines `tick:` taking the display link as its one argument.
            Some(LinkRates::Moving) => unsafe { moving_display_link(target, sel!(tick:)) },
            Some(LinkRates::Plain) => {
                // SAFETY: the controller defines `tick:` taking the display link as its one argument.
                let link =
                    unsafe { CADisplayLink::displayLinkWithTarget_selector(target, sel!(tick:)) };
                // SAFETY: `NSRunLoopCommonModes` is a constant string that Foundation defines and never frees, and
                // the link is added to the main run loop, on whose thread it then calls the controller.
                unsafe {
                    link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes)
                };
                link
            }
        };
        self.ivars().link.replace(Some(link));
    }
}

fn button(
    mtm: MainThreadMarker,
    title: &str,
    frame: CGRect,
    target: &MeasuringController,
    action: Sel,
) -> Retained<UIButton> {
    let button = UIButton::buttonWithType(UIButtonType::System, mtm);
    button.setTitle_forState(Some(&NSString::from_str(title)), UIControlState::Normal);
    button.setFrame(frame);
    button.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    let target: &AnyObject = target.as_ref();
    // SAFETY: the controller defines each action given here, taking the sender as its one argument, and outlives
    // the button: it is kept until the process ends.
    unsafe {
        button.addTarget_action_forControlEvents(
            Some(target),
            action,
            UIControlEvents::TouchUpInside,
        );
    };
    button
}

fn label(mtm: MainThreadMarker, frame: CGRect, font_size: f64) -> Retained<UILabel> {
    let label = UILabel::initWithFrame(UILabel::alloc(mtm), frame);
    label.setNumberOfLines(0);
    label.setTextAlignment(NSTextAlignment::Left);
    // SAFETY: `setFont:` is given a font, never nil.
    unsafe { label.setFont(Some(&UIFont::systemFontOfSize(font_size))) };
    label
}

/// Lays the measuring screen over the app in `root`, when [`configure`](super::configure) turned measuring on, and
/// keeps its controller until the process ends.
pub fn show_screen(mtm: MainThreadMarker, root: &UIView, scroll_view: &HostScrollView) {
    let Some(options) = options() else {
        return;
    };
    let bounds = root.bounds();
    let width = bounds.size.width;
    let filling = UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight;
    let screen = UIView::initWithFrame(UIView::alloc(mtm), bounds);
    screen.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
    screen.setAutoresizingMask(filling);
    let words_height = (bounds.size.height - 60.0 - 4.0 * 54.0 - 40.0).max(120.0);
    let words = label(
        mtm,
        CGRect::new(
            CGPoint::new(16.0, 60.0),
            CGSize::new(width - 32.0, words_height),
        ),
        12.0,
    );
    screen.addSubview(&words);

    let banner = label(
        mtm,
        CGRect::new(CGPoint::new(8.0, 50.0), CGSize::new(width - 100.0, 60.0)),
        11.0,
    );
    banner.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    banner.setHidden(true);
    let next = UIButton::buttonWithType(UIButtonType::System, mtm);
    let controller = MeasuringController::alloc(mtm).set_ivars(ControllerIvars {
        scroll_view: Weak::from(scroll_view),
        views: Views {
            screen: screen.clone(),
            words: words.clone(),
            banner: banner.clone(),
            next: next.clone(),
        },
        state: RefCell::new(State::new(options)),
        link: RefCell::new(None),
        link_rates: Cell::new(None),
        words_shown: RefCell::new(String::new()),
        banner_shown: RefCell::new(None),
        low_power_shown: Cell::new(low_power_and_heat().0),
    });
    // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
    let controller: Retained<MeasuringController> = unsafe { msg_send![super(controller), init] };

    next.setTitle_forState(Some(&NSString::from_str("Next")), UIControlState::Normal);
    next.setFrame(CGRect::new(
        CGPoint::new(width - 84.0, 52.0),
        CGSize::new(76.0, 44.0),
    ));
    next.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    next.setHidden(true);
    let target: &AnyObject = controller.as_ref();
    // SAFETY: the controller defines `next:` taking the sender as its one argument, and is kept until the process
    // ends.
    unsafe {
        next.addTarget_action_forControlEvents(
            Some(target),
            sel!(next:),
            UIControlEvents::TouchUpInside,
        );
    };

    let actions = [
        ("Run by itself", sel!(runItself:)),
        ("Run by hand", sel!(runByHand:)),
        ("Copy the numbers", sel!(copyNumbers:)),
        ("Send again", sel!(sendAgain:)),
    ];
    let mut top = 60.0 + words_height + 8.0;
    for (title, action) in actions {
        let frame = CGRect::new(CGPoint::new(16.0, top), CGSize::new(width - 32.0, 46.0));
        screen.addSubview(&button(mtm, title, frame, &controller, action));
        top += 54.0;
    }
    root.addSubview(&screen);
    root.addSubview(&banner);
    root.addSubview(&next);
    controller.say(&controller.words());

    let target: &AnyObject = controller.as_ref();
    // SAFETY: the controller defines `poll:` taking the timer as its one argument; the timer holds it until the
    // process ends, and carries no user information.
    let _timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            POLL_SECONDS,
            target,
            sel!(poll:),
            None,
            true,
        )
    };
    CONTROLLER.with_borrow_mut(|slot| *slot = Some(controller));
}
