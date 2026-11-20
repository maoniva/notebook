use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use drawing_vello::Image;
use geometry::{Scale, Size, pixels_from_f64, whole_pixels_covering};
use host_contract::{
    App, Appearance, EventOutcome, HostRequest, HostState, HostTime, Key, Lifecycle, Modifiers,
    PointerButton, ScrollPhase, WindowPlace,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

use super::event_loop::{cursor_icon, log_frame_sizes, surface_size, window_attributes};
use super::presenting::Presenter;
use super::window_host::{
    InputMethodEvent, KeyPress, SurfaceSize, WheelDelta, WindowHost, winit_sends,
};
use super::winit_input_method::tell_input_method;
use super::{DesktopError, linux};
use crate::frame_log::FrameLog;

mod placing;
mod scroller;
mod services;

const PLATFORM_WAIT_LIMIT: Duration = Duration::from_secs(10);
const PLATFORM_TURN: Duration = Duration::from_millis(5);
const WAKES_AT_ONE_TIME_LIMIT: usize = 100;

/// How [`DrivenWindow::open`] opens its window.
pub struct DrivenWindowOptions {
    /// The window's title.
    pub title: String,
    /// The size of the window's inside when it opens, in pixels.
    pub surface_size: Size,
    /// The appearance the app is told the platform has, in place of the window's theme.
    pub appearance: Appearance,
    /// The scale the caller would have the frames drawn at, or `None` for the screen's. The Linux host draws at its
    /// screen's scale, which it reports, so a frame at another scale cannot be compared with a stored image.
    pub scale: Option<Scale>,
    /// Where the frame log goes: a line when the window opens and for each frame presented, with the lines the
    /// caller writes with [`DrivenWindow::write_to_frame_log`] between them.
    pub frame_log: Box<dyn Write>,
}

impl std::fmt::Debug for DrivenWindowOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DrivenWindowOptions")
            .field("title", &self.title)
            .field("surface_size", &self.surface_size)
            .finish_non_exhaustive()
    }
}

/// One real window whose event loop, clock and input come from the caller, for running a script against the real
/// program (`docs/design/driving-a-host.md`).
///
/// The window is opened, drawn to and presented to as [`super::run`] does, and its input goes to the same
/// [`WindowHost`] the platform's events reach. The platform's own input, resizes, focus, occlusion, appearance and
/// redraws are dropped, each with a line in the frame log, so that only the caller changes what the app sees.
/// Nothing is posted to the system and nothing is read back from the screen: each image comes from the frame the
/// host presented.
pub struct DrivenWindow<A: App> {
    event_loop: EventLoop,
    parts: DrivenParts<A>,
}

struct DrivenParts<A: App> {
    window: Arc<dyn Window>,
    presenter: Presenter,
    host: WindowHost<A>,
    time: HostTime,
    frame_log: FrameLog,
    last_image: Option<Image>,
    window_place_at_open: Option<WindowPlace>,
    appearance: Appearance,
}

impl<A: App> std::fmt::Debug for DrivenWindow<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DrivenWindow")
            .field("time", &self.parts.time)
            .field("state", &self.parts.host.state())
            .finish_non_exhaustive()
    }
}

impl<A: App> DrivenWindow<A> {
    /// Opens the window and starts `app` in it at host time zero, once the window and its drawing surface exist.
    ///
    /// # Errors
    ///
    /// Returns an error when the window system cannot be reached, or the window or its drawing surface cannot be
    /// made.
    pub fn open(mut app: A, options: DrivenWindowOptions) -> Result<Self, DesktopError> {
        let program_started = Instant::now();
        let mut event_loop = linux::event_loop().map_err(DesktopError::from_platform)?;
        let window_place_at_open = app.window_place_at_open();
        let attributes = window_attributes(
            WindowAttributes::default().with_title(options.title),
            options.surface_size,
            window_place_at_open,
        );
        let mut opening = Opening {
            attributes: Some(attributes),
            opened: None,
        };
        let deadline = Instant::now() + PLATFORM_WAIT_LIMIT;
        let (window, presenter) = loop {
            if let Some(opened) = opening.opened.take() {
                break opened?;
            }
            if Instant::now() > deadline {
                return Err(DesktopError::from_platform(
                    "the platform never let the window be made",
                ));
            }
            pump(&mut event_loop, &mut opening)?;
        };
        let frame_log = FrameLog::writing_to(program_started, options.frame_log);
        frame_log.window_opened();
        let time = HostTime(Duration::ZERO);
        let mut host = WindowHost::keeping_requests(app, surface_size(&*window), time);
        host.set_appearance(options.appearance, time);
        Self::note_opened_place(&mut host, window_place_at_open);
        Ok(Self {
            event_loop,
            parts: DrivenParts {
                window,
                presenter,
                host,
                time,
                frame_log,
                last_image: None,
                window_place_at_open,
                appearance: options.appearance,
            },
        })
    }

    /// The app, to read.
    pub const fn app(&self) -> &A {
        self.parts.host.app()
    }

    /// The state last sent to the app.
    pub const fn state(&self) -> HostState {
        self.parts.host.state()
    }

    /// The time on the host's clock, which moves only with [`Self::advance_time`].
    pub const fn time(&self) -> HostTime {
        self.parts.time
    }

    /// Writes `line` to the frame log, between the lines of the frames.
    pub fn write_to_frame_log(&self, line: &str) {
        self.parts.frame_log.write_line(line);
    }

    /// The screen refreshes: when the app asked for a frame, asks the platform to redraw the window, turns the event
    /// loop until the platform asks for the window's content, and presents the frame. Gives the image presented, or
    /// `None` when the app asked for no frame.
    ///
    /// # Errors
    ///
    /// Returns an error when the platform never asks for the window's content, or the frame cannot be presented.
    pub fn refresh(&mut self) -> Result<Option<&Image>, DesktopError> {
        if !self.parts.host.wants_frame() {
            return Ok(None);
        }
        self.redraw().map(Some)
    }

    /// Presents a frame whether or not the app asked for one, as when the platform needs the window's content again,
    /// and gives the image presented.
    ///
    /// # Errors
    ///
    /// Returns an error when the platform never asks for the window's content, or the frame cannot be presented.
    pub fn force_frame(&mut self) -> Result<&Image, DesktopError> {
        self.redraw()
    }

    /// The image of the last frame presented, if any.
    pub const fn last_image(&self) -> Option<&Image> {
        self.parts.last_image.as_ref()
    }

    /// Turns the event loop for about `duration`, dropping what the platform delivers.
    ///
    /// # Errors
    ///
    /// Returns an error when the event loop stops.
    pub fn turn_event_loop(&mut self, duration: Duration) -> Result<(), DesktopError> {
        let until = Instant::now() + duration;
        let mut turning = Turning::dropping(&mut self.parts);
        while Instant::now() < until {
            pump(&mut self.event_loop, &mut turning)?;
        }
        Ok(())
    }

    /// Moves the clock on by `duration`, waking the app at each time it asked for on the way, the last one included.
    ///
    /// # Panics
    ///
    /// Panics if the app asks to be woken at one time again and again, which would never let the clock move.
    pub fn advance_time(&mut self, duration: Duration) {
        let target = HostTime(self.parts.time.0 + duration);
        let mut wakes_at_one_time = 0;
        while let Some(wake_at) = self
            .parts
            .host
            .wake_at()
            .filter(|wake_at| *wake_at <= target)
        {
            if wake_at > self.parts.time {
                self.parts.time = wake_at;
                wakes_at_one_time = 0;
            }
            wakes_at_one_time += 1;
            assert!(
                wakes_at_one_time <= WAKES_AT_ONE_TIME_LIMIT,
                "the app asked to be woken at {:?} more than {WAKES_AT_ONE_TIME_LIMIT} times",
                self.parts.time
            );
            self.parts.host.wake_if_due(self.parts.time);
        }
        self.parts.time = target;
        self.end_turn();
    }

    /// Moves the pointer to `x` and `y` device pixels from the surface's top left corner, as the platform reports a
    /// pointer moving, and gives what the app answered.
    pub fn move_pointer(&mut self, x: f64, y: f64) -> EventOutcome {
        let outcome = self.parts.host.move_pointer(x, y, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Presses a mouse button at the pointer, as the platform reports it, and gives what the app answered.
    pub fn press_button(&mut self, button: PointerButton) -> EventOutcome {
        let outcome = self.parts.host.press_button(button, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Releases a mouse button at the pointer, as the platform reports it, and gives what the app answered.
    pub fn release_button(&mut self, button: PointerButton) -> EventOutcome {
        let outcome = self.parts.host.release_button(button, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Gives the window the keyboard's focus or takes it away, as the platform reports it, and gives what the app
    /// answered.
    pub fn set_focus(&mut self, focused: bool) -> EventOutcome {
        let outcome = self.parts.host.set_focus(focused, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Starts `app` in the same window in place of the app running there, as a program launched again would, at
    /// the host's time now. The app that ran is dropped.
    pub fn launch_again(&mut self, mut app: A) {
        self.parts.window_place_at_open = app.window_place_at_open();
        let mut host =
            WindowHost::keeping_requests(app, surface_size(&*self.parts.window), self.parts.time);
        host.set_appearance(self.parts.appearance, self.parts.time);
        Self::note_opened_place(&mut host, self.parts.window_place_at_open);
        self.parts.host = host;
        self.end_turn();
    }

    /// Presses `key`, which types `text` if it types, as the platform reports it, and gives what the app answered.
    pub fn press_key(&mut self, key: Key, text: Option<String>) -> EventOutcome {
        let press = KeyPress {
            key,
            text,
            repeat: false,
        };
        let outcome = self.parts.host.press_key(press, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Commits `text` from an input method, as the platform reports it.
    pub fn commit_text(&mut self, text: &str) {
        self.parts.host.commit_text(text);
        self.end_turn();
    }

    /// Passes on what an input method sent, as the platform reports it.
    ///
    /// # Errors
    ///
    /// Returns an error for a call of `AppKit`'s that winit has none for, such as composing text in clauses.
    pub fn pass_input_method_event(&mut self, event: InputMethodEvent) -> Result<(), DesktopError> {
        if !winit_sends(&event) {
            return Err(DesktopError::from_platform(format!(
                "winit has no input method event for {event:?}"
            )));
        }
        self.parts.host.pass_input_method_event(event);
        self.end_turn();
        Ok(())
    }

    /// Tells the app the window was hidden or shown again, or that the person asked to close it, as the platform
    /// reports it. The window stays open after a close request, so a script can launch the app again in it.
    pub fn send_lifecycle(&mut self, lifecycle: Lifecycle) {
        match lifecycle {
            Lifecycle::Background => self.parts.host.set_occluded(true, self.parts.time),
            Lifecycle::Foreground => self.parts.host.set_occluded(false, self.parts.time),
            Lifecycle::CloseRequested => self.parts.host.request_close(self.parts.time),
        }
        self.end_turn();
    }

    /// Releases `key`, as the platform reports it, and gives what the app answered.
    pub fn release_key(&mut self, key: Key) -> EventOutcome {
        let outcome = self.parts.host.release_key(key, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Holds the modifier keys `modifiers`, as the platform reports them changing.
    pub const fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.parts.host.set_modifiers(modifiers);
    }

    /// Turns a wheel or moves fingers on a touchpad by `delta`, in the platform's units, at the pointer, and gives
    /// what the app answered.
    pub fn turn_wheel(&mut self, delta: WheelDelta, phase: ScrollPhase) -> EventOutcome {
        let outcome = self.parts.host.turn_wheel(delta, phase, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Asks the platform for a window whose inside is `size` pixels, and tells the app of the new surface as the
    /// platform's report of it would. Gives what the app answered.
    pub fn resize(&mut self, size: Size) -> EventOutcome {
        let scale_factor = self.parts.host.surface().scale_factor;
        let device_scale = pixels_from_f64(scale_factor);
        let _ = self.parts.window.request_surface_size(
            LogicalSize::new(f64::from(size.width), f64::from(size.height)).into(),
        );
        let surface = SurfaceSize {
            width: whole_pixels_covering(size.width * device_scale),
            height: whole_pixels_covering(size.height * device_scale),
            scale_factor,
        };
        let outcome = self.parts.host.resize(surface, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Every request the app made since the last call, in order.
    pub fn take_requests(&mut self) -> Vec<HostRequest> {
        self.parts.host.take_kept_requests()
    }

    fn end_turn(&mut self) {
        self.parts.host.end_turn(self.parts.time);
        if let Some(shape) = self.parts.host.take_pointer_shape() {
            self.parts.window.set_cursor(cursor_icon(shape).into());
        }
        for request in self.parts.host.take_input_method_requests() {
            tell_input_method(&*self.parts.window, request, Some(&self.parts.frame_log));
        }
    }

    fn redraw(&mut self) -> Result<&Image, DesktopError> {
        self.parts.window.request_redraw();
        let deadline = Instant::now() + PLATFORM_WAIT_LIMIT;
        {
            let mut turning = Turning::redrawing(&mut self.parts);
            while !turning.presented {
                if let Some(error) = turning.error.take() {
                    return Err(error);
                }
                if Instant::now() > deadline {
                    return Err(DesktopError::from_platform(
                        "the platform never asked for the window's content after a redraw was asked for",
                    ));
                }
                pump(&mut self.event_loop, &mut turning)?;
            }
        }
        self.parts
            .last_image
            .as_ref()
            .ok_or_else(|| DesktopError::from_platform("no image was presented"))
    }
}

impl<A: App> DrivenParts<A> {
    fn present(&mut self) -> Result<(), DesktopError> {
        let frame_started = Instant::now();
        let frame = self.host.frame(self.time);
        let frame_drawn = Instant::now();
        let image = self.host.render(&frame);
        let image_drawn = Instant::now();
        self.presenter.present(&*self.window, &image)?;
        self.frame_log
            .frame_presented(frame_started, frame_drawn, image_drawn);
        log_frame_sizes(&self.frame_log, &frame, &image, &*self.window);
        self.last_image = Some(image);
        Ok(())
    }
}

fn pump(
    event_loop: &mut EventLoop,
    handler: &mut impl ApplicationHandler,
) -> Result<(), DesktopError> {
    match event_loop.pump_app_events(Some(PLATFORM_TURN), handler) {
        PumpStatus::Continue => Ok(()),
        PumpStatus::Exit(code) => Err(DesktopError::from_platform(format!(
            "the event loop stopped with {code}"
        ))),
    }
}

type OpenedWindow = (Arc<dyn Window>, Presenter);

struct Opening {
    attributes: Option<WindowAttributes>,
    opened: Option<Result<OpenedWindow, DesktopError>>,
}

impl ApplicationHandler for Opening {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(attributes) = self.attributes.take() else {
            return;
        };
        let opened = event_loop
            .create_window(attributes)
            .map_err(DesktopError::from_platform)
            .and_then(|window| {
                let window: Arc<dyn Window> = Arc::from(window);
                Presenter::new(event_loop, Arc::clone(&window)).map(|presenter| (window, presenter))
            });
        self.opened = Some(opened);
    }

    fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

struct Turning<'a, A: App> {
    parts: &'a mut DrivenParts<A>,
    redraw_wanted: bool,
    presented: bool,
    error: Option<DesktopError>,
}

impl<'a, A: App> Turning<'a, A> {
    const fn dropping(parts: &'a mut DrivenParts<A>) -> Self {
        Self {
            parts,
            redraw_wanted: false,
            presented: false,
            error: None,
        }
    }

    const fn redrawing(parts: &'a mut DrivenParts<A>) -> Self {
        Self {
            parts,
            redraw_wanted: true,
            presented: false,
            error: None,
        }
    }
}

impl<A: App> ApplicationHandler for Turning<'_, A> {
    fn can_create_surfaces(&mut self, _: &dyn ActiveEventLoop) {}

    fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) && self.redraw_wanted {
            self.redraw_wanted = false;
            match self.parts.present() {
                Ok(()) => self.presented = true,
                Err(error) => self.error = Some(error),
            }
            return;
        }
        if let Some(kind) = dropped_event_kind(&event) {
            self.parts
                .frame_log
                .write_line(&format!("platform event dropped: {kind}"));
        }
    }
}

const fn dropped_event_kind(event: &WindowEvent) -> Option<&'static str> {
    Some(match event {
        WindowEvent::RedrawRequested => "a redraw the platform asked for",
        WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } => "a resize",
        WindowEvent::CloseRequested => "a request to close the window",
        WindowEvent::Focused(_) => "a change of focus",
        WindowEvent::Occluded(_) => "a change of occlusion",
        WindowEvent::ThemeChanged(_) => "a change of appearance",
        WindowEvent::MouseWheel { .. } => "a turn of the wheel",
        WindowEvent::PointerButton { .. } => "a pointer button",
        WindowEvent::KeyboardInput { .. } => "a key",
        _ => return None,
    })
}
