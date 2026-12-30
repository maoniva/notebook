use std::time::{Duration, Instant};

use host_contract::{
    AppearanceAsked, HostTime, Lifecycle, PointerShape, TextInputRequest, TextToLookUp,
    WindowGrowthMotion, WindowPlace,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadOnly, sel};
use objc2_app_kit::{NSCursor, NSEvent, NSTrackingArea, NSTrackingAreaOptions, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSTimer};

use crate::host_views::draw_window_in;
use crate::host_window::{set_window_buttons_opacity, set_window_edge_opacity};
use crate::menu_bar::show_app_menu_bar;
use crate::system_spell_checker::watch_typing_switches;
use crate::{MainButton, WindowGrowing, WindowMoving, take_shown_by_platform_dropping_the_sheet};

use super::HostContentView;
use super::input::unmark;
use super::platform_alerts::AlertShowing;
use super::platform_menus::OpenMenu;
use host_apple::{
    ScrollerHost, ShownByPlatformToFollow, WakeTimer, WindowChange, system_time_zone_offsets,
    watch_system_time_zone,
};

/// What the content view keeps of what the app asked of the platform: whether text input is started, the timer
/// that wakes the app and the pointer's shape, with the window's place before it was zoomed, what tells a drag that
/// moves the window from the app's presses, the button the mouse's main one stands for, the number of the press that activates the window, the menu and the
/// alert that are open,
/// and a growth of the window under way with the timer that steps it.
#[derive(Debug, Default)]
pub struct Following {
    pub text_input_started: bool,
    pub before_zoomed: Option<WindowPlace>,
    pub window_moving: WindowMoving<Retained<NSEvent>>,
    pub activating_press: Option<isize>,
    pub open_menu: OpenMenu,
    pub alert: AlertShowing,
    pub main_button: MainButton,
    wake_timer: WakeTimer,
    pointer_shape: Option<PointerShape>,
    growing: Option<(WindowGrowing, Instant)>,
    growth_timer: Option<Retained<NSTimer>>,
}

const GROWTH_STEP: Duration = Duration::from_millis(8);

impl HostContentView {
    pub(super) fn follow_system_changes(&self) {
        self.follow_system_time_zone_changes();
        self.follow_typing_switches();
        self.open_menus_from_the_run_loop();
        self.install_alert_wake();
        self.watch_text_composed_in_fields();
    }

    /// Tells the app the window became hidden or visible, if that changed.
    pub fn set_visible(&self, visible: bool) {
        let changed = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            let changed = running.visible != visible;
            running.visible = visible;
            changed
        };
        if changed {
            let lifecycle = if visible {
                Lifecycle::Foreground
            } else {
                Lifecycle::Background
            };
            self.with_host(|host, now| host.set_lifecycle(lifecycle, now));
            if visible {
                self.setNeedsLayout(true);
            }
        }
    }

    fn follow_system_time_zone_changes(&self) {
        let content_view = Weak::new(self);
        watch_system_time_zone(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view
                    .ivars()
                    .time_zone
                    .replace(system_time_zone_offsets());
                content_view.setNeedsLayout(true);
            }
        });
    }

    fn follow_typing_switches(&self) {
        let content_view = Weak::new(self);
        watch_typing_switches(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.setNeedsLayout(true);
            }
        });
    }

    pub(super) fn follow_app(&self) {
        let Some((
            requests,
            pointer_shape,
            (window_changes, appearance),
            (menu_bar, text_to_look_up),
            shown_by_platform,
            (wake_at, now),
        )) = self.take_what_to_follow()
        else {
            return;
        };
        if let Some(menu_bar) = menu_bar {
            let target: &AnyObject = self.as_ref();
            // SAFETY: the content view answers `menuBarItemChosen:` and `validateMenuItem:` with the item as their one
            // argument on the main thread, and lives as long as the program's one window, whose menus these are.
            unsafe { show_app_menu_bar(self.mtm(), &menu_bar, target) };
        }
        for request in requests {
            self.follow_text_input(request);
        }
        if let Some(window) = self.window() {
            for change in window_changes {
                self.change_window(&window, change);
            }
            if let Some(appearance) = appearance {
                draw_window_in(&window, appearance);
                self.open_alert_follows_appearance_of(&window);
                self.setNeedsLayout(true);
            }
        }
        if let Some(shape) = pointer_shape {
            self.ivars().following.borrow_mut().pointer_shape = Some(shape);
            self.show_pointer_shape();
        }
        if let Some(text) = text_to_look_up {
            self.show_what_the_platform_knows_of(&text);
        }
        self.set_wake_timer(wake_at, now);
        self.follow_menus(shown_by_platform.menus);
        self.follow_alerts(shown_by_platform.alerts);
    }

    fn change_window(&self, window: &NSWindow, change: WindowChange) {
        match change {
            WindowChange::LeastSize(least) => {
                if let Some(frame) = least_size_frame(window, least) {
                    window.setFrame_display(frame, true);
                }
            }
            WindowChange::Grow {
                left,
                right,
                motion,
            } => self.grow_window(window, (left, right), motion),
            WindowChange::ButtonsOpacity(opacity) => set_window_buttons_opacity(window, opacity),
            WindowChange::EdgeOpacity(opacity) => set_window_edge_opacity(window, opacity),
        }
    }

    fn grow_window(
        &self,
        window: &NSWindow,
        (left, right): (f32, f32),
        motion: WindowGrowthMotion,
    ) {
        let mut following = self.ivars().following.borrow_mut();
        let goal = following
            .growing
            .map_or_else(|| frame_edges(window), |(growing, _)| growing.goal());
        let (left, right) = growth_within_screen(window, goal, left, right);
        let growing = match following.growing {
            Some((growing, started)) => growing.widened(started.elapsed(), left, right),
            None => WindowGrowing::new(frame_edges(window), left, right, motion),
        };
        if growing.is_done_at(Duration::ZERO) {
            following.growing = None;
            drop(following);
            set_frame_edges(window, growing.goal());
            return;
        }
        following.growing = Some((growing, Instant::now()));
        if following.growth_timer.is_none() {
            let target: &AnyObject = self.as_ref();
            // SAFETY: the timer is made with an interval, the content view as its target, which answers
            // `windowGrowthStep:` with the timer as its one argument on the main thread and which the timer holds
            // until it is invalidated, no user info, and repeating.
            let timer = unsafe {
                NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                    GROWTH_STEP.as_secs_f64(),
                    target,
                    sel!(windowGrowthStep:),
                    None,
                    true,
                )
            };
            // SAFETY: `NSRunLoopCommonModes` is a constant Foundation defines before any code runs and never frees,
            // and the timer is a valid, retained `NSTimer` that the run loop retains in turn.
            unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
            following.growth_timer = Some(timer);
        }
    }

    pub(super) fn step_window_growth(&self) {
        let step = {
            let mut following = self.ivars().following.borrow_mut();
            let Some((growing, started)) = following.growing else {
                if let Some(timer) = following.growth_timer.take() {
                    timer.invalidate();
                }
                return;
            };
            let elapsed = started.elapsed();
            if growing.is_done_at(elapsed) {
                following.growing = None;
                if let Some(timer) = following.growth_timer.take() {
                    timer.invalidate();
                }
            }
            growing.edges_at(elapsed)
        };
        if let Some(window) = self.window() {
            set_frame_edges(&window, step);
        }
    }

    pub(super) fn wake_app(&self) {
        self.ivars().following.borrow_mut().wake_timer.fired();
        let _ = self.with_host(ScrollerHost::wake_if_due);
    }

    pub(super) fn show_pointer_shape(&self) {
        let shape = self
            .ivars()
            .following
            .borrow()
            .pointer_shape
            .unwrap_or(PointerShape::Arrow);
        let cursor = cursor_of(shape);
        cursor.set();
        self.scroll_view()
            .contentView()
            .setDocumentCursor(Some(&cursor));
    }

    pub(super) fn track_the_mouse(&self) {
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::CursorUpdate
            | NSTrackingAreaOptions::ActiveInKeyWindow
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the area is made with a rectangle, which `InVisibleRect` ignores, AppKit's own options, the view
        // as its owner, which outlives the area since the view holds it, and no user info.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                options,
                Some(self),
                None,
            )
        };
        self.addTrackingArea(&area);
    }

    pub(super) fn note_happening(&self, happening: &str, details: &str) {
        if let Ok(running) = self.ivars().running.try_borrow()
            && let Some(frame_log) = running.timing.frame_log.as_ref()
        {
            frame_log.happening(happening, details);
        }
    }

    /// Writes the moment the window is made to the frame log, if there is one.
    pub fn note_window_opened(&self) {
        if let Some(frame_log) = self.ivars().running.borrow().timing.frame_log.as_ref() {
            frame_log.window_opened();
        }
    }

    pub(super) fn note_key_pressed(&self, arrived: Instant) {
        if let Ok(running) = self.ivars().running.try_borrow()
            && let Some(frame_log) = running.timing.frame_log.as_ref()
        {
            frame_log.key_pressed(arrived, Instant::now());
        }
    }

    fn take_what_to_follow(&self) -> Option<WhatToFollow> {
        let mut running = self.ivars().running.try_borrow_mut().ok()?;
        let now = HostTime(running.timing.started.elapsed());
        let host = running.host.as_mut()?;
        Some((
            host.take_text_input_requests(),
            host.take_pointer_shape(),
            (host.take_window_changes(), host.take_appearance()),
            (host.take_menu_bar(), host.take_text_to_look_up()),
            take_shown_by_platform_dropping_the_sheet(host),
            (host.wake_at(), now),
        ))
    }

    fn follow_text_input(&self, request: TextInputRequest) {
        match request {
            TextInputRequest::Start { .. } => {
                self.ivars().following.borrow_mut().text_input_started = true;
                if let Some(window) = self.window() {
                    window.makeFirstResponder(Some(self));
                }
            }
            TextInputRequest::Stop => {
                self.ivars().following.borrow_mut().text_input_started = false;
                if let Some(context) = self.inputContext() {
                    context.discardMarkedText();
                }
            }
            TextInputRequest::Changed(_) => {
                if let Some(context) = self.inputContext() {
                    context.invalidateCharacterCoordinates();
                }
            }
            TextInputRequest::RaiseKeyboard => {}
            TextInputRequest::EndComposing => {
                if let Some(context) = self.inputContext() {
                    context.discardMarkedText();
                }
                let _ = self.with_host(|host, now| host.with_text_input_at(now, unmark));
            }
        }
    }

    fn set_wake_timer(&self, wake_at: Option<HostTime>, now: HostTime) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: the content view answers `wakeTimerFired:` with the timer as its one argument, on the main thread.
        unsafe {
            self.ivars()
                .following
                .borrow_mut()
                .wake_timer
                .set(wake_at, now, target);
        }
    }
}

type WhatToFollow = (
    Vec<TextInputRequest>,
    Option<PointerShape>,
    (Vec<WindowChange>, Option<AppearanceAsked>),
    (Option<host_contract::MenuBar>, Option<TextToLookUp>),
    ShownByPlatformToFollow,
    (Option<HostTime>, HostTime),
);

fn cursor_of(shape: PointerShape) -> Retained<NSCursor> {
    match shape {
        PointerShape::Arrow => NSCursor::arrowCursor(),
        PointerShape::Text => NSCursor::IBeamCursor(),
        PointerShape::Hand => NSCursor::pointingHandCursor(),
        PointerShape::Grab => NSCursor::openHandCursor(),
        PointerShape::Grabbing => NSCursor::closedHandCursor(),
        PointerShape::ResizeSideways => NSCursor::columnResizeCursor(),
    }
}

fn least_size_frame(window: &NSWindow, least: geometry::Size) -> Option<NSRect> {
    let content = window.contentRectForFrameRect(window.frame());
    let least = NSSize::new(f64::from(least.width), f64::from(least.height));
    window.setContentMinSize(least);
    let width = content.size.width.max(least.width);
    let height = content.size.height.max(least.height);
    if width <= content.size.width && height <= content.size.height {
        return None;
    }
    Some(window.frameRectForContentRect(NSRect::new(
        NSPoint::new(
            content.origin.x,
            content.origin.y + content.size.height - height,
        ),
        NSSize::new(width, height),
    )))
}

fn growth_within_screen(window: &NSWindow, edges: (f64, f64), left: f32, right: f32) -> (f64, f64) {
    let mut left = f64::from(left);
    let mut right = f64::from(right);
    if let Some(screen) = window.screen() {
        let visible = screen.visibleFrame();
        left = left.min((edges.0 - visible.origin.x).max(0.0));
        right = right.min((visible.origin.x + visible.size.width - edges.1).max(0.0));
    }
    (left, right)
}

fn set_frame_edges(window: &NSWindow, (left, right): (f64, f64)) {
    let frame = window.frame();
    window.setFrame_display(
        NSRect::new(
            NSPoint::new(left, frame.origin.y),
            NSSize::new(right - left, frame.size.height),
        ),
        true,
    );
}

fn frame_edges(window: &NSWindow) -> (f64, f64) {
    let frame = window.frame();
    (frame.origin.x, frame.origin.x + frame.size.width)
}
