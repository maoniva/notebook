use std::time::Duration;

use host_contract::{
    App, EventOutcome, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerName,
};
use objc2_core_graphics::CGScrollEventUnit;

use super::super::scroll_playing::send_scroll_event;
use super::DrivenWindow;
use host_macos::ScrollEventPhase;
use host_shared::WheelDelta;

const SCROLL_SETTLING_TURN: Duration = Duration::from_millis(20);
const SCROLL_SETTLING_TURNS: usize = 50;
use host_apple::ScrollViewPlace;

impl<A: App> DrivenWindow<A> {
    /// Puts the scroll view `scroller_offset` points from its start, moving as `motion` says, as the platform's scrolling
    /// would, and tells the app where it went as the host's layout pass does. Gives what the app answered.
    ///
    /// Outside a live scroll the clip view holds its bounds inside the document, so an offset past an end puts the
    /// scroll view at that end (`docs/not-yet.md`).
    pub fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        let scroll_view = if self.views.scroll_view_scroller == Some(name) {
            &*self.views.scroll_view
        } else if let Some(child) = self.views.children.scroll_view(name) {
            child.scroll_view()
        } else {
            return EventOutcome::Ignored;
        };
        scroll_view.drive_to(scroller_offset, motion);
        let place = ScrollViewPlace {
            scroller: name,
            scroller_offset: scroll_view.scroller_offset(),
            motion,
        };
        self.host.move_scroller(place, self.time)
    }

    /// The scrollers that live, each with where its scroll view is, as its offset and the length that scrolls, in
    /// points.
    pub fn scrollers(&self) -> Vec<Scroller> {
        self.host
            .scrollers()
            .into_iter()
            .filter_map(|scroller| {
                let scroll_view = if self.views.scroll_view_scroller == Some(scroller.name) {
                    &*self.views.scroll_view
                } else {
                    self.views
                        .children
                        .scroll_view(scroller.name)?
                        .scroll_view()
                };
                Some(Scroller {
                    scroller_offset: scroll_view.scroller_offset(),
                    extent: scroll_view.extent(),
                    ..scroller
                })
            })
            .collect()
    }

    /// Sends the scroll view under the mouse a scroll event of the platform's, made in process: lines from a wheel
    /// that clicks, or points from a trackpad, where `delta` is in device pixels. The scroll view moves as the
    /// platform would move it, a child handing what is across its axis to the window's scroll view, on the event
    /// loop, which this turns until the scroll views stop moving; the app hears of the move at the next refresh. What
    /// the window's scroll view leaves to the app across its axis, such as a sideways swipe, is passed on at once, and
    /// this gives what the app answered; otherwise `Ignored`. It is passed on where the driven mouse is, since an event
    /// made in process lies where the person's own mouse does.
    pub fn turn_wheel(&mut self, delta: WheelDelta, phase: ScrollPhase) -> EventOutcome {
        let scale = f64::from(self.host.state().area.scale.0);
        let (unit, delta) = match delta {
            WheelDelta::Lines { x, y } => (CGScrollEventUnit::Line, (f64::from(x), f64::from(y))),
            WheelDelta::DevicePixels { x, y } => (CGScrollEventUnit::Pixel, (x / scale, y / scale)),
        };
        let gesture = match phase {
            ScrollPhase::Wheel => ScrollEventPhase::Absent,
            ScrollPhase::FingerStart => ScrollEventPhase::Began,
            ScrollPhase::FingerMove => ScrollEventPhase::Changed,
            ScrollPhase::FingerEnd => ScrollEventPhase::Ended,
        };
        let scroll_view = self
            .views
            .children
            .scroll_view_at(self.taking.pointer)
            .map_or(&*self.views.scroll_view, |child| child.scroll_view());
        send_scroll_event(scroll_view, unit, delta, gesture);
        self.turn_event_loop_until_scrollers_rest();
        let mut outcome = EventOutcome::Ignored;
        for scroll in self.views.scroll_view.take_passed_on() {
            let scroll_under_the_mouse = ScrollEvent {
                position: self.taking.pointer,
                ..scroll
            };
            if self.host.pass_on_scroll(scroll_under_the_mouse, self.time) == EventOutcome::Handled
            {
                outcome = EventOutcome::Handled;
            }
        }
        outcome
    }

    fn turn_event_loop_until_scrollers_rest(&mut self) {
        let mut before = self.scrollers();
        for _ in 0..SCROLL_SETTLING_TURNS {
            let _ = self.turn_event_loop(SCROLL_SETTLING_TURN);
            let now = self.scrollers();
            if now == before {
                return;
            }
            before = now;
        }
    }
}
