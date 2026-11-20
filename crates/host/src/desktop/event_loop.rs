use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use drawing::FrameSize;
use geometry::{Size, device_pixels_covering};
use host_contract::{
    App, Appearance, Frame, HostTime, Key, ModifierKey, Modifiers, NamedKey, PointerButton,
    PointerShape, ScreenPosition, ScrollPhase, WindowPlace,
};
use winit::application::ApplicationHandler;
use winit::cursor::CursorIcon;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{
    ButtonSource, ElementState, MouseButton, MouseScrollDelta, ScrollSource, StartCause,
    TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{ModifiersState, NamedKey as WinitNamedKey};
use winit::window::{Theme, Window, WindowAttributes, WindowId};

use super::window_drawing::{WindowDrawing, WindowDrawingPreparation};
use super::window_host::{KeyPress, SurfaceSize, WheelDelta, WindowHost};
use super::window_placing::WindowReport;
use super::winit_input_method::{input_method_event, tell_input_method};
use super::x11_clipboard::X11Clipboard;
use super::{DesktopError, WindowOptions};
use crate::frame_log::FrameLog;

const PIPELINES_FOLDER: &str = "graphics-card-pipelines";

/// Opens one window and runs `app` in it until the app closes it.
///
/// The graphics card is made ready on a thread of its own while the window opens, and the app is started once the
/// window and its drawing surface exist. Its frames are drawn on the graphics card, or with the software driver where
/// the graphics card cannot present to the window, and presented at the screen refresh that follows each request for
/// one, and at no other time unless the platform needs the window's content again. Clipboard requests are answered from
/// the X11 clipboard when the X server named by `DISPLAY` can be reached, and as unavailable when it cannot.
///
/// # Errors
///
/// Returns an error when the window system cannot be reached, or the window or its drawing surface cannot be made
/// or presented to.
pub fn run<A: App + 'static>(app: A, options: WindowOptions) -> Result<(), DesktopError> {
    let app_made = Instant::now();
    let preparation = WindowDrawingPreparation::start(
        options
            .cache_folder
            .as_ref()
            .map(|folder| folder.join(PIPELINES_FOLDER)),
    );
    let event_loop = EventLoop::new().map_err(DesktopError::from_platform)?;
    let started = Instant::now();
    let frame_log = options.frame_log.map(FrameLog::new);
    if let Some(frame_log) = &frame_log {
        frame_log.program_started();
        frame_log.app_made(app_made);
        frame_log.event_loop_made(started);
    }
    let error = Rc::new(RefCell::new(None));
    let desktop = DesktopLoop {
        started,
        options,
        waiting_app: Some(app),
        preparation: Some(preparation),
        open_window: None,
        error: Rc::clone(&error),
        frame_log,
    };
    event_loop
        .run_app(desktop)
        .map_err(DesktopError::from_platform)?;
    error.take().map_or(Ok(()), Err)
}

struct DesktopLoop<A: App> {
    started: Instant,
    options: WindowOptions,
    waiting_app: Option<A>,
    preparation: Option<WindowDrawingPreparation>,
    open_window: Option<OpenWindow<A>>,
    error: Rc<RefCell<Option<DesktopError>>>,
    frame_log: Option<FrameLog>,
}

struct OpenWindow<A: App> {
    window: Arc<dyn Window>,
    drawing: WindowDrawing,
    host: WindowHost<A>,
}

impl<A: App> DesktopLoop<A> {
    fn now(&self) -> HostTime {
        HostTime(self.started.elapsed())
    }

    fn open(&mut self, event_loop: &dyn ActiveEventLoop) -> Result<(), DesktopError> {
        let (Some(mut app), Some(preparation)) = (self.waiting_app.take(), self.preparation.take())
        else {
            return Ok(());
        };
        let place_at_open = app.window_place_at_open();
        let attributes = window_attributes(
            WindowAttributes::default().with_title(self.options.title.clone()),
            self.options.surface_size,
            place_at_open,
        );
        let window: Arc<dyn Window> = Arc::from(
            event_loop
                .create_window(attributes)
                .map_err(DesktopError::from_platform)?,
        );
        if let Some(frame_log) = &self.frame_log {
            frame_log.window_opened();
        }
        let mut host = WindowHost::new(app, surface_size(&*window), self.now());
        let drawing = WindowDrawing::new(
            preparation,
            &window,
            host.frame_size(),
            self.frame_log.as_ref(),
        )?;
        let proxy = event_loop.create_proxy();
        host.signal_thread_wakes_with(move || proxy.wake_up());
        if let Some(clipboard) = X11Clipboard::connect() {
            host.use_clipboard(Box::new(clipboard));
        }
        host.set_appearance(appearance(window.theme()), self.now());
        if let Some(place) = place_at_open {
            host.opened_at(place);
        }
        host.report_window(window_report(&*window), self.now());
        self.open_window = Some(OpenWindow {
            window,
            drawing,
            host,
        });
        Ok(())
    }

    fn pass_window_event(&mut self, event: &WindowEvent) {
        let now = self.now();
        let Some(open) = self.open_window.as_mut() else {
            return;
        };
        if pass_window_change(open, event, now) {
            return;
        }
        let host = &mut open.host;
        match *event {
            WindowEvent::Focused(focused) => {
                host.set_focus(focused, now);
            }
            WindowEvent::ThemeChanged(theme) => host.set_appearance(appearance(Some(theme)), now),
            WindowEvent::PointerMoved { position, .. } => {
                host.move_pointer(position.x, position.y, now);
            }
            WindowEvent::PointerButton {
                state,
                position,
                button: ButtonSource::Mouse(button),
                ..
            } => {
                if let Some(button) = pointer_button(button) {
                    host.move_pointer(position.x, position.y, now);
                    match state {
                        ElementState::Pressed => host.press_button(button, now),
                        ElementState::Released => host.release_button(button, now),
                    };
                }
            }
            WindowEvent::KeyboardInput {
                ref event,
                is_synthetic: false,
                ..
            } => pass_key(host, event, now),
            WindowEvent::ModifiersChanged(ref modifiers) => {
                host.set_modifiers(modifiers_of(modifiers.state()));
            }
            WindowEvent::MouseWheel {
                delta,
                phase,
                source,
                ..
            } => {
                if let Some(delta) = wheel_delta(delta) {
                    host.turn_wheel(delta, scroll_phase(source, phase), now);
                }
            }
            WindowEvent::Ime(ref ime) => host.pass_input_method_event(input_method_event(ime), now),
            WindowEvent::RedrawRequested => present_frame(open, self.frame_log.as_mut(), now),
            _ => {}
        }
    }

    fn after_events(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(open) = self.open_window.as_mut() else {
            return;
        };
        if let Some(shape) = open.host.take_pointer_shape() {
            open.window.set_cursor(cursor_icon(shape).into());
        }
        for request in open.host.take_input_method_requests() {
            tell_input_method(&*open.window, request, self.frame_log.as_ref());
        }
        if open.host.wants_close() {
            event_loop.exit();
            return;
        }
        if open.host.wants_frame() {
            open.window.request_redraw();
        }
        event_loop.set_control_flow(
            open.host
                .wake_at()
                .and_then(|wake_at| self.started.checked_add(wake_at.0))
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        );
    }

    fn stop(&self, event_loop: &dyn ActiveEventLoop, error: DesktopError) {
        self.error.replace(Some(error));
        event_loop.exit();
    }
}

impl<A: App> ApplicationHandler for DesktopLoop<A> {
    fn new_events(&mut self, _event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        let now = self.now();
        if let (StartCause::ResumeTimeReached { .. }, Some(open)) =
            (cause, self.open_window.as_mut())
        {
            open.host.wake_if_due(now);
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        let now = self.now();
        if let Some(open) = self.open_window.as_mut() {
            open.host.pass_thread_wakes(now);
        }
        self.after_events(event_loop);
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Err(error) = self.open(event_loop) {
            self.stop(event_loop, error);
            return;
        }
        self.after_events(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _window: WindowId,
        event: WindowEvent,
    ) {
        let arrived = Instant::now();
        self.pass_window_event(&event);
        self.after_events(event_loop);
        if let (Some(frame_log), true) = (&self.frame_log, is_key_press(&event)) {
            frame_log.key_pressed(arrived, Instant::now());
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        let now = self.now();
        if let Some(open) = self.open_window.as_mut() {
            open.host.end_turn(now);
        }
        self.after_events(event_loop);
    }
}

fn pass_window_change<A: App>(
    open: &mut OpenWindow<A>,
    event: &WindowEvent,
    now: HostTime,
) -> bool {
    let host = &mut open.host;
    let window = &*open.window;
    match *event {
        WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            host.resize(surface_size(window), now);
            host.report_window(window_report(window), now);
        }
        WindowEvent::Moved(_) => host.report_window(window_report(window), now),
        WindowEvent::CloseRequested => {
            host.report_window(window_report(window), now);
            host.request_close(now);
        }
        WindowEvent::Occluded(occluded) => {
            host.report_window(window_report(window), now);
            host.set_occluded(occluded, now);
        }
        _ => return false,
    }
    true
}

pub(super) fn window_attributes(
    attributes: WindowAttributes,
    default_size: Size,
    place: Option<WindowPlace>,
) -> WindowAttributes {
    let size = place.map_or(default_size, |place| place.size);
    let attributes = attributes
        .with_surface_size(LogicalSize::new(
            f64::from(size.width),
            f64::from(size.height),
        ))
        .with_maximized(place.is_some_and(|place| place.maximised));
    match place.and_then(|place| place.position) {
        Some(position) => attributes.with_position(PhysicalPosition::new(position.x, position.y)),
        None => attributes,
    }
}

pub(super) fn window_report(window: &dyn Window) -> WindowReport {
    WindowReport {
        position: window.outer_position().ok().map(|position| ScreenPosition {
            x: position.x,
            y: position.y,
        }),
        maximised: window.is_maximized(),
    }
}

pub(super) fn log_frame_sizes(
    frame_log: &FrameLog,
    frame: &Frame,
    presented: FrameSize,
    window: &dyn Window,
) {
    let device_scale = frame.scale.0;
    let drawn_for = (
        device_pixels_covering(frame.size.width, device_scale),
        device_pixels_covering(frame.size.height, device_scale),
    );
    let window_size = window.surface_size();
    frame_log.frame_sizes(
        drawn_for,
        (u32::from(presented.width), u32::from(presented.height)),
        (window_size.width, window_size.height),
    );
}

pub(super) fn surface_size(window: &dyn Window) -> SurfaceSize {
    let size = window.surface_size();
    SurfaceSize {
        width: size.width,
        height: size.height,
        scale_factor: window.scale_factor(),
    }
}

pub(super) const fn appearance(theme: Option<Theme>) -> Appearance {
    match theme {
        Some(Theme::Dark) => Appearance::Dark,
        Some(Theme::Light) | None => Appearance::Light,
    }
}

fn modifiers_of(state: ModifiersState) -> Modifiers {
    [
        (state.shift_key(), ModifierKey::Shift),
        (state.control_key(), ModifierKey::Control),
        (state.alt_key(), ModifierKey::Alt),
        (state.meta_key(), ModifierKey::Command),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(Modifiers::NONE, |modifiers, (_, key)| modifiers.with(key))
}

fn present_frame<A: App>(
    open: &mut OpenWindow<A>,
    frame_log: Option<&mut FrameLog>,
    now: HostTime,
) {
    let frame_started = Instant::now();
    let frame = open.host.frame(now);
    let frame_drawn = Instant::now();
    let presented = open.drawing.draw(&frame, open.host.frame_size());
    if presented.is_err() {
        open.window.request_redraw();
    }
    if let Some(frame_log) = frame_log {
        match presented {
            Ok(()) => {
                frame_log.frame_presented(frame_started, frame_drawn);
                log_frame_sizes(frame_log, &frame, open.drawing.size(), &*open.window);
            }
            Err(not_presented) => {
                frame_log.happening("frame not presented", &not_presented.reason());
            }
        }
    }
}

const fn is_key_press(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput {
            event: winit::event::KeyEvent {
                state: ElementState::Pressed,
                ..
            },
            is_synthetic: false,
            ..
        }
    )
}

fn pass_key<A: App>(host: &mut WindowHost<A>, event: &winit::event::KeyEvent, now: HostTime) {
    let key = key_of(&event.logical_key);
    match event.state {
        ElementState::Pressed => host.press_key(
            KeyPress {
                key,
                text: event.text.as_ref().map(ToString::to_string),
                repeat: event.repeat,
            },
            now,
        ),
        ElementState::Released => host.release_key(key, now),
    };
}

fn key_of(key: &winit::keyboard::Key) -> Key {
    match key {
        winit::keyboard::Key::Character(text) => Key::Character(text.to_string()),
        winit::keyboard::Key::Named(named) => Key::Named(named_key(*named)),
        _ => Key::Named(NamedKey::Unidentified),
    }
}

const fn named_key(key: WinitNamedKey) -> NamedKey {
    match key {
        WinitNamedKey::Enter => NamedKey::Enter,
        WinitNamedKey::Tab => NamedKey::Tab,
        WinitNamedKey::Backspace => NamedKey::Backspace,
        WinitNamedKey::Delete => NamedKey::Delete,
        WinitNamedKey::Escape => NamedKey::Escape,
        WinitNamedKey::ArrowLeft => NamedKey::ArrowLeft,
        WinitNamedKey::ArrowRight => NamedKey::ArrowRight,
        WinitNamedKey::ArrowUp => NamedKey::ArrowUp,
        WinitNamedKey::ArrowDown => NamedKey::ArrowDown,
        WinitNamedKey::Home => NamedKey::Home,
        WinitNamedKey::End => NamedKey::End,
        WinitNamedKey::PageUp => NamedKey::PageUp,
        WinitNamedKey::PageDown => NamedKey::PageDown,
        _ => NamedKey::Unidentified,
    }
}

const fn pointer_button(button: MouseButton) -> Option<PointerButton> {
    Some(match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        _ => return None,
    })
}

pub(super) const fn cursor_icon(shape: PointerShape) -> CursorIcon {
    match shape {
        PointerShape::Arrow => CursorIcon::Default,
        PointerShape::Text => CursorIcon::Text,
        PointerShape::Hand => CursorIcon::Pointer,
        PointerShape::Grab => CursorIcon::Grab,
        PointerShape::Grabbing => CursorIcon::Grabbing,
    }
}

const fn wheel_delta(delta: MouseScrollDelta) -> Option<WheelDelta> {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => Some(WheelDelta::Lines { x, y }),
        MouseScrollDelta::PixelDelta(position) => Some(WheelDelta::DevicePixels {
            x: position.x,
            y: position.y,
        }),
        _ => None,
    }
}

const fn scroll_phase(source: ScrollSource, phase: TouchPhase) -> ScrollPhase {
    match (source, phase) {
        (ScrollSource::Finger, TouchPhase::Started) => ScrollPhase::FingerStart,
        (ScrollSource::Finger, TouchPhase::Moved) => ScrollPhase::FingerMove,
        (ScrollSource::Finger, TouchPhase::Ended | TouchPhase::Cancelled) => ScrollPhase::FingerEnd,
        _ => ScrollPhase::Wheel,
    }
}
