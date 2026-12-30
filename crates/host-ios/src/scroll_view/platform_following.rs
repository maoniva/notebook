use geometry::{Insets, Rect, pixels_from_f64};
use host_contract::{Appearance, AppearanceAsked, Frame, HostTime, Preferences, TimeZoneOffsets};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSNotification;
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use objc2_ui_kit::{
    UIEdgeInsets, UIScrollView, UIScrollViewDelegate, UITraitEnvironment, UIUserInterfaceStyle,
    UIView,
};

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use crate::capitals_switch::keyboard_capitalizes_sentences;
use crate::edge_scrolling::SeenSpan;
use crate::keyboard_following::{AnnouncedMoveFollowing, KeyboardMove};
use crate::spring_move::Refresh;
use crate::text_input_view::TextInputView;
use host_apple::{ScrollerHost, ViewSize, system_time_zone_offsets, watch_system_time_zone};
use host_shared::fallback_preferences;

#[cfg(target_abi = "sim")]
const SIMULATOR_SHOWS_AFTER_REFRESH_IN_SECONDS: f64 = 0.008;

/// What the host last read of the system's own settings that no trait of a view tells.
pub struct SystemPreferences {
    time_zone: TimeZoneOffsets,
    capitalizes_sentences: bool,
}

impl SystemPreferences {
    pub fn read() -> Self {
        Self {
            time_zone: system_time_zone_offsets(),
            capitalizes_sentences: keyboard_capitalizes_sentences(),
        }
    }
}

impl HostScrollView {
    /// Each child scroll view's scroller, with how far it is moved from its start, as a scenario reads it.
    pub fn child_offsets(&self) -> Vec<(host_contract::ScrollerName, f64)> {
        self.ivars().children.borrow().offsets()
    }

    /// The scroll view of each child that scrolls up and down, with its height in points.
    pub fn vertical_child_scroll_views(&self) -> Vec<(Retained<UIScrollView>, f64)> {
        self.ivars().children.borrow().vertical_scroll_views()
    }

    /// The frame on screen, as the app last drew it, unless the host is busy.
    pub fn frame_on_screen(&self) -> Option<Frame> {
        self.ivars()
            .running
            .try_borrow()
            .ok()?
            .drawing
            .frame_on_screen()
    }

    /// Tells the frame watcher, if there is one, what the graphics card reported of the frames presented, unless
    /// the host is busy.
    pub fn tell_watcher_of_finished_frames(&self) {
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.tell_watcher_of_finished_frames();
        }
    }

    pub(super) fn root(&self) -> Option<Retained<UIView>> {
        self.superview()
    }

    pub(super) fn follow_system_time_zone_changes(&self) {
        let scroll_view = Weak::new(self);
        watch_system_time_zone(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.read_time_zone();
                scroll_view.need_layout();
            }
        });
    }

    fn read_time_zone(&self) {
        let time_zone = system_time_zone_offsets();
        self.ivars().system_preferences.borrow_mut().time_zone = time_zone;
    }

    pub(super) fn read_capitals_switch(&self) {
        let capitalizes_sentences = keyboard_capitalizes_sentences();
        self.ivars()
            .system_preferences
            .borrow_mut()
            .capitalizes_sentences = capitalizes_sentences;
    }

    /// Asks for the host's layout pass, which the root view runs.
    pub fn need_layout(&self) {
        if let Some(root) = self.root() {
            root.setNeedsLayout();
        }
    }

    /// Runs the host's layout pass in this call when it is needed, so that what the app draws reaches the screen with
    /// the caller's own changes.
    pub fn lay_out_now(&self) {
        if let Some(root) = self.root() {
            root.layoutIfNeeded();
        }
    }

    /// The scroll view as its own children's delegate, which asks for a layout pass as they move.
    pub fn as_delegate(&self) -> &ProtocolObject<dyn UIScrollViewDelegate> {
        ProtocolObject::from_ref(self)
    }

    pub(super) fn toolbar_holds_finger(&self) -> bool {
        self.text_input_view()
            .is_some_and(TextInputView::holds_toolbar_touch)
    }

    /// How far the platform covers the app area from each edge. The scroll view fills the root view, and UIKit tells
    /// it of its own insets only after the first layout pass, whose frame would then stand too high on the screen.
    fn insets_of_root(&self) -> UIEdgeInsets {
        self.root()
            .map_or_else(|| self.safeAreaInsets(), |root| root.safeAreaInsets())
    }

    /// The part of the scroll view `UITextView` would show text in: below the status bar, and above the home
    /// indicator or the keyboard, whichever is higher.
    pub fn seen_span(&self) -> SeenSpan {
        let insets = self.insets_of_root();
        let above_home_indicator = self.bounds().size.height - insets.bottom;
        SeenSpan {
            top: insets.top,
            bottom: above_home_indicator.min(self.ivars().keyboard.top_on_screen()),
        }
    }

    /// Reads the on-screen keyboard at each screen refresh from now until it stays still, over the app area and over the
    /// sheet.
    pub fn start_following_keyboard(&self) {
        let target: &AnyObject = self.as_ref();
        self.ivars().keyboard.start(target, sel!(followKeyboard:));
    }

    pub(super) fn follow_announced_keyboard_move(&self, notification: &NSNotification) {
        let keyboard = &self.ivars().keyboard;
        match keyboard.follow_announced_move(notification, self.isTracking()) {
            AnnouncedMoveFollowing::Followed {
                announced,
                from_top,
            } => {
                let curve = announced
                    .curve
                    .map_or_else(|| "missing".to_owned(), |curve| curve.to_string());
                self.note_happening(
                    "keyboard move announced",
                    &format!(
                        "from={from_top:.1} end={:.1} seconds={:.3} curve={curve}",
                        announced.end_top, announced.seconds
                    ),
                );
            }
            AnnouncedMoveFollowing::AtOnce { moved } => {
                self.note_happening("keyboard move announced", "at once");
                if let Some(moved) = moved {
                    self.tell_app_of_keyboard(&moved);
                }
            }
            AnnouncedMoveFollowing::NotAnnounced { reason } => {
                self.note_happening("keyboard move not announced", reason);
            }
        }
    }

    pub(super) fn report_keyboard(&self, display_link: &CADisplayLink) {
        let refreshed = display_link.timestamp();
        let refresh = Refresh {
            came_at: refreshed,
            interval: display_link.targetTimestamp() - refreshed,
        };
        let keyboard = &self.ivars().keyboard;
        keyboard.note_refresh(refresh);
        if let Some(sheet) = self.sheet_view() {
            sheet.report_keyboard();
        }
        if let Some(moved) = keyboard.moved(shown_at(refresh), self.isTracking()) {
            self.tell_app_of_keyboard(&moved);
        }
    }

    /// Tells the app of the keyboard before a frame is drawn while the keyboard moves. UIKit can lay the view out in a
    /// refresh before the keyboard's display link calls, and then leaves the link out of it, so the frame would show
    /// what stands on the keyboard where it was a refresh ago. While springs move the keyboard, it has one place in a
    /// refresh, so a second pass in it tells nothing.
    pub fn report_keyboard_before_drawing(&self) {
        let keyboard = &self.ivars().keyboard;
        if let Some(refresh) = keyboard.last_refresh()
            && let Some(moved) = keyboard.moved(shown_at(refresh), true)
        {
            self.tell_app_of_keyboard(&moved);
        }
    }

    fn tell_app_of_keyboard(&self, KeyboardMove { covered }: &KeyboardMove) {
        self.note_happening("keyboard moved", &format!("covered={covered:?}"));
        if self
            .with_host(|host, now| host.set_keyboard(*covered, now))
            .is_none()
        {
            self.ivars().keyboard.forget_last_move();
        }
    }

    pub(super) fn set_wake_timer(&self, wake_at: Option<HostTime>, now: HostTime) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: the scroll view answers `wakeTimerFired:` with the timer as its one argument, on the main thread.
        unsafe {
            self.ivars()
                .wake_timer
                .borrow_mut()
                .set(wake_at, now, target);
        }
    }

    pub(super) fn wake_app(&self) {
        self.ivars().wake_timer.borrow_mut().fired();
        let _ = self.with_host(ScrollerHost::wake_if_due);
    }
}

impl HostScrollView {
    pub(super) fn preferences(&self) -> Preferences {
        let system = self.ivars().system_preferences.borrow();
        Preferences {
            body_text_size: crate::IOS_BODY_TEXT_SIZE,
            time_zone: system.time_zone.clone(),
            capitalizes_sentences: system.capitalizes_sentences,
            ..fallback_preferences(self.platforms_own_appearance())
        }
    }

    pub(super) fn view_size(&self) -> ViewSize {
        let bounds = self.bounds();
        // SAFETY: `traitCollection` is read on the main thread, which `MainThreadOnly` guarantees for `self`, from
        // a valid view, and returns a valid trait collection whose `displayScale` is a plain number.
        let scale = unsafe { self.traitCollection().displayScale() };
        ViewSize {
            width: bounds.size.width,
            height: bounds.size.height,
            scale: if scale > 0.0 { scale } else { 1.0 },
            window_buttons: None,
            covered: insets(self.insets_of_root()),
        }
    }

    fn platforms_own_appearance(&self) -> Appearance {
        let scene = self.window().and_then(|window| window.windowScene());
        // SAFETY: `traitCollection` is read on the main thread, which `MainThreadOnly` guarantees for `self`, from
        // a valid scene or view, and returns a valid trait collection whose `userInterfaceStyle` is a plain
        // enumeration.
        let style = unsafe {
            scene
                .map_or_else(|| self.traitCollection(), |scene| scene.traitCollection())
                .userInterfaceStyle()
        };
        if style == UIUserInterfaceStyle::Dark {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }

    pub(super) fn draw_window_in(&self, asked: AppearanceAsked) {
        let style = match asked {
            AppearanceAsked::PlatformsOwn => UIUserInterfaceStyle::Unspecified,
            AppearanceAsked::Always(Appearance::Dark) => UIUserInterfaceStyle::Dark,
            AppearanceAsked::Always(Appearance::Light) => UIUserInterfaceStyle::Light,
        };
        if let Some(window) = self.window() {
            window.setOverrideUserInterfaceStyle(style);
        }
        self.need_layout();
    }
}

/// `rect` in a view's points, moved by `moved_by`.
pub fn moved_rect(rect: Rect, moved_by: CGPoint) -> CGRect {
    CGRect::new(
        CGPoint::new(
            f64::from(rect.origin.x) + moved_by.x,
            f64::from(rect.origin.y) + moved_by.y,
        ),
        CGSize::new(f64::from(rect.size.width), f64::from(rect.size.height)),
    )
}

/// The insets UIKit gives as `edges`, in points.
pub fn insets(edges: UIEdgeInsets) -> Insets {
    Insets {
        top: pixels_from_f64(edges.top),
        right: pixels_from_f64(edges.right),
        bottom: pixels_from_f64(edges.bottom),
        left: pixels_from_f64(edges.left),
    }
}

#[cfg(not(target_abi = "sim"))]
const fn shown_after_refresh(interval_to_next_refresh: f64) -> f64 {
    interval_to_next_refresh
}

#[cfg(target_abi = "sim")]
const fn shown_after_refresh(_interval_to_next_refresh: f64) -> f64 {
    SIMULATOR_SHOWS_AFTER_REFRESH_IN_SECONDS
}

fn shown_at(refresh: Refresh) -> f64 {
    let shown_after = shown_after_refresh(refresh.interval);
    refresh.frame_shown_at(CACurrentMediaTime(), shown_after)
}
