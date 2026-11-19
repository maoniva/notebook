use drawing_cpu::{Image, ImageSize, Renderer};
use geometry::{Insets, Point, Scale, Size, Vector, pixels_from_f64};
use host_contract::{
    App, AppArea, Appearance, EventOutcome, Frame, FrameRequest, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, Lifecycle, Modifiers, RequestId, ScrollDelta, ScrollEvent,
    ScrollPhase, ServiceFailure, ServiceResult,
};

use super::pixels::device_pixels;
use super::platform;
use crate::fallback_preferences::fallback_preferences;

const RENDERER_WORKER_THREADS: u16 = 4;

/// The size of a window's drawing surface, in device pixels, and how many device pixels make one pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSize {
    /// The width, in device pixels.
    pub width: u32,
    /// The height, in device pixels.
    pub height: u32,
    /// Device pixels per pixel, as the platform gives it.
    pub scale_factor: f64,
}

/// A movement of a wheel or of fingers on a touchpad, as the platform reports it: a positive `y` moves the content
/// down, which shows what lies above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// Lines, from a wheel that clicks.
    Lines {
        /// Lines to the right.
        x: f32,
        /// Lines down.
        y: f32,
    },
    /// Device pixels, from a touchpad or a smooth wheel.
    DevicePixels {
        /// Device pixels to the right.
        x: f64,
        /// Device pixels down.
        y: f64,
    },
}

/// The host contract's rules for one window on the desktop, without the window.
///
/// The window's event loop tells it what the platform did, in the platform's units, and asks it whether to draw,
/// when to wake and whether to close. It passes each change to the app as a host event, takes the app's requests
/// after every call to the app, and draws the app's frames into images of the surface's device pixels.
#[derive(Debug)]
pub struct WindowHost<A: App> {
    app: A,
    state: HostState,
    surface: SurfaceSize,
    renderer: Renderer,
    frame_wanted: bool,
    wake_at: Option<HostTime>,
    services_to_answer: Vec<RequestId>,
    close_requested: bool,
    close_wanted: bool,
    pointer_position: Point,
    modifiers: Modifiers,
    kept_requests: Option<Vec<HostRequest>>,
}

impl<A: App> WindowHost<A> {
    /// Starts `app` in a window whose surface is `surface`, sending it [`HostEventKind::Started`] at `now`.
    pub fn new(app: A, surface: SurfaceSize, now: HostTime) -> Self {
        Self::starting(app, surface, now, None)
    }

    /// Starts `app` as [`Self::new`] does, and keeps every request it makes for [`Self::take_kept_requests`].
    pub fn keeping_requests(app: A, surface: SurfaceSize, now: HostTime) -> Self {
        Self::starting(app, surface, now, Some(Vec::new()))
    }

    fn starting(
        app: A,
        surface: SurfaceSize,
        now: HostTime,
        kept_requests: Option<Vec<HostRequest>>,
    ) -> Self {
        let state = HostState {
            area: app_area(surface),
            abilities: platform::ABILITIES,
            preferences: fallback_preferences(Appearance::Light),
        };
        let mut host = Self {
            app,
            state,
            surface,
            renderer: Renderer::new(RENDERER_WORKER_THREADS),
            frame_wanted: false,
            wake_at: None,
            services_to_answer: Vec::new(),
            close_requested: false,
            close_wanted: false,
            pointer_position: Point::default(),
            modifiers: Modifiers::NONE,
            kept_requests,
        };
        host.deliver(now, HostEventKind::Started(state));
        host
    }

    /// The app, to read.
    pub const fn app(&self) -> &A {
        &self.app
    }

    /// The state last sent to the app.
    pub const fn state(&self) -> HostState {
        self.state
    }

    /// Whether the app asked for a frame since the last one was drawn.
    pub const fn wants_frame(&self) -> bool {
        self.frame_wanted
    }

    /// Draws the app's frame for the screen refresh at `now`, into an image as large as the surface.
    pub fn draw_frame(&mut self, now: HostTime) -> Image {
        let frame = self.frame(now);
        self.render(&frame)
    }

    /// Asks the app for its frame for the screen refresh at `now`, the first half of [`Self::draw_frame`].
    pub fn frame(&mut self, now: HostTime) -> Frame {
        self.frame_wanted = false;
        let frame = self.app.draw_frame(FrameRequest { time: now });
        self.take_app_requests();
        frame
    }

    /// Draws a frame into an image as large as the surface, the second half of [`Self::draw_frame`].
    ///
    /// A frame drawn for an earlier size is drawn as it is, clipped or with nothing beyond it, and never stretched.
    pub fn render(&mut self, frame: &Frame) -> Image {
        self.renderer.draw_at_scale(
            &frame.display_list,
            frame.scale,
            ImageSize {
                width: device_pixels(self.surface.width),
                height: device_pixels(self.surface.height),
            },
        )
    }

    /// Whether the app asked to close the window after the person asked to close it.
    pub const fn wants_close(&self) -> bool {
        self.close_wanted
    }

    /// The earliest time the app asked to be woken at, if it is waiting for one.
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.wake_at
    }

    /// Wakes the app if the time it asked to be woken at has come by `now`.
    pub fn wake_if_due(&mut self, now: HostTime) {
        if self.wake_at.is_some_and(|wake_at| wake_at <= now) {
            self.wake_at = None;
            self.deliver(now, HostEventKind::Wake);
        }
    }

    /// Every request the app made since the last call, in order, when the host was started with
    /// [`Self::keeping_requests`]; none otherwise.
    pub fn take_kept_requests(&mut self) -> Vec<HostRequest> {
        self.kept_requests
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// The surface the app area is made from.
    pub const fn surface(&self) -> SurfaceSize {
        self.surface
    }

    /// Tells the app of a new surface, if its size or scale changed, and gives what the app answered; `Ignored`
    /// when nothing changed.
    pub fn resize(&mut self, surface: SurfaceSize, now: HostTime) -> EventOutcome {
        if surface == self.surface {
            return EventOutcome::Ignored;
        }
        self.surface = surface;
        self.state.area = app_area(surface);
        self.deliver(now, HostEventKind::StateChanged(self.state))
    }

    /// Tells the app the platform's appearance changed, if it did.
    pub fn set_appearance(&mut self, appearance: Appearance, now: HostTime) {
        if appearance == self.state.preferences.appearance {
            return;
        }
        self.state.preferences = fallback_preferences(appearance);
        self.deliver(now, HostEventKind::StateChanged(self.state));
    }

    /// Notes where the pointer is, in device pixels from the surface's top left corner, for the scrolling input
    /// that follows.
    pub fn move_pointer(&mut self, x: f64, y: f64) {
        let scale_factor = self.surface.scale_factor;
        self.pointer_position = Point::new(
            pixels_from_f64(x / scale_factor),
            pixels_from_f64(y / scale_factor),
        );
    }

    /// Notes which modifier keys are held, for the scrolling input that follows.
    pub const fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    /// Passes the app a turn of a wheel or a movement of fingers on a touchpad, as scrolling input at the pointer,
    /// and gives what the app answered.
    pub fn turn_wheel(
        &mut self,
        delta: WheelDelta,
        phase: ScrollPhase,
        now: HostTime,
    ) -> EventOutcome {
        let delta = match delta {
            WheelDelta::Lines { x, y } => ScrollDelta::Lines(Vector::new(-x, -y)),
            WheelDelta::DevicePixels { x, y } => {
                let scale_factor = self.surface.scale_factor;
                ScrollDelta::Pixels(Vector::new(
                    pixels_from_f64(-x / scale_factor),
                    pixels_from_f64(-y / scale_factor),
                ))
            }
        };
        let scroll = ScrollEvent {
            delta,
            phase,
            position: self.pointer_position,
            modifiers: self.modifiers,
        };
        self.deliver(now, HostEventKind::Scroll(scroll))
    }

    /// Tells the app the window was hidden from view, such as by minimising it, or shown again.
    pub fn set_occluded(&mut self, occluded: bool, now: HostTime) {
        let lifecycle = if occluded {
            Lifecycle::Background
        } else {
            Lifecycle::Foreground
        };
        self.deliver(now, HostEventKind::Lifecycle(lifecycle));
    }

    /// Tells the app the person asked to close the window. The window closes once [`Self::wants_close`] says so.
    pub fn request_close(&mut self, now: HostTime) {
        self.close_requested = true;
        self.deliver(now, HostEventKind::Lifecycle(Lifecycle::CloseRequested));
    }

    /// Ends a turn of the event loop, once every event the platform delivered together has been passed in: answers
    /// each host service the app asked for during the turn. None is offered yet, so each is unavailable.
    pub fn end_turn(&mut self, now: HostTime) {
        for id in std::mem::take(&mut self.services_to_answer) {
            let result = ServiceResult::Failed(ServiceFailure::Unavailable);
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }

    /// Tells the app the window gained or lost the keyboard's focus.
    pub fn set_focus(&mut self, focused: bool, now: HostTime) {
        self.deliver(now, HostEventKind::WindowFocus(focused));
    }

    fn deliver(&mut self, now: HostTime, kind: HostEventKind) -> EventOutcome {
        let outcome = self.app.handle_event(HostEvent { time: now, kind });
        self.take_app_requests();
        outcome
    }

    fn take_app_requests(&mut self) {
        let mut requests = Vec::new();
        self.app.drain_requests(&mut requests);
        if let Some(kept) = self.kept_requests.as_mut() {
            kept.extend(requests.iter().cloned());
        }
        for request in requests {
            match request {
                HostRequest::Frame => self.frame_wanted = true,
                HostRequest::WakeAt(time) => self.wake_at = Some(time),
                HostRequest::Service { id, .. } => self.services_to_answer.push(id),
                HostRequest::Close => self.close_wanted = self.close_requested,
                HostRequest::PointerShape(_)
                | HostRequest::TextInput(_)
                | HostRequest::SetScroller { .. } => {}
            }
        }
    }
}

fn app_area(surface: SurfaceSize) -> AppArea {
    let scale_factor = surface.scale_factor;
    AppArea {
        size: Size::new(
            pixels_from_f64(f64::from(surface.width) / scale_factor),
            pixels_from_f64(f64::from(surface.height) / scale_factor),
        ),
        scale: Scale(pixels_from_f64(scale_factor)),
        covered: Insets::ZERO,
        keyboard: None,
    }
}
