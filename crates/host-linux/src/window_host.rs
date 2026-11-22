use std::collections::HashSet;
use std::sync::Arc;

use drawing::FrameSize;
use geometry::{
    Insets, Point, Scale, Size, Vector, pixels_from_device, pixels_from_f64, whole_pixels_u16,
};
use host_contract::{
    App, AppArea, Appearance, EventOutcome, Frame, FrameRequest, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, InputContentType, Key, KeyEvent, KeyState, Lifecycle,
    Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, PointerShape,
    RequestId, ScrollDelta, ScrollEvent, ScrollPhase, ServiceRequest, ServiceResult,
    TextInputRequest,
};

use super::linux;

mod input_method;
mod services;

use super::window_placing::WindowPlacing;
use host_shared::PlatformClipboard;
use host_shared::ThreadWakes;
pub use host_shared::WheelDelta;
use host_shared::fallback_preferences;
use input_method::InputMethodPushes;
pub use input_method::{
    InputMethodEvent, InputMethodRequest, InputMethodState, MOST_SURROUNDING_TEXT_BYTES,
    SurroundingText, surrounding_text, winit_sends,
};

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

/// A change to the window that the app asked for, in pixels, which the window makes at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowChange {
    /// The least size of the window's inside. A window under it is enlarged to it.
    LeastSize(Size),
    /// Widen the window's inside by `left` on its left and `right` on its right, keeping the rest where it is on the
    /// screen.
    Grow {
        /// How far the left edge moves out.
        left: f32,
        /// How far the right edge moves out.
        right: f32,
    },
}

/// A key going down, as the platform reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPress {
    /// Which key, as the keyboard layout names it.
    pub key: Key,
    /// What the key types, if it types.
    pub text: Option<String>,
    /// Whether this press is the platform's own key repeat.
    pub repeat: bool,
}

/// The host contract's rules for one window on the desktop, without the window.
///
/// The window's event loop tells it what the platform did, in the platform's units, and asks it whether to draw,
/// when to wake and whether to close. It passes each change to the app as a host event, takes the app's requests
/// after every call to the app, and asks the app for its frames, which the window draws at the surface's size.
#[derive(Debug)]
pub struct WindowHost<A: App> {
    app: A,
    state: HostState,
    surface: SurfaceSize,
    frame_wanted: bool,
    wake_at: Option<HostTime>,
    services_to_answer: Vec<(RequestId, ServiceRequest)>,
    clipboard: Option<Box<dyn PlatformClipboard>>,
    close_requested: bool,
    close_wanted: bool,
    pointer_position: Point,
    modifiers: Modifiers,
    pressed_keys: HashSet<Key>,
    pointer_shape_wanted: Option<PointerShape>,
    text_input: Option<InputContentType>,
    input_method: InputMethodPushes,
    kept_requests: Option<Vec<HostRequest>>,
    window_changes: Vec<WindowChange>,
    pub(crate) placing: WindowPlacing,
    thread_wakes: Arc<ThreadWakes>,
}

impl<A: App> WindowHost<A> {
    /// Starts `app` in a window whose surface is `surface`, sending it [`HostEventKind::Started`] at `now`.
    pub fn new(app: A, surface: SurfaceSize, now: HostTime) -> Self {
        Self::starting(app, surface, now, None)
    }

    /// Starts `app` as [`Self::new`] does, keeps every request it makes for [`Self::take_kept_requests`], and
    /// answers none of its host service requests, leaving each to [`Self::answer_service`].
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
            abilities: linux::ABILITIES,
            preferences: fallback_preferences(Appearance::Light),
        };
        let mut host = Self {
            app,
            state,
            surface,
            frame_wanted: false,
            wake_at: None,
            services_to_answer: Vec::new(),
            clipboard: None,
            close_requested: false,
            close_wanted: false,
            pointer_position: Point::default(),
            modifiers: Modifiers::NONE,
            pressed_keys: HashSet::new(),
            pointer_shape_wanted: None,
            text_input: None,
            input_method: InputMethodPushes::default(),
            kept_requests,
            window_changes: Vec::new(),
            placing: WindowPlacing::default(),
            thread_wakes: Arc::new(ThreadWakes::default()),
        };
        host.app.wake_from_threads_with(host.thread_wakes.waker());
        host.deliver(now, HostEventKind::Started(state));
        host
    }

    /// Calls `signal` each time a thread wakes the app from now on, so that the event loop can wake its main thread
    /// and call [`Self::pass_thread_wakes`]. A wake made during a call to the app is passed on when that call
    /// returns, signal or not.
    pub fn signal_thread_wakes_with(&self, signal: impl Fn() + Send + Sync + 'static) {
        self.thread_wakes.signal_with(signal);
    }

    /// Tells the app a thread woke it, if one did since the last time.
    pub fn pass_thread_wakes(&mut self, now: HostTime) {
        while self.thread_wakes.take() {
            self.app.handle_event(HostEvent {
                time: now,
                kind: HostEventKind::WokenByThread,
            });
            self.take_app_requests();
        }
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

    /// Asks the app for its frame for the screen refresh at `now`, which the window draws at [`Self::frame_size`].
    pub fn frame(&mut self, now: HostTime) -> Frame {
        self.frame_wanted = false;
        let frame = self.app.draw_frame(FrameRequest { time: now });
        self.take_app_requests();
        self.pass_thread_wakes(now);
        frame
    }

    /// The size a frame is drawn at: the surface's, in device pixels. A frame drawn for an earlier size is drawn
    /// as it is, clipped or with nothing beyond it, and never stretched.
    pub fn frame_size(&self) -> FrameSize {
        FrameSize {
            width: whole_pixels_u16(self.surface.width),
            height: whole_pixels_u16(self.surface.height),
        }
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

    pub(crate) fn follow_window_growth(&mut self, growth: host_contract::WindowGrowth, now: HostTime) {
        if growth == self.state.abilities.window_growth {
            return;
        }
        self.state.abilities.window_growth = growth;
        self.deliver(now, HostEventKind::StateChanged(self.state));
    }

    /// Passes the app the mouse moving to `x` and `y` device pixels from the surface's top left corner, and notes
    /// the place for the presses and scrolling input that follow.
    pub fn move_pointer(&mut self, x: f64, y: f64, now: HostTime) -> EventOutcome {
        let scale_factor = self.surface.scale_factor;
        self.pointer_position = Point::new(
            pixels_from_device(x, scale_factor),
            pixels_from_device(y, scale_factor),
        );
        self.pass_mouse(PointerPhase::Move, None, now)
    }

    /// Passes the app a mouse button going down at the pointer.
    pub fn press_button(&mut self, button: PointerButton, now: HostTime) -> EventOutcome {
        self.pass_mouse(PointerPhase::Down, Some(button), now)
    }

    /// Passes the app a mouse button going up at the pointer.
    pub fn release_button(&mut self, button: PointerButton, now: HostTime) -> EventOutcome {
        self.pass_mouse(PointerPhase::Up, Some(button), now)
    }

    /// The changes to the window the app asked for since the last call, in order, for the window to make.
    pub fn take_window_changes(&mut self) -> Vec<WindowChange> {
        std::mem::take(&mut self.window_changes)
    }

    /// The pointer shape the app asked for since the last call, for the window to show, or `None` when it asked for
    /// none.
    pub const fn take_pointer_shape(&mut self) -> Option<PointerShape> {
        self.pointer_shape_wanted.take()
    }

    fn pass_mouse(
        &mut self,
        phase: PointerPhase,
        button: Option<PointerButton>,
        now: HostTime,
    ) -> EventOutcome {
        let pointer = PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position: self.pointer_position,
            button,
            modifiers: self.modifiers,
        };
        self.deliver(now, HostEventKind::Pointer(pointer))
    }

    /// Passes the app a key going down, with the modifier keys held.
    ///
    /// When the app ignores it and has started text input, the key's text is typed over the selection through the
    /// app's text input document, unless it is a control character such as a tab, Return or Escape, which types
    /// nothing.
    pub fn press_key(&mut self, press: KeyPress, now: HostTime) -> EventOutcome {
        self.pressed_keys.insert(press.key.clone());
        let typed = press
            .text
            .clone()
            .filter(|text| !text.chars().any(char::is_control));
        let key = KeyEvent {
            key: press.key,
            state: KeyState::Pressed,
            repeat: press.repeat,
            modifiers: self.modifiers,
            text: press.text,
        };
        let outcome = self.deliver(now, HostEventKind::Key(key));
        if let Some(text) = typed
            && outcome == EventOutcome::Ignored
        {
            self.type_over_selection(&text);
        }
        outcome
    }

    /// Commits text from an input method over the composing text, or else the selection, through the app's text
    /// input document at `now`, when the app has started text input.
    pub fn commit_text(&mut self, text: &str, now: HostTime) {
        self.pass_input_method_event(InputMethodEvent::Commit(text.to_owned()), now);
    }

    fn type_over_selection(&mut self, text: &str) {
        if self.text_input.is_none() {
            return;
        }
        if let Some(document) = self.app.text_input() {
            let selection = document.selection().range();
            document.replace_range(selection, text);
        }
        self.input_method.stale = true;
        self.take_app_requests();
    }

    /// Passes the app a key going up, or drops it and gives `Ignored` when its press was not passed, as when an
    /// input method took the press.
    pub fn release_key(&mut self, key: Key, now: HostTime) -> EventOutcome {
        if !self.pressed_keys.remove(&key) {
            return EventOutcome::Ignored;
        }
        let key = KeyEvent {
            key,
            state: KeyState::Released,
            repeat: false,
            modifiers: self.modifiers,
            text: None,
        };
        self.deliver(now, HostEventKind::Key(key))
    }

    /// Notes which modifier keys are held, for the keys, presses and scrolling input that follow.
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
                    pixels_from_device(-x, scale_factor),
                    pixels_from_device(-y, scale_factor),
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
    /// each host service the app asked for since the last turn ended, each reply an event of its own, from the
    /// clipboard given to [`Self::use_clipboard`], or unavailable when there is none. A request the app makes on
    /// taking a reply is answered when the next turn ends.
    pub fn end_turn(&mut self, now: HostTime) {
        self.answer_services(now);
    }

    /// Tells the app the answer to its host service request `id`, as a host started by [`Self::keeping_requests`]
    /// leaves the caller to.
    pub fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(now, HostEventKind::ServiceReply { id, result })
    }

    /// Tells the app the window gained or lost the keyboard's focus.
    pub fn set_focus(&mut self, focused: bool, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::WindowFocus(focused))
    }

    pub(crate) fn deliver(&mut self, now: HostTime, kind: HostEventKind) -> EventOutcome {
        let outcome = self.app.handle_event(HostEvent { time: now, kind });
        self.take_app_requests();
        self.pass_thread_wakes(now);
        outcome
    }

    fn take_app_requests(&mut self) {
        let mut requests = Vec::new();
        self.app.drain_requests(&mut requests);
        let mut end_composing = false;
        if let Some(kept) = self.kept_requests.as_mut() {
            kept.extend(requests.iter().cloned());
        }
        for request in requests {
            match request {
                HostRequest::Frame => self.frame_wanted = true,
                HostRequest::WakeAt(time) => self.wake_at = Some(time),
                HostRequest::Service { id, service } if self.kept_requests.is_none() => {
                    self.services_to_answer.push((id, service));
                }
                HostRequest::Close => self.close_wanted = self.close_requested,
                HostRequest::PointerShape(shape) => self.pointer_shape_wanted = Some(shape),
                HostRequest::TextInput(TextInputRequest::Start { content_type, .. }) => {
                    self.start_input_method(content_type);
                }
                HostRequest::TextInput(TextInputRequest::Stop) => self.stop_input_method(),
                HostRequest::TextInput(TextInputRequest::Changed(_)) => {
                    self.input_method.stale = true;
                }
                HostRequest::TextInput(TextInputRequest::EndComposing) => end_composing = true,
                HostRequest::SetMinimumWindowSize(size) => {
                    self.window_changes.push(WindowChange::LeastSize(size));
                }
                HostRequest::GrowWindow { left, right, .. } => {
                    self.window_changes.push(WindowChange::Grow { left, right });
                }
                HostRequest::Service { .. }
                | HostRequest::TextInput(TextInputRequest::RaiseKeyboard)
                | HostRequest::SetScroller(_)
                | HostRequest::RemoveScroller(_)
                | HostRequest::ShowEditMenu => {}
            }
        }
        if end_composing {
            self.end_platform_composition();
            self.take_app_requests();
        }
    }
}

fn app_area(surface: SurfaceSize) -> AppArea {
    let scale_factor = surface.scale_factor;
    AppArea {
        size: Size::new(
            pixels_from_device(f64::from(surface.width), scale_factor),
            pixels_from_device(f64::from(surface.height), scale_factor),
        ),
        scale: Scale(pixels_from_f64(scale_factor)),
        covered: Insets::ZERO,
        keyboard: None,
        window_buttons: None,
    }
}
