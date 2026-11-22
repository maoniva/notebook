use std::time::Instant;

use host_contract::{HostTime, PointerShape, TextInputRequest, WindowPlace};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass};
use objc2_app_kit::{NSCursor, NSTrackingArea, NSTrackingAreaOptions, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::HostContentView;
use super::input::unmark;
use host_apple::{ScrollerHost, WakeTimer, WindowChange};

/// What the content view keeps of what the app asked of the platform: whether text input is started, the timer
/// that wakes the app and the pointer's shape, with the window's place before it was zoomed.
#[derive(Debug, Default)]
pub struct Following {
    pub text_input_started: bool,
    pub before_zoomed: Option<WindowPlace>,
    wake_timer: WakeTimer,
    pointer_shape: Option<PointerShape>,
}

impl HostContentView {
    pub(super) fn follow_app(&self) {
        let Some((requests, pointer_shape, window_changes, wake_at, now)) =
            self.take_what_to_follow()
        else {
            return;
        };
        for request in requests {
            self.follow_text_input(request);
        }
        if let Some(window) = self.window() {
            for change in window_changes {
                change_window(&window, change);
            }
        }
        if let Some(shape) = pointer_shape {
            self.ivars().following.borrow_mut().pointer_shape = Some(shape);
            self.show_pointer_shape();
        }
        self.set_wake_timer(wake_at, now);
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
            host.take_window_changes(),
            host.wake_at(),
            now,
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
    Vec<WindowChange>,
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
        PointerShape::ResizeSideways => NSCursor::resizeLeftRightCursor(),
    }
}

/// Makes `change` to `window` at once: a least size of its content, enlarging a window under it while keeping its
/// top left corner, or a growth on either side, kept within the screen's visible frame. A growth along the window's
/// spring waits for ticket #139.
fn change_window(window: &NSWindow, change: WindowChange) {
    let frame = window.frame();
    let content = window.contentRectForFrameRect(frame);
    let wanted = match change {
        WindowChange::LeastSize(least) => {
            let least = NSSize::new(f64::from(least.width), f64::from(least.height));
            window.setContentMinSize(least);
            let width = content.size.width.max(least.width);
            let height = content.size.height.max(least.height);
            if width <= content.size.width && height <= content.size.height {
                return;
            }
            NSRect::new(
                NSPoint::new(content.origin.x, content.origin.y + content.size.height - height),
                NSSize::new(width, height),
            )
        }
        WindowChange::Grow { left, right } => {
            let mut left = f64::from(left);
            let mut right = f64::from(right);
            if let Some(screen) = window.screen() {
                let visible = screen.visibleFrame();
                left = left.min((frame.origin.x - visible.origin.x).max(0.0));
                right = right.min(
                    (visible.origin.x + visible.size.width - frame.origin.x - frame.size.width)
                        .max(0.0),
                );
            }
            NSRect::new(
                NSPoint::new(content.origin.x - left, content.origin.y),
                NSSize::new(content.size.width + left + right, content.size.height),
            )
        }
    };
    window.setFrame_display(window.frameRectForContentRect(wanted), true);
}
