use geometry::{Insets, pixels_from_f64};
use host_contract::{Appearance, AppearanceAsked, Frame, HostTime, Preferences, TimeZoneOffsets};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_foundation::{NSNotification, NSNotificationCenter};

use objc2_ui_kit::{
    UIEdgeInsets, UIKeyboardWillChangeFrameNotification, UIScrollView, UIScrollViewDelegate,
    UITraitEnvironment, UIUserInterfaceStyle, UIView,
};

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use crate::capitals_switch::keyboard_capitalizes_sentences;
use crate::edge_scrolling::SeenSpan;
use crate::keyboard_following::{AnnouncedMoveFollowing, KeyboardMove};
use crate::text_input_view::TextInputView;
use host_apple::{ScrollerHost, ViewSize, system_time_zone_offsets, watch_system_time_zone};
use host_shared::fallback_preferences;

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

    pub(super) fn watch_announced_keyboard_moves(&self) {
        // SAFETY: the name is a constant string that UIKit defines and never frees.
        let name = unsafe { UIKeyboardWillChangeFrameNotification };
        let (center, selector) = (
            NSNotificationCenter::defaultCenter(),
            sel!(keyboardWillChangeFrame:),
        );
        // SAFETY: the notification centre holds its observer weakly and stops calling it once it is freed, and the
        // scroll view defines `keyboardWillChangeFrame:`, taking the notification as its one argument.
        unsafe { center.addObserver_selector_name_object(self, selector, Some(name), None) };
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

    /// The scroll view as its own children's delegate, which asks for a layout pass as they move.
    pub fn as_delegate(&self) -> &ProtocolObject<dyn UIScrollViewDelegate> {
        ProtocolObject::from_ref(self)
    }

    pub(super) fn toolbar_holds_finger(&self) -> bool {
        self.text_input_view()
            .is_some_and(TextInputView::holds_toolbar_touch)
    }

    /// The part of the scroll view `UITextView` would show text in: below the status bar, and above the home
    /// indicator or the keyboard, whichever is higher.
    pub fn seen_span(&self) -> SeenSpan {
        let insets = self.safeAreaInsets();
        let above_home_indicator = self.bounds().size.height - insets.bottom;
        SeenSpan {
            top: insets.top,
            bottom: above_home_indicator.min(self.ivars().keyboard.top_on_screen()),
        }
    }

    pub(super) fn start_following_keyboard(&self) {
        let target: &AnyObject = self.as_ref();
        self.ivars().keyboard.start(target, sel!(followKeyboard:));
    }

    pub(super) fn follow_announced_keyboard_move(&self, notification: &NSNotification) {
        match self.ivars().keyboard.follow_announced_move(notification) {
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
            AnnouncedMoveFollowing::NotAnnounced { reason } => {
                self.note_happening("keyboard move not announced", reason);
            }
        }
    }

    pub(super) fn report_keyboard(&self) {
        let keyboard = &self.ivars().keyboard;
        if let Some(KeyboardMove { covered }) = keyboard.moved(self.isTracking()) {
            self.note_happening("keyboard moved", &format!("covered={covered:?}"));
            if self
                .with_host(|host, now| host.set_keyboard(covered, now))
                .is_none()
            {
                keyboard.forget_last_move();
            }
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
            covered: insets(self.safeAreaInsets()),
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

fn insets(edges: UIEdgeInsets) -> Insets {
    Insets {
        top: pixels_from_f64(edges.top),
        right: pixels_from_f64(edges.right),
        bottom: pixels_from_f64(edges.bottom),
        left: pixels_from_f64(edges.left),
    }
}
