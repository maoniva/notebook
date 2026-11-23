use geometry::pixels_from_f64;
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent, PointerPhase, ScrollerMove,
    ScrollerName,
};
use interface_kit::{ScrollPlace, ScrollResponse};

use crate::Toolbar;

/// The name of the scroller of the toolbar's row.
pub const TOOLBAR_ROW_SCROLLER: ScrollerName = ScrollerName("toolbar row");

impl Toolbar {
    /// Follows an event that may scroll the row: a move of the row's scroller, or, where the app makes the
    /// momentum, scrolling input over the bar that is mostly sideways and the wake its momentum asked for. Says
    /// whether the row took it and whether it moved.
    pub fn handle_scroll_event(&mut self, event: &HostEvent) -> ScrollResponse {
        let response = self.row_scroll.handle_event(event);
        self.follow_row_scroll();
        response
    }

    /// Moves the row's own momentum and the slide of the headings' raised fill on to `time`, the time of the frame
    /// about to be drawn.
    pub fn advance(&mut self, time: HostTime) {
        self.row.advance(time);
        self.row_scroll.advance(time);
        self.follow_row_scroll();
    }

    /// When the row's own momentum next moves it a whole pixel, while that is further than a refresh away: a wake for
    /// the app to ask the host for, along with its own. The [`host_contract::HostEventKind::Wake`] it brings goes to
    /// [`Self::handle_scroll_event`].
    #[must_use]
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.row_scroll.wake_at()
    }

    /// The requests the row's scrolling has for the host: its scroller, set or removed, and a frame while its own
    /// momentum moves it.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.row_scroll.drain_requests(requests);
    }

    /// The row stops taking scrolls and its scroller is removed, keeping how far it is scrolled, as while the toolbar
    /// is not drawn, until it is placed again.
    pub const fn stop_scrolling(&mut self) {
        self.row_scroll.hide();
    }

    pub(crate) fn place_row_scroll(&mut self) {
        self.row_scroll.place(ScrollPlace {
            region: self.row.rect(),
            content_length: f64::from(self.row.content_width()),
            line_length: f32::from(self.theme.sizes.control_size),
        });
        self.follow_row_scroll();
    }

    pub(crate) fn scroll_row_to_leading_end(&mut self) {
        self.row_scroll.move_to(0.0, ScrollerMove::Jump);
        self.follow_row_scroll();
    }

    pub(crate) fn take_pointer_for_row_scroll(
        &mut self,
        event: &PointerEvent,
        time: HostTime,
    ) -> bool {
        let response = self.row_scroll.handle_event(&HostEvent {
            time,
            kind: HostEventKind::Pointer(*event),
        });
        if !response.taken {
            return false;
        }
        self.row.handle_pointer(&PointerEvent {
            phase: PointerPhase::Cancel,
            button: None,
            ..*event
        });
        self.follow_row_scroll();
        true
    }

    fn follow_row_scroll(&mut self) {
        self.row
            .set_scroll_offset(pixels_from_f64(self.row_scroll.offset()));
    }
}
