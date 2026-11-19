use std::io::Write;
use std::time::{Duration, Instant};

use drawing_vello::{Image, RendererPreparation};
use geometry::Size;
use host_contract::{
    App, EventOutcome, HostRequest, HostState, HostTime, Key, Lifecycle, Modifiers, PointerButton,
    RequestId, ScrollPhase, ScrollerMotion, ServiceResult, WindowPlace,
};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEventMask, NSEventType, NSView, NSWindow,
};
use objc2_core_graphics::CGScrollEventUnit;
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;

use super::MACOS_ABILITIES;
use super::ScrollEventPhase;
use super::application::{keep_in_sight, make_window};
use super::host_views::{HostViews, draw_frame, lay_out_pass, preferences_of, view_size_of};
use super::scroll_playing::send_scroll_event;
use crate::apple::{ScrollerHost, StartingState};
use crate::frame_log::FrameLog;
use crate::platform_input::{InputMethodEvent, WheelDelta};

const PLATFORM_TURN: Duration = Duration::from_millis(5);

/// How [`DrivenWindow::open`] opens its window.
pub struct DrivenWindowOptions {
    /// The window's title.
    pub title: String,
    /// The size of the window's inside when it opens, in pixels.
    pub surface_size: Size,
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

/// Why a driven window could not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrivenWindowError {
    message: String,
}

impl std::fmt::Display for DrivenWindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the macOS host's driven window failed: {}", self.message)
    }
}

impl std::error::Error for DrivenWindowError {}

/// One real window of the macOS host whose event loop, clock and input come from the caller, for running a script
/// against the real program (`docs/design/driving-a-host.md`).
///
/// The window holds the host's own views, the drawing layer under a transparent `NSScrollView`, and each refresh
/// runs the host's own layout pass and presents to the drawing layer as the program does. The window ignores the
/// mouse and never becomes the key window, so none of the platform's own input reaches it, and the events the
/// platform delivers to the program are dropped with a line in the frame log. Input that the macOS host does not
/// take yet, such as keys and pointer presses, is dropped the same way and answered as ignored. Nothing is posted to
/// the system and nothing is read back from the screen: each image is the frame the host presented, read back from
/// the graphics card.
pub struct DrivenWindow<A: App> {
    mtm: MainThreadMarker,
    window: Retained<NSWindow>,
    content_view: Retained<NSView>,
    views: HostViews,
    host: ScrollerHost<A>,
    time: HostTime,
    frame_log: FrameLog,
    last_image: Option<Image>,
}

impl<A: App> std::fmt::Debug for DrivenWindow<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DrivenWindow")
            .field("time", &self.time)
            .field("state", &self.host.state())
            .finish_non_exhaustive()
    }
}

impl<A: App> DrivenWindow<A> {
    /// Opens the window and starts `app` in it at host time zero, once the window is on the screen.
    ///
    /// # Errors
    ///
    /// Returns an error when the program does not run on the main thread, or the window has no size.
    pub fn open(app: A, options: DrivenWindowOptions) -> Result<Self, DrivenWindowError> {
        let program_started = Instant::now();
        let mtm = MainThreadMarker::new().ok_or_else(|| failure("it is not on the main thread"))?;
        let application = NSApplication::sharedApplication(mtm);
        application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        application.finishLaunching();
        let size = NSSize::new(
            f64::from(options.surface_size.width),
            f64::from(options.surface_size.height),
        );
        let window = make_window(mtm, &options.title, size);
        window.setIgnoresMouseEvents(true);
        keep_in_sight(&window);
        let bounds = NSRect::new(NSPoint::ZERO, size);
        let content_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        let renderer = RendererPreparation::start()
            .finish()
            .map_err(|unavailable| failure(&unavailable.to_string()))?;
        let (drawing_view, mut views) = HostViews::new(mtm, bounds, renderer)
            .map_err(|unavailable| failure(&unavailable.to_string()))?;
        views.drawing.keep_frames_readable();
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&views.scroll_view);
        window.setContentView(Some(&content_view));
        window.orderFrontRegardless();
        let frame_log = FrameLog::writing_to(program_started, options.frame_log);
        frame_log.window_opened();
        let time = HostTime(Duration::ZERO);
        let host = start_host(app, &content_view, time)?;
        let mut driven = Self {
            mtm,
            window,
            content_view,
            views,
            host,
            time,
            frame_log,
            last_image: None,
        };
        driven.turn_event_loop(PLATFORM_TURN)?;
        Ok(driven)
    }

    /// The app, to read.
    pub const fn app(&self) -> &A {
        self.host.app()
    }

    /// The state last sent to the app.
    pub const fn state(&self) -> HostState {
        self.host.state()
    }

    /// The time on the host's clock, which moves only with [`Self::advance_time`].
    pub const fn time(&self) -> HostTime {
        self.time
    }

    /// Writes `line` to the frame log, between the lines of the frames.
    pub fn write_to_frame_log(&self, line: &str) {
        self.frame_log.write_line(line);
    }

    /// The screen refreshes: runs the host's layout pass, which tells the app where the scroll view is, presents a
    /// frame if the app asked for one and hands over the move of the scroll view the app asked for. Gives the image
    /// presented, or `None` when the app asked for no frame.
    ///
    /// # Errors
    ///
    /// Returns an error when the window has no size.
    pub fn refresh(&mut self) -> Result<Option<&Image>, DrivenWindowError> {
        self.note_view_size()?;
        let presented = lay_out_pass(
            &mut self.host,
            &mut self.views,
            self.time,
            Some(&mut self.frame_log),
        );
        CATransaction::flush();
        if !presented {
            return Ok(None);
        }
        let image = self
            .views
            .drawing
            .last_frame()
            .ok_or_else(|| failure("the frame presented could not be read back"))?;
        Ok(Some(&*self.last_image.insert(image)))
    }

    /// Presents a frame whether or not the app asked for one, as when the platform needs the window's content again,
    /// and gives the image presented.
    ///
    /// # Errors
    ///
    /// Returns an error when the window has no size or the frame cannot be presented.
    pub fn force_frame(&mut self) -> Result<&Image, DrivenWindowError> {
        if self.refresh()?.is_none() {
            if !draw_frame(
                &mut self.host,
                &mut self.views,
                self.time,
                Some(&mut self.frame_log),
            ) {
                return Err(failure("the frame could not be presented"));
            }
            CATransaction::flush();
            self.last_image = self.views.drawing.last_frame();
        }
        self.last_image
            .as_ref()
            .ok_or_else(|| failure("no image was presented"))
    }

    /// The image of the last frame presented, if any.
    pub const fn last_image(&self) -> Option<&Image> {
        self.last_image.as_ref()
    }

    /// Turns the event loop for about `duration`, dropping the input the platform delivers and passing on the rest.
    ///
    /// # Errors
    ///
    /// This never fails; the result matches the Linux host's driven window.
    pub fn turn_event_loop(&mut self, duration: Duration) -> Result<(), DrivenWindowError> {
        let application = NSApplication::sharedApplication(self.mtm);
        let until = NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64());
        loop {
            // SAFETY: the event is taken on the main thread in the default mode, which is what the method takes.
            let event = unsafe {
                application.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&until),
                    NSDefaultRunLoopMode,
                    true,
                )
            };
            let Some(event) = event else {
                return Ok(());
            };
            let kind = event.r#type();
            if [
                NSEventType::AppKitDefined,
                NSEventType::SystemDefined,
                NSEventType::ApplicationDefined,
            ]
            .contains(&kind)
            {
                application.sendEvent(&event);
            } else {
                self.frame_log
                    .write_line(&format!("platform event dropped: {kind:?}"));
            }
        }
    }

    /// Moves the clock on by `duration`. The macOS host wakes no app yet (`docs/not-yet.md`), so nothing happens
    /// on the way.
    pub const fn advance_time(&mut self, duration: Duration) {
        self.time = HostTime(self.time.0.saturating_add(duration));
    }

    /// Puts the scroll view `offset` points from its start, moving as `motion` says, as the platform's scrolling
    /// would, and tells the app where it went as the host's layout pass does. Gives what the app answered.
    ///
    /// Outside a live scroll the clip view holds its bounds inside the document, so an offset past an end puts the
    /// scroll view at that end (`docs/not-yet.md`).
    pub fn move_scroller(&mut self, offset: f64, motion: ScrollerMotion) -> EventOutcome {
        self.views.scroll_view.drive_to(offset, motion);
        let placed = self.views.scroll_view.contentView().bounds().origin.y;
        self.host.move_scroller(placed, motion, self.time)
    }

    /// Where the scroll view is, as its offset and the length that scrolls, in points.
    pub fn scroller(&self) -> Option<(f64, f64)> {
        let offset = self.views.scroll_view.contentView().bounds().origin.y;
        let extent = self.views.document_view.frame().size.height;
        Some((offset, extent))
    }

    /// Drops a pointer move: the macOS host takes no pointer yet (`docs/not-yet.md`).
    pub fn move_pointer(&mut self, x: f64, y: f64) -> EventOutcome {
        self.not_taken("a pointer move", (x, y))
    }

    /// Drops a press of a mouse button: the macOS host takes no pointer yet.
    pub fn press_button(&mut self, button: PointerButton) -> EventOutcome {
        self.not_taken("a press", button)
    }

    /// Drops a release of a mouse button: the macOS host takes no pointer yet.
    pub fn release_button(&mut self, button: PointerButton) -> EventOutcome {
        self.not_taken("a release", button)
    }

    /// Gives the window the keyboard's focus or takes it away, as the window's delegate reports it, and gives what
    /// the app answered.
    pub fn set_focus(&mut self, focused: bool) -> EventOutcome {
        self.host.set_focus(focused, self.time)
    }

    /// Starts `app` in the same window in place of the app running there, as a program launched again would, at the
    /// host's time now. The app that ran is dropped.
    pub fn launch_again(&mut self, app: A) {
        match start_host(app, &self.content_view, self.time) {
            Ok(host) => self.host = host,
            Err(error) => self.frame_log.write_line(&error.to_string()),
        }
    }

    /// Drops a key: the macOS host takes no keys yet (`docs/not-yet.md`).
    pub fn press_key(&mut self, key: Key, text: Option<String>) -> EventOutcome {
        self.not_taken("a key press", (key, text))
    }

    /// Drops committed text: the macOS host takes no text input yet.
    pub fn commit_text(&mut self, text: &str) {
        let _ = self.not_taken("committed text", text);
    }

    /// Drops what an input method sent: the macOS host takes no text input yet.
    pub fn pass_input_method_event(&mut self, event: InputMethodEvent) {
        let _ = self.not_taken("an input method's event", event);
    }

    /// Tells the app the window was hidden or shown again, or that the person asked to close it, as the window's
    /// delegate reports it. The window stays open after a close request, so a script can launch the app again in it.
    pub fn send_lifecycle(&mut self, lifecycle: Lifecycle) {
        match lifecycle {
            Lifecycle::CloseRequested => self.host.request_close(self.time),
            Lifecycle::Background | Lifecycle::Foreground => {
                self.host.set_lifecycle(lifecycle, self.time);
            }
        }
    }

    /// Drops a release of a key: the macOS host takes no keys yet.
    pub fn release_key(&mut self, key: Key) -> EventOutcome {
        self.not_taken("a key release", key)
    }

    /// Notes the modifier keys `modifiers`, which the macOS host takes no keys to use yet.
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        if modifiers != Modifiers::NONE {
            let _ = self.not_taken("modifier keys", modifiers);
        }
    }

    /// Sends the scroll view a scroll event of the platform's, made in process: lines from a wheel that clicks, or
    /// points from a trackpad, where `delta` is in device pixels. The scroll view moves as the platform would move it,
    /// and the app hears of the move at the next refresh, so this gives `Ignored`.
    pub fn turn_wheel(&mut self, delta: WheelDelta, phase: ScrollPhase) -> EventOutcome {
        let scale = self.host.state().area.scale.0;
        let (unit, delta_y) = match delta {
            WheelDelta::Lines { y, .. } => (CGScrollEventUnit::Line, f64::from(y)),
            WheelDelta::DevicePixels { y, .. } => (CGScrollEventUnit::Pixel, y / f64::from(scale)),
        };
        let gesture = match phase {
            ScrollPhase::Wheel => ScrollEventPhase::Absent,
            ScrollPhase::FingerStart => ScrollEventPhase::Began,
            ScrollPhase::FingerMove => ScrollEventPhase::Changed,
            ScrollPhase::FingerEnd => ScrollEventPhase::Ended,
        };
        send_scroll_event(&self.views.scroll_view, unit, delta_y, gesture);
        EventOutcome::Ignored
    }

    /// Asks the platform for a window whose inside is `size` pixels, and tells the app of it as the host's layout
    /// pass would. Gives what the app answered.
    pub fn resize(&mut self, size: Size) -> EventOutcome {
        self.window
            .setContentSize(NSSize::new(f64::from(size.width), f64::from(size.height)));
        self.content_view.layoutSubtreeIfNeeded();
        match view_size_of(&self.content_view) {
            Some(view) => self.host.resize(view, self.time),
            None => EventOutcome::Ignored,
        }
    }

    /// Drops a place for the window: the macOS host neither asks where to open its window nor reports where it is
    /// (`docs/not-yet.md`).
    pub fn place_window(&mut self, place: WindowPlace) -> EventOutcome {
        self.not_taken("a place for the window", place)
    }

    /// What the app answered when asked where to open the window: the macOS host never asks.
    pub const fn window_place_at_open(&self) -> Option<WindowPlace> {
        None
    }

    /// Tells the app the answer to its host service request `id`. A driven window answers none itself.
    pub fn answer_service(&mut self, id: RequestId, result: ServiceResult) -> EventOutcome {
        self.host.answer_service(id, result, self.time)
    }

    /// Every request the app made since the last call, in order.
    pub fn take_requests(&mut self) -> Vec<HostRequest> {
        self.host.take_kept_requests()
    }

    /// Tells the app a thread woke it, if one did outside a call to the app since the last time, as the main run
    /// loop's wake would. A wake made during a call is passed on when that call returns.
    pub fn pass_thread_wakes(&mut self) {
        self.host.pass_thread_wakes(self.time);
    }

    fn not_taken(&self, what: &str, input: impl std::fmt::Debug) -> EventOutcome {
        self.frame_log.write_line(&format!(
            "input dropped, since the macOS host takes none yet: {what}, {input:?}"
        ));
        EventOutcome::Ignored
    }

    fn note_view_size(&mut self) -> Result<(), DrivenWindowError> {
        let view =
            view_size_of(&self.content_view).ok_or_else(|| failure("the window has no size"))?;
        let _ = self.host.resize(view, self.time);
        self.host
            .set_preferences(preferences_of(&self.content_view), self.time);
        Ok(())
    }
}

fn start_host<A: App>(
    app: A,
    content_view: &NSView,
    time: HostTime,
) -> Result<ScrollerHost<A>, DrivenWindowError> {
    let view = view_size_of(content_view).ok_or_else(|| failure("the window has no size"))?;
    Ok(ScrollerHost::driven(
        app,
        StartingState {
            view,
            abilities: MACOS_ABILITIES,
            preferences: preferences_of(content_view),
        },
        time,
    ))
}

fn failure(message: &str) -> DrivenWindowError {
    DrivenWindowError {
        message: message.to_owned(),
    }
}
