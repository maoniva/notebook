use std::cell::{Cell, RefCell};

use block2::RcBlock;
use geometry::{Point, Rect, Size, pixels_from_f64};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadOnly, Message};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSNotification, NSNumber, NSString, NSValue};
use objc2_quartz_core::{CADisplayLink, CALayer, CAMediaTiming, CASpringAnimation};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions, UIKeyboardAnimationCurveUserInfoKey,
    UIKeyboardAnimationDurationUserInfoKey, UIKeyboardFrameEndUserInfoKey, UIView,
    UIViewAnimationOptions,
};

use super::keyboard_tops::{KeyboardTops, height_covered, height_covered_of_moving_view};
use super::refresh_rate::moving_display_link;
use super::spring_move::{Refresh, SpringMove};

const STILL_REFRESHES_TO_STOP: u8 = 2;
const ANIMATION_CURVE_FIRST_OPTION_BIT: usize = 16;

/// A move of the on-screen keyboard: the part of the app area it covers now, or `None` when it covers none.
pub struct KeyboardMove {
    pub covered: Option<Rect>,
}

/// A move of the keyboard as UIKit announces it before it starts: where the keyboard's top ends, in the root view's
/// points, and how long the move lasts with which of UIKit's animation curves, `None` when it names none.
pub struct AnnouncedMove {
    pub end_top: f64,
    pub seconds: f64,
    pub curve: Option<usize>,
}

impl AnnouncedMove {
    /// The options that animate a view with the move's curve, which UIKit gives as a `UIViewAnimationCurve` and
    /// takes back in the bits of `UIViewAnimationOptions` from the sixteenth: with no curve named, ease in and out,
    /// the curve numbered 0.
    #[must_use]
    pub const fn animation_options(&self) -> UIViewAnimationOptions {
        let curve = match self.curve {
            Some(curve) => curve,
            None => 0,
        };
        UIViewAnimationOptions(curve << ANIMATION_CURVE_FIRST_OPTION_BIT)
    }
}

/// What the host did with a notification that the keyboard is about to move.
pub enum AnnouncedMoveFollowing {
    /// The announced move's view animates `announced`, from the keyboard's top on screen at `from_top`.
    Followed {
        announced: AnnouncedMove,
        from_top: f64,
    },
    /// The keyboard goes to the end the notification gives with no animation, and the announced move's view stops.
    AtOnce { moved: Option<KeyboardMove> },
    /// The notification announces no move to follow, for `reason`, and the announced move's view stops.
    NotAnnounced { reason: &'static str },
}

/// A hidden view that reaches from the on-screen keyboard's top to the bottom of the view it was installed in.
///
/// It is tied to that view's `keyboardLayoutGuide`, so its layer's presentation follows the keyboard frame by frame as
/// `UIKit` animates it, and as an interactive dismissal drags it.
pub struct KeyboardGuideView {
    spacer: Retained<UIView>,
}

impl KeyboardGuideView {
    /// Follows the keyboard over `covered_view`.
    pub fn install(covered_view: &UIView) -> Self {
        let mtm = covered_view.mtm();
        let spacer = UIView::new(mtm);
        spacer.setHidden(true);
        spacer.setUserInteractionEnabled(false);
        spacer.setTranslatesAutoresizingMaskIntoConstraints(false);
        covered_view.addSubview(&spacer);
        let guide = covered_view.keyboardLayoutGuide();
        guide.setUsesBottomSafeArea(false);
        let constraints = [
            spacer
                .leadingAnchor()
                .constraintEqualToAnchor(&covered_view.leadingAnchor()),
            spacer
                .trailingAnchor()
                .constraintEqualToAnchor(&covered_view.trailingAnchor()),
            spacer
                .topAnchor()
                .constraintEqualToAnchor(&guide.topAnchor()),
            spacer
                .bottomAnchor()
                .constraintEqualToAnchor(&covered_view.bottomAnchor()),
        ];
        objc2_ui_kit::NSLayoutConstraint::activateConstraints(
            &NSArray::from_retained_slice(&constraints),
            mtm,
        );
        Self { spacer }
    }

    fn top_on_screen(&self) -> f64 {
        top_presented_now(&self.spacer.layer())
    }

    /// How much of the covered view, `height` tall as laid out, the keyboard covers, while either may be moving.
    pub fn height_covered_of(&self, height: f64) -> f64 {
        height_covered_of_moving_view(height, self.top_on_screen(), self.top_laid_out())
    }

    fn top_laid_out(&self) -> f64 {
        self.spacer.layer().frame().origin.y
    }
}

/// Where the on-screen keyboard will be once the frame drawn now is shown, worked out at each screen refresh while it
/// moves, before each frame drawn meanwhile, and from the notification of a move with no duration.
///
/// One hidden view in the root view follows the keyboard's layout guide ([`KeyboardGuideView`]). Another animates to
/// the end of each move UIKit announces, for the move after an interactive dismissal is let go, which the guide jumps
/// over ([`KeyboardTops`]). A display link reads them at each refresh from the moment the keyboard is about to move, or
/// a drag of the scroll view begins, until the keyboard has stayed still for two refreshes. The keyboard over the sheet
/// is read at the same refreshes.
pub struct KeyboardFollowing {
    root: Retained<UIView>,
    guide: KeyboardGuideView,
    announced_move_view: Retained<UIView>,
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
    still_refreshes: Cell<u8>,
    last_top: Cell<Option<f64>>,
    last_refresh: Cell<Option<Refresh>>,
}

impl KeyboardFollowing {
    /// Follows the keyboard over `root`, whose bounds are the app area.
    pub fn install(root: &UIView) -> Self {
        let mtm = root.mtm();
        let guide = KeyboardGuideView::install(root);
        let announced_move_view = UIView::new(mtm);
        announced_move_view.setHidden(true);
        announced_move_view.setUserInteractionEnabled(false);
        root.addSubview(&announced_move_view);
        Self {
            root: root.retain(),
            guide,
            announced_move_view,
            display_link: RefCell::new(None),
            still_refreshes: Cell::new(0),
            last_top: Cell::new(None),
            last_refresh: Cell::new(None),
        }
    }

    fn animate_announced_move(&self, announced: &AnnouncedMove, from_top: f64) {
        let width = self.root.bounds().size.width;
        let at_top = |top: f64| CGRect::new(CGPoint::new(0.0, top), CGSize::new(width, 0.0));
        let from = at_top(from_top);
        self.end_announced_move();
        let view = self.announced_move_view.clone();
        let place_at_start = RcBlock::new(move || view.setFrame(from));
        UIView::performWithoutAnimation(&place_at_start, self.root.mtm());
        let view = self.announced_move_view.clone();
        let end = at_top(announced.end_top);
        let move_to_end = RcBlock::new(move || view.setFrame(end));
        UIView::animateWithDuration_delay_options_animations_completion(
            announced.seconds,
            0.0,
            announced.animation_options(),
            &move_to_end,
            None,
            self.root.mtm(),
        );
    }

    /// Ends the announced move's view's animation, so that the guide's view is read again: for a move UIKit
    /// announces with no time, or a drag that takes the keyboard where a finger puts it.
    pub fn end_announced_move(&self) {
        self.announced_move_view.layer().removeAllAnimations();
    }

    fn announced_move(&self, notification: &NSNotification) -> Result<AnnouncedMove, &'static str> {
        let info = notification.userInfo().ok_or("no user info")?;
        // SAFETY: the keys are UIKit's constants, which live as long as the program.
        let (end_key, seconds_key, curve_key) = unsafe {
            (
                UIKeyboardFrameEndUserInfoKey,
                UIKeyboardAnimationDurationUserInfoKey,
                UIKeyboardAnimationCurveUserInfoKey,
            )
        };
        let end_on_screen = info
            .objectForKey(end_key)
            .and_then(|end| end.downcast::<NSValue>().ok())
            .ok_or("no end frame")?;
        // SAFETY: UIKit gives the keyboard's end as an `NSValue` holding a `CGRect`, in the screen's coordinates.
        let end_on_screen = unsafe { end_on_screen.CGRectValue() };
        let end = self.root.convertRect_fromView(end_on_screen, None);
        let number = |key: &NSString| info.objectForKey(key)?.downcast::<NSNumber>().ok();
        let seconds = number(seconds_key).map_or(0.0, |seconds| seconds.doubleValue());
        let curve = number(curve_key).map(|curve| curve.unsignedIntegerValue());
        Ok(AnnouncedMove {
            end_top: end.origin.y.min(self.root.bounds().size.height),
            seconds,
            curve,
        })
    }

    /// Follows the move `notification`, from `UIKeyboardWillChangeFrameNotification`, announces, animating the
    /// announced move's view from where the keyboard is now to the move's end, with its duration and curve, in place of
    /// any move it was animating: UIKit adds a view's animations together, so the one before would otherwise go on
    /// moving it. A notification with no duration, as when the emoji keyboard takes the letters' place, says where the
    /// keyboard is in the very next frame. One with no end announces no move to follow, nor does one with no duration
    /// while `finger_on_scroll_view`, since the finger may be dragging the keyboard. Each of these ends that view's
    /// animation. Says which it did.
    pub fn follow_announced_move(
        &self,
        notification: &NSNotification,
        finger_on_scroll_view: bool,
    ) -> AnnouncedMoveFollowing {
        match self.announced_move(notification) {
            Ok(announced) if announced.seconds <= 0.0 && finger_on_scroll_view => {
                self.end_announced_move();
                AnnouncedMoveFollowing::NotAnnounced {
                    reason: "no duration under a finger",
                }
            }
            Ok(announced) if announced.seconds <= 0.0 => {
                self.end_announced_move();
                AnnouncedMoveFollowing::AtOnce {
                    moved: self.record_top(announced.end_top),
                }
            }
            Ok(announced) => {
                let from_top = self.top_on_screen();
                self.animate_announced_move(&announced, from_top);
                AnnouncedMoveFollowing::Followed {
                    announced,
                    from_top,
                }
            }
            Err(reason) => {
                self.end_announced_move();
                AnnouncedMoveFollowing::NotAnnounced { reason }
            }
        }
    }

    /// Reads the keyboard at each screen refresh from now until it stays still, calling `tick` on `target` at each.
    pub fn start(&self, target: &AnyObject, tick: Sel) {
        self.still_refreshes.set(0);
        if self.display_link.borrow().is_some() {
            return;
        }
        // SAFETY: the display link calls `tick` on `target` with itself as the one argument, and `target` is the
        // scroll view, which defines that method taking a display link; the link holds the scroll view strongly
        // until `stop` invalidates it.
        let display_link = unsafe { moving_display_link(target, tick) };
        self.display_link.replace(Some(display_link));
    }

    /// The part of the app area the keyboard covers when a frame shown at `shown_at` is on screen, in seconds on Core
    /// Animation's clock, if it moved since the last call, and `None` inside when no keyboard covers any of it. At the
    /// second refresh in a row with no move, the display link stops. With `keep_reading` a read with no move does not
    /// count towards that, as while the person drags the scroll view, or before a frame is drawn, which may be a second
    /// read in one refresh.
    pub fn moved(&self, shown_at: f64, keep_reading: bool) -> Option<KeyboardMove> {
        let top = self.top_by(|layer| top_worked_out_at(layer, shown_at));
        let moved = self.record_top(top);
        if moved.is_none() && !keep_reading {
            let still = self.still_refreshes.get().saturating_add(1);
            self.still_refreshes.set(still);
            if still >= STILL_REFRESHES_TO_STOP {
                self.stop();
            }
        }
        moved
    }

    fn record_top(&self, top: f64) -> Option<KeyboardMove> {
        if self.last_top.replace(Some(top)) == Some(top) {
            return None;
        }
        self.still_refreshes.set(0);
        Some(KeyboardMove {
            covered: self.covered(top),
        })
    }

    /// Forgets where the keyboard was last read, so that the next refresh reports it again, as when the app could
    /// not be told.
    pub fn forget_last_move(&self) {
        self.last_top.set(None);
    }

    /// Notes the refresh the display link last called for.
    pub fn note_refresh(&self, refresh: Refresh) {
        self.last_refresh.set(Some(refresh));
    }

    /// The refresh the display link last called for, while the keyboard is read at each.
    pub const fn last_refresh(&self) -> Option<Refresh> {
        self.last_refresh.get()
    }

    /// Stops reading the keyboard at each refresh.
    pub fn stop(&self) {
        self.last_refresh.set(None);
        if let Some(display_link) = self.display_link.take() {
            display_link.invalidate();
        }
    }

    /// How far from the top of the app area the keyboard's top is on screen now: the app area's height when no
    /// keyboard is up.
    pub fn top_on_screen(&self) -> f64 {
        self.top_by(top_presented_now)
    }

    fn top_by(&self, top_of: impl Fn(&CALayer) -> f64) -> f64 {
        let announced = self.announced_move_view.layer();
        let announced_runs = announced
            .animationKeys()
            .is_some_and(|keys| keys.count() > 0);
        KeyboardTops {
            guide_shown: top_of(&self.guide.spacer.layer()),
            guide_laid_out: self.guide.top_laid_out(),
            announced_shown: announced_runs.then(|| top_of(&announced)),
        }
        .on_screen()
    }

    fn covered(&self, top: f64) -> Option<Rect> {
        let size = self.root.bounds().size;
        let height = height_covered(size.height, top);
        (height > 0.0).then(|| {
            Rect::new(
                Point::new(0.0, pixels_from_f64(top.max(0.0))),
                Size::new(pixels_from_f64(size.width), pixels_from_f64(height)),
            )
        })
    }
}

fn top_presented_now(layer: &CALayer) -> f64 {
    // SAFETY: the presentation layer is read on the main thread, where the view lives, and only its frame is read
    // from it, at once; it is a copy Core Animation makes for this call and is not changed.
    let presented = unsafe { layer.presentationLayer() };
    presented
        .map_or_else(|| layer.frame(), |presented| presented.frame())
        .origin
        .y
}

fn top_worked_out_at(layer: &CALayer, time: f64) -> f64 {
    spring_moves_of_top(layer).map_or_else(
        || top_presented_now(layer),
        |moves| {
            let time = layer.convertTime_fromLayer(time, None);
            let away: f64 = moves.iter().map(|spring| spring.away_at(time)).sum();
            layer.frame().origin.y + away
        },
    )
}

fn spring_moves_of_top(layer: &CALayer) -> Option<Vec<SpringMove>> {
    let keys = layer.animationKeys()?;
    keys.iter()
        .map(|key| {
            // SAFETY: the animation is a copy made for this call, on the main thread, where the layer's view lives.
            let animation = unsafe { layer.animationForKey(&key) }?;
            let spring = animation.downcast::<CASpringAnimation>().ok()?;
            spring_move_of_top(layer, &spring)
        })
        .collect()
}

fn spring_move_of_top(layer: &CALayer, spring: &CASpringAnimation) -> Option<SpringMove> {
    let from = spring.fromValue()?.downcast::<NSValue>().ok()?;
    // SAFETY: the value an animation of a layer's position starts from holds a `CGPoint`, and that of its size a
    // `CGSize`.
    let starts_away = unsafe {
        match spring.keyPath()?.to_string().as_str() {
            "position" => from.CGPointValue().y,
            "bounds.size" => -from.CGSizeValue().height * layer.anchorPoint().y,
            _ => return None,
        }
    };
    let began = spring.beginTime();
    let move_of_top = SpringMove {
        starts_away,
        began: (began > 0.0).then_some(began),
        seconds: spring.duration(),
        stiffness_per_mass: spring.stiffness() / spring.mass(),
        damping_per_mass: spring.damping() / spring.mass(),
    };
    let speed = f64::from(spring.speed());
    let starts_at_rest = spring.initialVelocity() == 0.0;
    (spring.isAdditive() && starts_at_rest && speed > 0.0).then(|| move_of_top.at_speed(speed))
}
