use std::sync::Arc;

use drawing::FrameSize;
use geometry::{
    Insets, Rect, Scale, Size, pixels_from_f64, whole_pixels_nearest, whole_pixels_u16,
};
use host_contract::{
    App, AppArea, EventOutcome, Frame, FrameRequest, HostAbilities, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, Lifecycle, Preferences, RequestId, ScrollReason,
    ScrollerMotion, ServiceRequest, ServiceResult,
};

use crate::thread_wakes::ThreadWakes;

mod platform_requests;
mod text_input;

use platform_requests::PlatformRequests;
use text_input::TextInputFollowing;

/// The size of the view the app draws into, in points, how many device pixels make one point, and how far in from
/// each edge the platform covers it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewSize {
    /// The width, in points.
    pub width: f64,
    /// The height, in points.
    pub height: f64,
    /// Device pixels per point, as the platform gives it.
    pub scale: f64,
    /// How far in from each edge the platform covers the view, in points: the status bar and the home indicator
    /// on iOS, the band of the window's buttons on macOS.
    pub covered: Insets,
}

/// A move of the scroll view that the app asked for, with the full length that scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollerChange {
    /// The full length that scrolls, in points.
    pub extent: f64,
    /// How far the scroll view is moved from its start, in points.
    pub scroller_offset: f64,
    /// How to apply the move: at once without stopping its motion (`KeepAnchor`), or at once stopping it
    /// (`Jump`). A `Reveal` is handed over as a `Jump`, since an animated move would reach the app as moves of the
    /// scroll view.
    pub reason: ScrollReason,
}

/// What a host that owns its scroller reports when it starts the app: the view the app draws into, what the host
/// does itself, and the preferences the platform is set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartingState {
    /// The view the app draws into.
    pub view: ViewSize,
    /// What the host does itself, such as [`crate::ios::IOS_ABILITIES`].
    pub abilities: HostAbilities,
    /// The preferences the platform is set to.
    pub preferences: Preferences,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScrollerPlace {
    scroller_offset: f64,
    motion: Option<ScrollerMotion>,
}

/// The host contract's rules for an app in a scroll view of the platform's, which the host owns, without the
/// scroll view: what the iOS and macOS hosts share.
///
/// The scroll view's layout pass tells it where the scroll view is, and asks it whether to draw and whether the
/// app moved the scroll view. A move the app asked for is never reported back to the app as a move of the scroll
/// view, and a place already reported is not reported again.
#[derive(Debug)]
pub struct ScrollerHost<A: App> {
    app: A,
    state: HostState,
    view: ViewSize,
    frame_wanted: bool,
    scroller: ScrollerPlace,
    scroller_change: Option<ScrollerChange>,
    platform: PlatformRequests,
    driven: Option<Vec<HostRequest>>,
    close_requested: bool,
    close_wanted: bool,
    text_input: TextInputFollowing,
    thread_wakes: Arc<ThreadWakes>,
}

impl<A: App> ScrollerHost<A> {
    /// Starts `app` in the view, host and platform that `starting` describes, sending it
    /// [`HostEventKind::Started`] at `now`.
    pub fn new(app: A, starting: StartingState, now: HostTime) -> Self {
        Self::starting(app, starting, None, now)
    }

    /// Starts `app` as [`Self::new`] does, for a driven window: every request the app makes is also kept, in order,
    /// for [`Self::take_kept_requests`], and its host service requests are left for the driver to answer with
    /// [`Self::answer_service`].
    pub fn driven(app: A, starting: StartingState, now: HostTime) -> Self {
        Self::starting(app, starting, Some(Vec::new()), now)
    }

    fn starting(
        app: A,
        starting: StartingState,
        driven: Option<Vec<HostRequest>>,
        now: HostTime,
    ) -> Self {
        let StartingState {
            view,
            abilities,
            preferences,
        } = starting;
        let state = HostState {
            area: app_area(view),
            abilities,
            preferences,
        };
        let mut host = Self {
            app,
            state,
            view,
            frame_wanted: false,
            scroller: ScrollerPlace {
                scroller_offset: 0.0,
                motion: None,
            },
            scroller_change: None,
            platform: PlatformRequests::default(),
            driven,
            close_requested: false,
            close_wanted: false,
            text_input: TextInputFollowing::default(),
            thread_wakes: Arc::new(ThreadWakes::default()),
        };
        host.app.wake_from_threads_with(host.thread_wakes.waker());
        host.deliver(now, HostEventKind::Started(state));
        host
    }

    /// Calls `signal`, from the waking thread, each time a thread wakes the app from now on, so that the host can
    /// wake its main thread and call [`Self::pass_thread_wakes`] there. A wake made during a call to the app is passed
    /// on when that call returns, signal or not.
    pub fn signal_thread_wakes_with(&self, signal: impl Fn() + Send + Sync + 'static) {
        self.thread_wakes.signal_with(signal);
    }

    /// Tells the app a thread woke it, if one did since the last time. The caller then asks for its layout pass if
    /// [`Self::wants_layout`] says so.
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

    /// Whether the host has something to do in the next layout pass: a frame to draw, a move of the scroll view
    /// to hand over, a host service to answer or a request of text input to follow.
    pub const fn wants_layout(&self) -> bool {
        self.frame_wanted
            || self.scroller_change.is_some()
            || !self.platform.services_to_answer.is_empty()
            || self.wants_text_input_followed()
    }

    /// Every request the app made since the last call, in order, for a host made with [`Self::driven`].
    pub fn take_kept_requests(&mut self) -> Vec<HostRequest> {
        self.driven.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Passes the driver's answer to the host service request `id` on to the app.
    pub fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(now, HostEventKind::ServiceReply { id, result })
    }

    /// Tells the app of a new view size or scale, if either changed.
    pub fn resize(&mut self, view: ViewSize, now: HostTime) -> EventOutcome {
        if view == self.view {
            return EventOutcome::Ignored;
        }
        self.view = view;
        self.state.area = AppArea {
            keyboard: self.state.area.keyboard,
            ..app_area(view)
        };
        self.deliver(now, HostEventKind::StateChanged(self.state))
    }

    /// Tells the app the part of its area an on-screen keyboard covers, or that none does, if that changed.
    pub fn set_keyboard(&mut self, keyboard: Option<Rect>, now: HostTime) -> EventOutcome {
        if keyboard == self.state.area.keyboard {
            return EventOutcome::Ignored;
        }
        self.state.area.keyboard = keyboard;
        self.deliver(now, HostEventKind::StateChanged(self.state))
    }

    /// Tells the app the platform's preferences changed, if they did.
    pub fn set_preferences(&mut self, preferences: Preferences, now: HostTime) {
        if preferences == self.state.preferences {
            return;
        }
        self.state.preferences = preferences;
        self.deliver(now, HostEventKind::StateChanged(self.state));
    }

    /// Tells the app it is leaving the screen or is back.
    pub fn set_lifecycle(&mut self, lifecycle: Lifecycle, now: HostTime) {
        self.deliver(now, HostEventKind::Lifecycle(lifecycle));
    }

    /// Tells the app its window gained or lost the keyboard's focus.
    pub fn set_focus(&mut self, focused: bool, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::WindowFocus(focused))
    }

    /// Tells the app the person asked to close its window. The window closes once [`Self::wants_close`] says so.
    pub fn request_close(&mut self, now: HostTime) {
        self.close_requested = true;
        self.deliver(now, HostEventKind::Lifecycle(Lifecycle::CloseRequested));
    }

    /// Whether the app asked to close its window after the person asked to close it.
    pub const fn wants_close(&self) -> bool {
        self.close_wanted
    }

    /// Tells the app where the scroll view is and how it moves, `scroller_offset` points from its start, unless that is
    /// where the host last reported it or the app last moved it to, in the same motion.
    pub fn move_scroller(
        &mut self,
        scroller_offset: f64,
        motion: ScrollerMotion,
        now: HostTime,
    ) -> EventOutcome {
        let place = ScrollerPlace {
            scroller_offset,
            motion: Some(motion),
        };
        let same_offset = place
            .scroller_offset
            .total_cmp(&self.scroller.scroller_offset)
            .is_eq();
        if same_offset && (self.scroller.motion.is_none() || place.motion == self.scroller.motion) {
            self.scroller.motion = place.motion;
            return EventOutcome::Ignored;
        }
        self.scroller = place;
        self.deliver(
            now,
            HostEventKind::ScrollerMoved {
                scroller_offset,
                motion,
            },
        )
    }

    /// The move of the scroll view the app asked for since the last call, if any, which the caller applies. Of
    /// several, the last is handed over, at once and stopping any motion if any of them asked that. A `Reveal` is
    /// handed over as a `Jump`.
    pub fn take_scroller_change(&mut self) -> Option<ScrollerChange> {
        let change = self.scroller_change.take()?;
        self.scroller.scroller_offset = change.scroller_offset;
        Some(change)
    }

    /// Asks the app for its frame for the screen refresh at `now`.
    pub fn frame(&mut self, now: HostTime) -> Frame {
        self.frame_wanted = false;
        let frame = self.app.draw_frame(FrameRequest { time: now });
        self.platform.paste_control = frame.paste_control;
        self.take_app_requests();
        self.pass_thread_wakes(now);
        frame
    }

    /// How many device pixels the view is, which a frame for it is drawn onto.
    ///
    /// A frame drawn for an earlier size is drawn as it is, clipped or with nothing beyond it, and never stretched.
    pub fn frame_size(&self) -> FrameSize {
        FrameSize {
            width: device_pixels(self.view.width, self.view.scale),
            height: device_pixels(self.view.height, self.view.scale),
        }
    }

    /// Ends a layout pass: answers each host service the app asked for since the last pass, each reply an event of
    /// its own, from the clipboard given to [`Self::use_clipboard`], or unavailable when there is none. A host made
    /// with [`Self::driven`] answers none, and leaves them to its driver.
    pub fn end_layout_pass(&mut self, now: HostTime) {
        if self.driven.is_some() {
            self.platform.services_to_answer.clear();
            return;
        }
        self.answer_services(now);
    }

    fn deliver(&mut self, now: HostTime, kind: HostEventKind) -> EventOutcome {
        let outcome = self.app.handle_event(HostEvent { time: now, kind });
        self.take_app_requests();
        self.pass_thread_wakes(now);
        outcome
    }

    fn take_app_requests(&mut self) {
        let mut requests = Vec::new();
        self.app.drain_requests(&mut requests);
        if let Some(kept) = self.driven.as_mut() {
            kept.extend(requests.iter().cloned());
        }
        for request in requests {
            match request {
                HostRequest::Frame => self.frame_wanted = true,
                HostRequest::Service { id, service } => {
                    if let ServiceRequest::ReadClipboard { formats }
                    | ServiceRequest::CheckClipboard { formats } = &service
                    {
                        self.platform.pasted_formats = Some(formats.clone());
                    }
                    self.platform.services_to_answer.push((id, service));
                }
                HostRequest::SetScroller {
                    extent,
                    scroller_offset,
                    reason,
                } => {
                    let jumped_before = self
                        .scroller_change
                        .is_some_and(|change| change.reason == ScrollReason::Jump);
                    self.scroller_change = Some(ScrollerChange {
                        extent,
                        scroller_offset,
                        reason: if jumped_before || reason == ScrollReason::Reveal {
                            ScrollReason::Jump
                        } else {
                            reason
                        },
                    });
                }
                HostRequest::Close => self.close_wanted = self.close_requested,
                HostRequest::TextInput(request) => self.keep_text_input_request(request),
                HostRequest::WakeAt(time) => self.platform.wake_at = Some(time),
                HostRequest::PointerShape(shape) => self.platform.pointer_shape = Some(shape),
                HostRequest::ShowEditMenu => self.platform.edit_menu_wanted = true,
            }
        }
    }
}

fn app_area(view: ViewSize) -> AppArea {
    AppArea {
        size: Size::new(pixels_from_f64(view.width), pixels_from_f64(view.height)),
        scale: Scale(pixels_from_f64(view.scale)),
        covered: view.covered,
        keyboard: None,
    }
}

fn device_pixels(points: f64, scale: f64) -> u16 {
    whole_pixels_u16(u32::try_from(whole_pixels_nearest(points * scale)).unwrap_or(0))
}
