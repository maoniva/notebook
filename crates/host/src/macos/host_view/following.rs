use std::time::{Duration, Instant};

use host_contract::{HostTime, PointerShape, TextInputRequest, WindowPlace};
use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, sel};
use objc2_app_kit::{NSCursor, NSTrackingArea, NSTrackingAreaOptions};
use objc2_foundation::{NSRect, NSRunLoop, NSRunLoopCommonModes, NSTimer};

use super::HostContentView;
use super::input::unmark;
use crate::apple::ScrollerHost;

/// What the content view keeps of what the app asked of the platform: whether text input is started, the timer
/// that wakes the app and the pointer's shape, with the window's place before it was zoomed.
#[derive(Debug, Default)]
pub struct Following {
    pub text_input_started: bool,
    pub before_zoomed: Option<WindowPlace>,
    wake_timer: Option<(HostTime, Retained<NSTimer>)>,
    pointer_shape: Option<PointerShape>,
}

impl HostContentView {
    /// Follows what the app asked of the platform since the last time: starts and stops text input, tells the
    /// input context of the app's own changes, shows the pointer shape it asked for and sets the timer that wakes it.
    /// It runs outside any call to the app, since the input context may call back into the view.
    pub(super) fn follow_app(&self) {
        let Some((requests, pointer_shape, wake_at, now)) = self.take_what_to_follow() else {
            return;
        };
        for request in requests {
            self.follow_text_input(request);
        }
        if let Some(shape) = pointer_shape {
            self.ivars().following.borrow_mut().pointer_shape = Some(shape);
            self.show_pointer_shape();
        }
        self.set_wake_timer(wake_at, now);
    }

    /// Wakes the app if the time it asked for has come.
    pub(super) fn wake_app(&self) {
        self.ivars().following.borrow_mut().wake_timer = None;
        let _ = self.with_host(ScrollerHost::wake_if_due);
    }

    /// Shows the pointer shape the app asked for last, over the scroll view too.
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

    /// Asks `AppKit` for the mouse's moves over the view, and for the moments it enters and leaves it, while the
    /// window is the key window.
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

    /// Notes in the frame log a key press that arrived at `arrived` and is handled now, if there is a frame log.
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
            host.wake_at(),
            now,
        ))
    }

    fn follow_text_input(&self, request: TextInputRequest) {
        match request {
            TextInputRequest::Start(_) => {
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
            TextInputRequest::EndComposing => {
                if let Some(context) = self.inputContext() {
                    context.discardMarkedText();
                }
                let _ = self.with_host(|host, now| host.with_text_input_at(now, unmark));
            }
        }
    }

    fn set_wake_timer(&self, wake_at: Option<HostTime>, now: HostTime) {
        let mut following = self.ivars().following.borrow_mut();
        if following.wake_timer.as_ref().map(|(at, _)| *at) == wake_at {
            return;
        }
        if let Some((_, timer)) = following.wake_timer.take() {
            timer.invalidate();
        }
        let Some(wake_at) = wake_at else {
            return;
        };
        let interval = wake_at
            .0
            .saturating_sub(now.0)
            .max(Duration::from_millis(1));
        // SAFETY: the timer is made with an interval, the view as its target, which the timer holds until it fires
        // or is invalidated, a selector the view answers with a timer argument, no user info and no repeating.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                interval.as_secs_f64(),
                self,
                sel!(wakeTimerFired:),
                None,
                false,
            )
        };
        // SAFETY: the main run loop takes a timer in its common modes, so it fires during a live scroll too.
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        following.wake_timer = Some((wake_at, timer));
    }
}

type WhatToFollow = (
    Vec<TextInputRequest>,
    Option<PointerShape>,
    Option<HostTime>,
    HostTime,
);

fn cursor_of(shape: PointerShape) -> Retained<NSCursor> {
    match shape {
        PointerShape::Arrow => NSCursor::arrowCursor(),
        PointerShape::Text => NSCursor::IBeamCursor(),
        PointerShape::Hand => NSCursor::pointingHandCursor(),
        PointerShape::Grab => NSCursor::openHandCursor(),
        PointerShape::Grabbing => NSCursor::closedHandCursor(),
    }
}
