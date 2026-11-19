use std::time::Duration;

use drawing_cpu::{Image, ImageSize, Renderer};
use geometry::{Insets, Scale, Size, pixels_from_f64, whole_pixels_at_most};
use host_contract::{
    App, AppArea, Appearance, EventOutcome, Frame, FrameRequest, HostAbilities, HostEvent,
    HostEventKind, HostRequest, HostState, HostTime, KeyConventions, Lifecycle, PointerKind,
    Preferences, RequestId, ScrollReason, ScrollerMotion, Scrolling, ServiceFailure, ServiceResult,
};

const RENDERER_WORKER_THREADS: u16 = 4;

/// What the iOS host does itself: the platform draws the caret and the selection and runs the selection gestures,
/// and the host owns a scroll view.
pub const IOS_ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Finger,
    draws_caret: true,
    draws_selection: true,
    handles_selection_gestures: true,
    scrolling: Scrolling::HostScroller,
    key_conventions: KeyConventions::CommandKey,
};

/// The size of the view the app draws into, in points, how many device pixels make one point, and how far in from
/// each edge the platform's safe area starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewSize {
    /// The width, in points.
    pub width: f64,
    /// The height, in points.
    pub height: f64,
    /// Device pixels per point, as the platform gives it.
    pub scale: f64,
    /// How far in from each edge the safe area starts, in points: what the status bar and the home indicator
    /// cover.
    pub safe_area: Insets,
}

/// A move of the scroll view that the app asked for, with the full length that scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollerChange {
    /// The full length that scrolls, in points.
    pub extent: f64,
    /// How far the scroll view is moved from its start, in points.
    pub offset: f64,
    /// How to apply the move: at once without stopping its motion, animated, or at once stopping it.
    pub reason: ScrollReason,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScrollerPlace {
    offset: f64,
    motion: Option<ScrollerMotion>,
}

/// The host contract's rules for an app in an iOS scroll view, without the scroll view.
///
/// The scroll view's layout pass tells it where the scroll view is, and asks it whether to draw and whether the
/// app moved the scroll view. A move the app asked for is never reported back to the app as a move of the scroll
/// view, and a place already reported is not reported again.
#[derive(Debug)]
pub struct ScrollerHost<A: App> {
    app: A,
    state: HostState,
    view: ViewSize,
    renderer: Renderer,
    frame_wanted: bool,
    scroller: ScrollerPlace,
    scroller_change: Option<ScrollerChange>,
    services_to_answer: Vec<RequestId>,
}

impl<A: App> ScrollerHost<A> {
    /// Starts `app` in a view of `view`, in `appearance`, sending it [`HostEventKind::Started`] at `now`.
    pub fn new(app: A, view: ViewSize, appearance: Appearance, now: HostTime) -> Self {
        let state = HostState {
            area: app_area(view),
            abilities: IOS_ABILITIES,
            preferences: preferences(appearance),
        };
        let mut host = Self {
            app,
            state,
            view,
            renderer: Renderer::new(RENDERER_WORKER_THREADS),
            frame_wanted: false,
            scroller: ScrollerPlace {
                offset: 0.0,
                motion: None,
            },
            scroller_change: None,
            services_to_answer: Vec::new(),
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

    /// Whether the host has something to do in the next layout pass: a frame to draw, a move of the scroll view
    /// to hand over or a host service to answer.
    pub const fn wants_layout(&self) -> bool {
        self.frame_wanted || self.scroller_change.is_some() || !self.services_to_answer.is_empty()
    }

    /// Tells the app of a new view size or scale, if either changed.
    pub fn resize(&mut self, view: ViewSize, now: HostTime) {
        if view == self.view {
            return;
        }
        self.view = view;
        self.state.area = app_area(view);
        self.deliver(now, HostEventKind::StateChanged(self.state));
    }

    /// Tells the app the platform's appearance changed, if it did.
    pub fn set_appearance(&mut self, appearance: Appearance, now: HostTime) {
        if appearance == self.state.preferences.appearance {
            return;
        }
        self.state.preferences = preferences(appearance);
        self.deliver(now, HostEventKind::StateChanged(self.state));
    }

    /// Tells the app it is leaving the screen or is back.
    pub fn set_lifecycle(&mut self, lifecycle: Lifecycle, now: HostTime) {
        self.deliver(now, HostEventKind::Lifecycle(lifecycle));
    }

    /// Tells the app where the scroll view is and how it moves, `offset` points from its start, unless that is
    /// where the host last reported it or the app last moved it to, in the same motion.
    pub fn move_scroller(&mut self, offset: f64, motion: ScrollerMotion, now: HostTime) {
        let place = ScrollerPlace {
            offset,
            motion: Some(motion),
        };
        let same_offset = place.offset.total_cmp(&self.scroller.offset).is_eq();
        if same_offset && (self.scroller.motion.is_none() || place.motion == self.scroller.motion) {
            self.scroller.motion = place.motion;
            return;
        }
        self.scroller = place;
        self.deliver(now, HostEventKind::ScrollerMoved { offset, motion });
    }

    /// The move of the scroll view the app asked for since the last call, if any, which the caller applies. Of
    /// several, the last is handed over, at once and stopping any motion if any of them asked that.
    pub fn take_scroller_change(&mut self) -> Option<ScrollerChange> {
        let change = self.scroller_change.take()?;
        self.scroller.offset = change.offset;
        Some(change)
    }

    /// Asks the app for its frame for the screen refresh at `now`.
    pub fn frame(&mut self, now: HostTime) -> Frame {
        self.frame_wanted = false;
        let frame = self.app.draw_frame(FrameRequest { time: now });
        self.take_app_requests();
        frame
    }

    /// Draws a frame into an image of the view's device pixels.
    ///
    /// A frame drawn for an earlier size is drawn as it is, clipped or with nothing beyond it, and never stretched.
    pub fn render(&mut self, frame: &Frame) -> Image {
        self.renderer.draw_at_scale(
            &frame.display_list,
            frame.scale,
            ImageSize {
                width: device_pixels(self.view.width, self.view.scale),
                height: device_pixels(self.view.height, self.view.scale),
            },
        )
    }

    /// Ends a layout pass: answers each host service the app asked for since the last pass. None is offered yet,
    /// so each is unavailable.
    pub fn end_layout_pass(&mut self, now: HostTime) {
        for id in std::mem::take(&mut self.services_to_answer) {
            let result = ServiceResult::Failed(ServiceFailure::Unavailable);
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }

    fn deliver(&mut self, now: HostTime, kind: HostEventKind) -> EventOutcome {
        let outcome = self.app.handle_event(HostEvent { time: now, kind });
        self.take_app_requests();
        outcome
    }

    fn take_app_requests(&mut self) {
        let mut requests = Vec::new();
        self.app.drain_requests(&mut requests);
        for request in requests {
            match request {
                HostRequest::Frame => self.frame_wanted = true,
                HostRequest::Service { id, .. } => self.services_to_answer.push(id),
                HostRequest::SetScroller {
                    extent,
                    offset,
                    reason,
                } => {
                    let jumped_before = self
                        .scroller_change
                        .is_some_and(|change| change.reason == ScrollReason::Jump);
                    self.scroller_change = Some(ScrollerChange {
                        extent,
                        offset,
                        reason: if jumped_before {
                            ScrollReason::Jump
                        } else {
                            reason
                        },
                    });
                }
                HostRequest::WakeAt(_)
                | HostRequest::PointerShape(_)
                | HostRequest::TextInput(_)
                | HostRequest::Close => {}
            }
        }
    }
}

const fn preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
    }
}

fn app_area(view: ViewSize) -> AppArea {
    AppArea {
        size: Size::new(pixels_from_f64(view.width), pixels_from_f64(view.height)),
        scale: Scale(pixels_from_f64(view.scale)),
        covered: view.safe_area,
        keyboard: None,
    }
}

fn device_pixels(points: f64, scale: f64) -> u16 {
    let whole = whole_pixels_at_most(pixels_from_f64((points * scale).round()));
    u16::try_from(whole.max(0)).unwrap_or(u16::MAX)
}
