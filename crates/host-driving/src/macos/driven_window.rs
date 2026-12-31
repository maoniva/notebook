use std::io::Write;
use std::time::{Duration, Instant};

use drawing_skia::{Image, RendererPreparation};
use geometry::{Point, Scale, Size};
use host_contract::{
    App, Appearance, EventOutcome, HostAbilities, HostRequest, HostState, HostTime, Lifecycle,
    Modifiers, RequestId, ScrollerMotion, ServiceResult, SpellChecker, WindowPlace,
};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearanceCustomization, NSApplication, NSApplicationActivationPolicy, NSEventMask,
    NSEventType, NSView, NSWindow, NSWindowOcclusionState,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;

use super::keep_in_sight;
use crate::driven::HOST_ABILITIES;
use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_macos::parts::{
    HostViews, KeysToApp, WINDOW_CHROME_OPACITY_UNTIL_ASKED, draw_frame, lay_out_pass, make_window,
    named_appearance, set_window_buttons_opacity, set_window_edge_opacity, view_size_of,
};
use host_shared::FrameLog;
use host_shared::fallback_preferences;

mod input;
mod placing;
mod scrolling;

const PLATFORM_TURN: Duration = Duration::from_millis(5);
const SEEN_WAIT_LIMIT: Duration = Duration::from_secs(3);

/// How [`DrivenWindow::open`] opens its window.
pub struct DrivenWindowOptions {
    /// The window's title.
    pub title: String,
    /// The size of the window's inside when it opens, in pixels, unless the app answers where to open it.
    pub surface_size: Size,
    /// The appearance the window takes and the app is told, in place of the platform's.
    pub appearance: Appearance,
    /// How many device pixels make one pixel of the app area in the frames the window draws and presents, in place
    /// of its screen's, so that they can be compared with stored images drawn at that scale, or `None` for its
    /// screen's.
    pub scale: Option<Scale>,
    /// The checker of spelling the app is told the platform has, which the caller plays as it does every other host
    /// service.
    pub spell_checker: SpellChecker,
    /// Where the frame log goes: a line when the window opens and for each frame presented, with the lines the
    /// caller writes with [`DrivenWindow::write_to_frame_log`] between them.
    pub frame_log: Box<dyn Write>,
    /// Whether the window warms up with the app's views and names each program the graphics card compiles, for the
    /// check that the warm-up leaves none to compile, which the Mac's driven window does not do yet: it does neither.
    pub checks_the_warm_up: bool,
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
/// platform delivers to the program are dropped with a line in the frame log. Keys, the mouse and text input go to
/// the host where `AppKit`'s calls reach the content view; a key the text input system takes is turned into text
/// or a command by `AppKit`'s standard key bindings for a keyboard layout that composes nothing, in place of the
/// system's input source (`docs/not-yet.md`). The window takes the appearance and the scale the caller names.
/// Nothing is posted to the system and nothing is read back from the screen: each image is the frame the host
/// presented, read back from the graphics card.
pub struct DrivenWindow<A: App> {
    mtm: MainThreadMarker,
    window: Retained<NSWindow>,
    content_view: Retained<NSView>,
    views: HostViews,
    host: ScrollerHost<A>,
    time: HostTime,
    frame_log: FrameLog,
    last_image: Option<Image>,
    taking: Taking,
}

#[derive(Debug)]
struct Taking {
    appearance: Appearance,
    spell_checker: SpellChecker,
    scale: Option<Scale>,
    keys: KeysToApp,
    modifiers: Modifiers,
    pointer: Point,
    text_input_started: bool,
    window_place_at_open: Option<WindowPlace>,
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
    pub fn open(mut app: A, options: DrivenWindowOptions) -> Result<Self, DrivenWindowError> {
        let program_started = Instant::now();
        let mtm = MainThreadMarker::new().ok_or_else(|| failure("it is not on the main thread"))?;
        let application = NSApplication::sharedApplication(mtm);
        application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        application.finishLaunching();
        let window_place_at_open = app.window_place_at_open();
        let opening_size = window_place_at_open.map_or(options.surface_size, |place| place.size);
        let size = NSSize::new(
            f64::from(opening_size.width),
            f64::from(opening_size.height),
        );
        let window = make_window(mtm, &options.title, size);
        window.setAppearance(Some(&named_appearance(options.appearance)));
        window.setIgnoresMouseEvents(true);
        keep_in_sight(&window);
        let bounds = NSRect::new(NSPoint::ZERO, size);
        let content_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        let renderer = RendererPreparation::start()
            .finish()
            .map_err(|unavailable| failure(&unavailable.to_string()))?;
        let (drawing_view, mut views) = HostViews::new(mtm, bounds, renderer);
        views.drawing.keep_frames_readable();
        content_view.addSubview(&drawing_view);
        content_view.addSubview(&views.scroll_view);
        window.setContentView(Some(&content_view));
        window.orderFrontRegardless();
        let frame_log = FrameLog::writing_to(program_started, options.frame_log);
        frame_log.window_opened();
        let time = HostTime(Duration::ZERO);
        let taking = Taking {
            appearance: options.appearance,
            spell_checker: options.spell_checker,
            scale: options.scale,
            keys: KeysToApp::default(),
            modifiers: Modifiers::NONE,
            pointer: Point::new(0.0, 0.0),
            text_input_started: false,
            window_place_at_open,
        };
        let host = start_host(app, &content_view, &taking, time)?;
        let mut driven = Self {
            mtm,
            window: window.into_super(),
            content_view,
            views,
            host,
            time,
            frame_log,
            last_image: None,
            taking,
        };
        driven.report_window_place(opening_size);
        driven.follow_app();
        driven.wait_until_seen()?;
        Ok(driven)
    }

    /// The app, to read.
    pub const fn app(&self) -> &A {
        self.host.app()
    }

    /// The state last sent to the app.
    pub const fn state(&self) -> &HostState {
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
    /// presented, or `None` when the app asked for no frame. A frame equal to the one on screen is not drawn again,
    /// and gives the image on screen.
    ///
    /// # Errors
    ///
    /// Returns an error when the window has no size.
    pub fn refresh(&mut self) -> Result<Option<&Image>, DrivenWindowError> {
        self.note_view_size()?;
        self.follow_app();
        let wanted = self.host.wants_frame();
        let mut presented = self.lay_out();
        let deadline = Instant::now() + SEEN_WAIT_LIMIT;
        while wanted && !presented && Instant::now() < deadline {
            self.turn_event_loop(PLATFORM_TURN)?;
            presented = self.lay_out();
        }
        self.follow_app();
        if !presented {
            return Ok(None);
        }
        let image = self
            .presented_image()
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
            self.last_image = self.presented_image();
            self.change_window_as_the_app_asked();
        }
        self.last_image
            .as_ref()
            .ok_or_else(|| failure("no image was presented"))
    }

    fn presented_image(&mut self) -> Option<Image> {
        self.views.drawing.last_frame()
    }

    fn lay_out(&mut self) -> bool {
        let presented = lay_out_pass(
            &mut self.host,
            &mut self.views,
            self.time,
            Some(&mut self.frame_log),
        );
        CATransaction::flush();
        presented
    }

    fn wait_until_seen(&mut self) -> Result<(), DrivenWindowError> {
        let deadline = Instant::now() + SEEN_WAIT_LIMIT;
        loop {
            self.turn_event_loop(PLATFORM_TURN)?;
            if self
                .window
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible)
            {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err(failure("the window server never showed the window"));
            }
        }
    }

    /// How many frames were drawn and presented since the window opened, none equal to the one on screen before it.
    pub const fn frames_drawn(&self) -> u64 {
        self.views.frames_drawn()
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

    /// Moves the clock on by `duration`, waking the app at each time it asked for on the way, the last one included.
    pub fn advance_time(&mut self, duration: Duration) {
        let until = HostTime(self.time.0.saturating_add(duration));
        while let Some(wake_at) = self.host.wake_at().filter(|wake_at| *wake_at <= until) {
            self.time = wake_at.max(self.time);
            self.host.wake_if_due(self.time);
            self.follow_app();
        }
        self.time = until;
    }

    /// Gives the window the keyboard's focus or takes it away, as the window's delegate reports it, and gives what
    /// the app answered.
    pub fn set_focus(&mut self, focused: bool) -> EventOutcome {
        self.host.set_focus(focused, self.time)
    }

    /// Starts `app` in the same window in place of the app running there, as a program launched again would, at the
    /// host's time now, with the scroll view back at its start as a new window's is. The app that ran is dropped.
    ///
    /// # Errors
    ///
    /// Returns why the new app could not start, when the graphics card cannot draw for it; the old one runs on.
    pub fn launch_again(&mut self, mut app: A) -> Result<(), DrivenWindowError> {
        self.taking.window_place_at_open = app.window_place_at_open();
        self.taking.keys = KeysToApp::default();
        self.taking.text_input_started = false;
        self.views
            .scroll_view
            .drive_to(0.0, ScrollerMotion::Settled);
        self.views.scroll_view_scroller = None;
        self.views.children.remove_all();
        self.host = start_host(app, &self.content_view, &self.taking, self.time)?;
        set_window_buttons_opacity(&self.window, WINDOW_CHROME_OPACITY_UNTIL_ASKED);
        set_window_edge_opacity(&self.window, WINDOW_CHROME_OPACITY_UNTIL_ASKED);
        self.report_window_place(self.host.state().area.size);
        self.follow_app();
        Ok(())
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
        self.follow_app();
    }

    /// Holds the modifier keys `modifiers`, as `AppKit`'s events carry them.
    pub const fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.taking.modifiers = modifiers;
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

    fn note_view_size(&mut self) -> Result<(), DrivenWindowError> {
        let view = driven_view_size(&self.content_view, &self.taking)?;
        let _ = self.host.resize(view, self.time);
        Ok(())
    }
}

fn start_host<A: App>(
    app: A,
    content_view: &NSView,
    taking: &Taking,
    time: HostTime,
) -> Result<ScrollerHost<A>, DrivenWindowError> {
    Ok(ScrollerHost::driven(
        app,
        StartingState {
            view: driven_view_size(content_view, taking)?,
            abilities: HostAbilities {
                spell_checker: taking.spell_checker,
                ..HOST_ABILITIES
            },
            preferences: fallback_preferences(taking.appearance),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            window_focused: false,
        },
        time,
    ))
}

fn driven_view_size(content_view: &NSView, taking: &Taking) -> Result<ViewSize, DrivenWindowError> {
    let view = view_size_of(content_view).ok_or_else(|| failure("the window has no size"))?;
    Ok(taking.scale.map_or(view, |scale| ViewSize {
        scale: f64::from(scale.0),
        ..view
    }))
}

fn failure(message: &str) -> DrivenWindowError {
    DrivenWindowError {
        message: message.to_owned(),
    }
}
