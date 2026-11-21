use geometry::{Point, Rect, pixels_from_f64, whole_pixels_as_f64, whole_pixels_at_most};
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime, ScrollAxis,
    ScrollBar, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove, ScrollerName,
    Scrolling,
};
use notebook_drawing::ViewportPicture;
use notebook_view::NotebookView;

use super::NotebookApp;
use crate::block_layouts::LayingOut;
use crate::environment::picture;

pub(super) const NOTEBOOK_SCROLLER: ScrollerName = ScrollerName("notebook");

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KnownScroller {
    region: Rect,
    extent: u64,
    scroller_offset: f64,
    viewport_offset: u64,
}

impl KnownScroller {
    const fn of_view(view: &NotebookView, region: Rect, scroller_offset: f64) -> Self {
        Self {
            region,
            extent: view.notebook_height(),
            scroller_offset,
            viewport_offset: view.viewport_offset(),
        }
    }

    pub(super) fn bounce(self, view: &NotebookView) -> i32 {
        let scroller_offset =
            i64::from(whole_pixels_at_most(pixels_from_f64(self.scroller_offset)));
        let last_offset = i64::try_from(
            view.notebook_height()
                .saturating_sub(u64::from(view.viewport_height())),
        )
        .unwrap_or(i64::MAX);
        let past_an_end = if scroller_offset < 0 {
            scroller_offset
        } else {
            scroller_offset.saturating_sub(last_offset).max(0)
        };
        i32::try_from(past_an_end).unwrap_or(0)
    }

    fn moved_with(self, view: &NotebookView, region: Rect) -> Self {
        let viewport_offset_change =
            whole_pixels_as_f64(view.viewport_offset()) - whole_pixels_as_f64(self.viewport_offset);
        Self::of_view(view, region, self.scroller_offset + viewport_offset_change)
    }
}

impl NotebookApp {
    /// How far past an end of the notebook view the last frame was drawn while the host's scroller bounced there, in
    /// whole pixels: below the end when positive, above the start when negative, and 0 otherwise.
    ///
    /// The viewport offset stops at either end, so this is how a script sees the notes drawn moving with a bounce.
    #[must_use]
    pub const fn drawn_bounce(&self) -> i32 {
        self.last_frame.bounce
    }

    pub(super) fn owns_scroller(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.scrolling == Scrolling::HostScroller)
    }

    fn notebook_scroller_region(&self) -> Rect {
        self.host_state.map_or_else(Rect::default, |state| {
            Rect::new(Point::new(0.0, 0.0), state.area.size)
        })
    }

    pub(super) fn bounced_picture(&self, state: HostState) -> ViewportPicture {
        let bounce = self
            .view
            .as_ref()
            .zip(self.scroller.filter(|_| self.owns_scroller()))
            .map_or(0, |(view, scroller)| scroller.bounce(view));
        ViewportPicture {
            bounce,
            ..picture(state)
        }
    }

    pub(super) fn tell_scroller(&mut self) {
        let Some(view) = self.view.as_ref().filter(|_| self.owns_scroller()) else {
            return;
        };
        let move_reason = self
            .scroller_move
            .take()
            .unwrap_or(ScrollerMove::KeepMotion);
        let region = self.notebook_scroller_region();
        let at_viewport =
            KnownScroller::of_view(view, region, whole_pixels_as_f64(view.viewport_offset()));
        let (place, reason) = match self.scroller {
            None => (at_viewport, ScrollerMove::Jump),
            Some(_) if move_reason == ScrollerMove::Jump => (at_viewport, move_reason),
            Some(known) => (known.moved_with(view, region), move_reason),
        };
        if self.scroller.replace(place) == Some(place) {
            return;
        }
        self.requests.push(HostRequest::SetScroller(Scroller {
            name: NOTEBOOK_SCROLLER,
            axis: ScrollAxis::Vertical,
            region: place.region,
            extent: whole_pixels_as_f64(place.extent),
            scroller_offset: place.scroller_offset,
            scroll_bar: ScrollBar::Shown,
            moved: reason,
        }));
    }

    pub(super) fn take_scroller_move(
        &mut self,
        scroller: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        let time = self.last_event_time;
        if !self.owns_scroller() {
            return EventOutcome::Ignored;
        }
        if scroller != NOTEBOOK_SCROLLER {
            let moved = HostEvent {
                time,
                kind: HostEventKind::ScrollerMoved {
                    scroller,
                    scroller_offset,
                    motion,
                },
            };
            return if self.toolbar_takes_scroll(&moved) {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        }
        self.hide_toolbar_for_scroller(motion);
        self.follow_scroller(scroller_offset);
        self.follow_new_note_pull(motion, time)
    }

    fn follow_scroller(&mut self, scroller_offset: f64) {
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let scrolled_before = view.scrolled_distance();
        let bounce_before = self.scroller.map(|scroller| scroller.bounce(view));
        let paper_before = view.paper_above_first_note();
        let scroller_offset_before = self.scroller.map(|scroller| scroller.scroller_offset);
        let offset_in_whole_pixels =
            u64::try_from(whole_pixels_at_most(pixels_from_f64(scroller_offset))).unwrap_or(0);
        view.scroll_to(offset_in_whole_pixels);
        let paper_put_right = paper_before.saturating_sub(view.paper_above_first_note());
        let region = self
            .scroller
            .map_or_else(Rect::default, |scroller| scroller.region);
        let scroller = KnownScroller {
            viewport_offset: view.viewport_offset() + paper_put_right,
            ..KnownScroller::of_view(view, region, scroller_offset)
        };
        self.scroller = Some(scroller);
        if view.scrolled_distance() != scrolled_before
            || bounce_before != Some(scroller.bounce(view))
        {
            self.requests.push(HostRequest::Frame);
        } else if scroller_offset_before != Some(scroller_offset) {
            self.place_input_again_after_a_move_within_a_pixel();
        }
    }
}

impl NotebookApp {
    pub(super) fn scroll(&mut self, scroll: ScrollEvent, time: HostTime) {
        let event = HostEvent {
            time,
            kind: HostEventKind::Scroll(scroll),
        };
        if self.toolbar_takes_scroll(&event) {
            return;
        }
        if scroll.phase != ScrollPhase::FingerStart {
            self.hide_toolbar();
        }
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if self.scrolling.scroll(view, scroll, time) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_momentum(&mut self, time: HostTime) {
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        self.wakes.momentum = None;
        match self.scrolling.follow_momentum(view, time) {
            Some(HostRequest::WakeAt(wake_at)) => self.wakes.momentum = Some(wake_at),
            Some(request) => self.requests.push(request),
            None => {}
        }
    }
}
