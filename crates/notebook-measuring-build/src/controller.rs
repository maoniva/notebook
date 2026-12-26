use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use objc2::rc::Retained;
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
mod steps;
mod steps_at_once;
mod theme;

use super::device::low_power_and_heat;
use super::frame_records::FrameRecords;
use super::plan::LinkRates;
use super::{MeasuringOptions, TurningShape};
use host_ios::{AppScene, SceneWatcher, moving_display_link};
use pass::{Pass, State};
use theme::SCREEN_THEME;

const POLL_SECONDS: f64 = 0.25;
const BUTTONS: f64 = 4.0;
const STARTS_ITSELF_AFTER: Duration = Duration::from_secs(4);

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
    scene: AppScene,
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
    #[name = "NotebookMeasuringController"]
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
            self.ivars().state.borrow_mut().send_whole_again();
            self.say(&self.words());
        }

        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            self.ivars()
                .state
                .borrow()
                .records
                .note_tick(link.timestamp(), link.targetTimestamp());
            self.refresh();
        }

        #[unsafe(method(poll:))]
        fn poll(&self, _timer: &NSTimer) {
            let mut state = self.ivars().state.borrow_mut();
            let any = state.take_results();
            let shows_screen = state.pass.is_none();
            let starts = shows_screen && state.starts_itself_after(STARTS_ITSELF_AFTER);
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
        self.ivars().state.borrow_mut().begin(pass);
        UIApplication::sharedApplication(self.mtm()).setIdleTimerDisabled(true);
        self.ivars().views.screen.setHidden(true);
        self.show_banner();
        self.ivars().scene.ask_for_layout_pass();
        self.use_link(Some(LinkRates::Plain));
    }

    fn refresh(&self) {
        let mut state = self.ivars().state.borrow_mut();
        if state.pass != Some(Pass::Itself) {
            return;
        }
        let goes_on = state.refresh(&self.ivars().scene);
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
        state.post_whole(&self.ivars().scene);
        state.end_pass();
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
                    link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
                };
                link
            }
        };
        self.ivars().link.replace(Some(link));
    }
}

struct ButtonLook<'a> {
    title: &'a str,
    frame: CGRect,
    action: Sel,
}

fn aim(button: &UIButton, look: &ButtonLook<'_>, target: &MeasuringController) {
    button.setTitle_forState(
        Some(&NSString::from_str(look.title)),
        UIControlState::Normal,
    );
    button.setFrame(look.frame);
    button.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    let target: &AnyObject = target.as_ref();
    // SAFETY: the controller defines each action given here, taking the sender as its one argument, and outlives
    // the button: it is kept until the process ends.
    unsafe {
        button.addTarget_action_forControlEvents(
            Some(target),
            look.action,
            UIControlEvents::TouchUpInside,
        );
    };
}

fn label(mtm: MainThreadMarker, frame: CGRect, font_size: f64) -> Retained<UILabel> {
    let label = UILabel::initWithFrame(UILabel::alloc(mtm), frame);
    label.setNumberOfLines(0);
    label.setTextAlignment(NSTextAlignment::Left);
    // SAFETY: `setFont:` is given a font, never nil.
    unsafe { label.setFont(Some(&UIFont::systemFontOfSize(font_size))) };
    label
}

fn screen_views(mtm: MainThreadMarker, bounds: CGRect) -> (Views, f64) {
    let width = bounds.size.width;
    let screen = UIView::initWithFrame(UIView::alloc(mtm), bounds);
    screen.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
    screen.setAutoresizingMask(
        UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
    );
    let theme = &SCREEN_THEME;
    let words_height = BUTTONS
        .mul_add(
            -theme.button_pitch,
            bounds.size.height - theme.space_above_home_indicator,
        )
        .max(theme.least_words_height);
    let words = label(
        mtm,
        CGRect::new(
            CGPoint::new(theme.side_margin, theme.words_top),
            CGSize::new(theme.side_margin.mul_add(-2.0, width), words_height),
        ),
        theme.words_font_size,
    );
    screen.addSubview(&words);
    let banner = label(
        mtm,
        CGRect::new(
            CGPoint::new(theme.banner_left, theme.banner_top),
            CGSize::new(
                width - theme.banner_width_given_to_next,
                theme.banner_height,
            ),
        ),
        theme.banner_font_size,
    );
    banner.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    banner.setHidden(true);
    let next = UIButton::buttonWithType(UIButtonType::System, mtm);
    next.setHidden(true);
    let views = Views {
        screen,
        words,
        banner,
        next,
    };
    (
        views,
        theme.words_top + words_height + theme.words_to_buttons,
    )
}

fn place_controls(mtm: MainThreadMarker, controller: &MeasuringController, buttons_top: f64) {
    let views = &controller.ivars().views;
    let width = views.screen.bounds().size.width;
    let theme = &SCREEN_THEME;
    let next = ButtonLook {
        title: "Next",
        frame: CGRect::new(
            CGPoint::new(width - theme.next_left_from_right_edge, theme.next_top),
            CGSize::new(theme.next_width, theme.next_height),
        ),
        action: sel!(next:),
    };
    aim(&views.next, &next, controller);
    let actions = [
        ("Run by itself", sel!(runItself:)),
        ("Run by hand", sel!(runByHand:)),
        ("Copy the numbers", sel!(copyNumbers:)),
        ("Send again", sel!(sendAgain:)),
    ];
    let mut top = buttons_top;
    for (title, action) in actions {
        let look = ButtonLook {
            title,
            frame: CGRect::new(
                CGPoint::new(theme.side_margin, top),
                CGSize::new(theme.side_margin.mul_add(-2.0, width), theme.button_height),
            ),
            action,
        };
        let button = UIButton::buttonWithType(UIButtonType::System, mtm);
        aim(&button, &look, controller);
        views.screen.addSubview(&button);
        top += theme.button_pitch;
    }
}

/// The scene watcher that lays the measuring screen over the app when its scene shows.
pub struct MeasuringScene {
    options: Option<MeasuringOptions>,
    turning_shape: Option<TurningShape>,
    records: Rc<FrameRecords>,
}

impl MeasuringScene {
    /// Lays the screen of `options` over the app once it shows, recording into `records`. With a `turning_shape` the
    /// pass that drives itself is over the scenarios of frame layers.
    pub const fn new(
        options: MeasuringOptions,
        turning_shape: Option<TurningShape>,
        records: Rc<FrameRecords>,
    ) -> Self {
        Self {
            options: Some(options),
            turning_shape,
            records,
        }
    }
}

impl SceneWatcher for MeasuringScene {
    fn root_in_place_of_app(
        &mut self,
        _mtm: MainThreadMarker,
        _frame: CGRect,
    ) -> Option<Retained<UIView>> {
        None
    }

    fn app_shown(&mut self, scene: AppScene) {
        let (Some(mtm), Some(options)) = (MainThreadMarker::new(), self.options.take()) else {
            return;
        };
        let state = State::new(options, self.turning_shape.take(), Rc::clone(&self.records));
        show_screen(mtm, scene, state);
    }
}

fn show_screen(mtm: MainThreadMarker, scene: AppScene, state: State) {
    let Some(window) = scene.scroll_view().and_then(|view| view.window()) else {
        eprintln!(
            "notebook-ios-measuring: the app was shown in no window, so no measuring screen was laid over it"
        );
        return;
    };
    let root: &UIView = &window;
    let (views, buttons_top) = screen_views(mtm, root.bounds());
    root.addSubview(&views.screen);
    root.addSubview(&views.banner);
    root.addSubview(&views.next);
    let controller = MeasuringController::alloc(mtm).set_ivars(ControllerIvars {
        scene,
        views,
        state: RefCell::new(state),
        link: RefCell::new(None),
        link_rates: Cell::new(None),
        words_shown: RefCell::new(String::new()),
        banner_shown: RefCell::new(None),
        low_power_shown: Cell::new(low_power_and_heat().0),
    });
    // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
    let controller: Retained<MeasuringController> = unsafe { msg_send![super(controller), init] };
    place_controls(mtm, &controller, buttons_top);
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
