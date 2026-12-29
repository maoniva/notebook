use geometry::{Point, Rect, Scale, pixels_from_f64, whole_pixels_as_f64, whole_pixels_at_most};
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime, ScrollAxis,
    ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, ScrollerMotion, ScrollerMove, ScrollerName,
    Scrolling,
};
use interface_kit::{KitScroller, KitScrollerPlace};
use notebook_drawing::ViewportPicture;
use notebook_model::NoteId;
use notebook_view::NotebookView;

use super::NotebookShell;
use crate::block_layouts::LayingOut;
use crate::settings::SCROLL_LINE_IN_TEXT_LINES;

pub(super) const NOTEBOOK_SCROLLER: ScrollerName = ScrollerName("notebook");

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NotebookViewScrolling {
    kit_scroller: KitScroller,
    place: Option<KitScrollerPlace>,
    followed_viewport_offset: Option<u64>,
    note_gone_to: Option<NoteId>,
}

impl Default for NotebookViewScrolling {
    fn default() -> Self {
        Self {
            kit_scroller: KitScroller::new(
                NOTEBOOK_SCROLLER,
                ScrollAxis::Vertical,
                ScrollBar::Shown,
            ),
            place: None,
            followed_viewport_offset: None,
            note_gone_to: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrolledBy {
    Person,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewportMove {
    NeedsFrame,
    WithinADevicePixel,
    None,
}

impl NotebookViewScrolling {
    pub(super) const fn note_gone_to(&self) -> Option<NoteId> {
        self.note_gone_to
    }

    pub(super) const fn remember_note_gone_to(&mut self, note: NoteId) {
        self.note_gone_to = Some(note);
    }

    pub(super) const fn put_back_note_gone_to(&mut self, before: Option<NoteId>) {
        self.note_gone_to = before;
    }

    pub(super) const fn forget_note_gone_to(&mut self) {
        self.note_gone_to = None;
    }

    fn bounce(&self, view: &NotebookView) -> i32 {
        self.bounce_at(self.kit_scroller.offset(), view)
    }

    fn bounce_at(&self, offset: f64, view: &NotebookView) -> i32 {
        if self.followed_viewport_offset.is_none() {
            return 0;
        }
        let scroller_offset = i64::from(whole_pixels_at_most(pixels_from_f64(offset)));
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

    fn scroller_fraction(&self, scale: Scale) -> f32 {
        self.scroller_fraction_at(self.kit_scroller.offset(), scale)
    }

    fn scroller_fraction_at(&self, offset: f64, scale: Scale) -> f32 {
        if self.followed_viewport_offset.is_none() || scale.0 <= 0.0 {
            return 0.0;
        }
        let whole = f64::from(whole_pixels_at_most(pixels_from_f64(offset)));
        let scale = f64::from(scale.0);
        let device_pixels_past_whole =
            whole_pixels_at_most(pixels_from_f64((offset - whole) * scale)).max(0);
        pixels_from_f64((f64::from(device_pixels_past_whole) / scale).min(1.0))
    }
}

impl NotebookShell {
    /// How far past an end of the notebook view the last frame was drawn while the host's scroller bounced there, in
    /// whole pixels: below the end when positive, above the start when negative, and 0 otherwise.
    ///
    /// The viewport offset stops at either end, so this is how a script sees the notes drawn moving with a bounce.
    #[must_use]
    pub const fn drawn_bounce(&self) -> i32 {
        self.last_frame.shift.bounce
    }

    pub(super) fn owns_scroller(&self) -> bool {
        self.host_state_is(|host| host.abilities.scrolling == Scrolling::HostScroller)
    }

    pub(super) fn bounced_picture(&self, state: &HostState) -> ViewportPicture {
        let owned = self.view.as_ref().filter(|_| self.owns_scroller());
        ViewportPicture {
            bounce: owned.map_or(0, |view| self.notebook_view_scrolling.bounce(view)),
            scroller_fraction: self.scroller_fraction(state),
            ..self.picture(state)
        }
    }

    pub(super) fn scroller_fraction(&self, state: &HostState) -> f32 {
        if self.view.is_some() && self.owns_scroller() {
            self.notebook_view_scrolling
                .scroller_fraction(state.area.scale)
        } else {
            0.0
        }
    }

    pub(super) fn distance_past_end(&self) -> u32 {
        self.view.as_ref().map_or(0, |view| {
            u32::try_from(self.notebook_view_scrolling.bounce(view)).unwrap_or(0)
        })
    }

    pub(super) fn notebook_is_scrolling(&self) -> bool {
        self.notebook_view_scrolling.kit_scroller.motion() != ScrollerMotion::Settled
    }

    pub(super) fn notebook_is_dragged(&self) -> bool {
        self.notebook_view_scrolling.kit_scroller.motion() == ScrollerMotion::Dragging
    }

    fn notebook_is_in_momentum(&self) -> bool {
        self.notebook_view_scrolling.kit_scroller.motion() == ScrollerMotion::Decelerating
    }

    pub(super) fn place_notebook_view_scrolling(&mut self) {
        let Some(view) = self.view.as_ref() else {
            return;
        };
        let moved = self
            .scroller_move
            .take()
            .unwrap_or(ScrollerMove::KeepMotion);
        let region = self.notebook_scroller_region();
        let place = KitScrollerPlace {
            region,
            content_length: whole_pixels_as_f64(view.notebook_height()),
            line_length: self.notebook_scroll_line_length(),
        };
        let viewport_offset = view.viewport_offset();
        let scrolling = &mut self.notebook_view_scrolling;
        let place_changed = scrolling.place != Some(place);
        let at_viewport = whole_pixels_as_f64(viewport_offset);
        let offset = scrolling.kit_scroller.offset();
        let moved_to = match scrolling.followed_viewport_offset {
            None => Some((at_viewport, ScrollerMove::Jump)),
            Some(_) if moved == ScrollerMove::Jump => (place_changed
                || offset.total_cmp(&at_viewport).is_ne())
            .then_some((at_viewport, moved)),
            Some(followed) => {
                let change = at_viewport - whole_pixels_as_f64(followed);
                (change != 0.0 || (place_changed && moved != ScrollerMove::KeepMotion))
                    .then_some((offset + change, moved))
            }
        };
        scrolling.place = Some(place);
        scrolling.kit_scroller.place(place);
        if let Some((offset, moved)) = moved_to {
            scrolling.kit_scroller.move_to(offset, moved);
        }
        scrolling.followed_viewport_offset = Some(viewport_offset);
    }

    pub(super) fn drain_notebook_scroll_requests(&mut self) {
        self.keep_notebook_scroller_beside_the_note_list();
        let kit_scroller = &mut self.notebook_view_scrolling.kit_scroller;
        kit_scroller.drain_requests(&mut self.requests);
        self.wakes.momentum = kit_scroller.wake_at();
    }

    fn keep_notebook_scroller_beside_the_note_list(&mut self) {
        let region = self.notebook_scroller_region();
        let scrolling = &mut self.notebook_view_scrolling;
        if let Some(place) = &mut scrolling.place
            && place.region != region
            && only_leading_edge_moved(place.region, region)
        {
            place.region = region;
            scrolling.kit_scroller.place(*place);
        }
    }

    pub(super) fn wake_notebook_scroller(&mut self, time: HostTime) -> bool {
        let wake = HostEvent {
            time,
            kind: HostEventKind::Wake,
        };
        self.notebook_view_scrolling
            .kit_scroller
            .handle_event(&wake)
            .taken
    }

    pub(super) fn take_scroller_move(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if matches!(event.kind, HostEventKind::Wake) {
            return None;
        }
        self.notebook_view_scroller_takes(event)
    }

    fn notebook_view_scroller_takes(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let offset_before = self.notebook_view_scrolling.kit_scroller.offset();
        let motion_before = self.notebook_view_scrolling.kit_scroller.motion();
        let response = self
            .notebook_view_scrolling
            .kit_scroller
            .handle_event(event);
        if !response.taken {
            return None;
        }
        let motion = self.notebook_view_scrolling.kit_scroller.motion();
        let ends_a_reveal =
            motion_before == ScrollerMotion::Animating && motion == ScrollerMotion::Settled;
        let scrolled_by =
            if motion == ScrollerMotion::Animating || ends_a_reveal || response.only_rounded {
                ScrolledBy::App
            } else {
                ScrolledBy::Person
            };
        self.hide_toolbar_for_scroller(motion);
        if matches!(
            motion,
            ScrollerMotion::Dragging | ScrollerMotion::Decelerating
        ) {
            self.rest_chrome_for_scroll(event.time);
        }
        self.follow_notebook_view_scrolling(offset_before, scrolled_by);
        self.ask_for_a_frame_while_text_eases();
        Some(self.follow_new_note_pull(motion, event.time))
    }

    pub(super) fn offer_scroll_to_notebook_view_then_sidebars(
        &mut self,
        scroll: ScrollEvent,
        time: HostTime,
    ) {
        let event = HostEvent {
            time,
            kind: HostEventKind::Scroll(scroll),
        };
        if scroll.phase != ScrollPhase::FingerStart && !self.scroll_may_be_a_swipe(&scroll) {
            self.hide_toolbar();
            self.rest_chrome_for_scroll(time);
        }
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        self.place_notebook_view_scrolling();
        let offset_before = self.notebook_view_scrolling.kit_scroller.offset();
        let response = self
            .notebook_view_scrolling
            .kit_scroller
            .handle_event(&event);
        if response.moved {
            self.follow_notebook_view_scrolling(offset_before, ScrolledBy::Person);
        } else if response.taken && wheel_goes_down(&scroll) {
            self.forget_note_gone_to_when_pushed_past_end();
        }
        if !response.taken {
            let line_length = self.notebook_scroll_line_length();
            self.sidebars_take_scroll(&scroll, line_length, time);
        }
    }

    fn forget_note_gone_to_when_pushed_past_end(&mut self) {
        let is_at_end = self
            .view
            .as_ref()
            .is_some_and(|view| view.viewport_bottom() >= view.notebook_height());
        if is_at_end && self.notebook_view_scrolling.note_gone_to().is_some() {
            self.notebook_view_scrolling.forget_note_gone_to();
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn notebook_scroll_line_length(&self) -> f32 {
        f32::from(self.body_line_height()) * f32::from(SCROLL_LINE_IN_TEXT_LINES)
    }

    pub(super) fn advance_notebook_view_scrolling(&mut self, time: HostTime) {
        if !self.notebook_is_in_momentum() {
            return;
        }
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        self.place_notebook_view_scrolling();
        let offset_before = self.notebook_view_scrolling.kit_scroller.offset();
        self.notebook_view_scrolling.kit_scroller.advance(time);
        let _ = self.move_viewport_with_notebook_view_scrolling(offset_before, ScrolledBy::Person);
    }

    pub(super) fn ease_text(&mut self, time: HostTime) {
        let dragged = self.notebook_is_dragged();
        if let Some(view) = self.view.as_mut()
            && self.easing_text.advance(view, dragged, time)
        {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(crate) fn follow_finger_with_easing_text(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && self.easing_text.follow_finger(pointer)
        {
            self.ask_for_a_frame_while_text_eases();
        }
    }

    pub(super) fn ask_for_a_frame_while_text_eases(&mut self) {
        if !self.easing_text.is_over() {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn follow_notebook_view_scrolling(&mut self, offset_before: f64, scrolled_by: ScrolledBy) {
        match self.move_viewport_with_notebook_view_scrolling(offset_before, scrolled_by) {
            ViewportMove::NeedsFrame => self.requests.push(HostRequest::Frame),
            ViewportMove::WithinADevicePixel => {
                self.place_input_again_after_a_move_within_a_device_pixel();
            }
            ViewportMove::None => {}
        }
    }

    fn move_viewport_with_notebook_view_scrolling(
        &mut self,
        offset_before: f64,
        scrolled_by: ScrolledBy,
    ) -> ViewportMove {
        let scroller_offset = self.notebook_view_scrolling.kit_scroller.offset();
        if scroller_offset.total_cmp(&offset_before).is_ne() {
            self.drop_spelling_menu_awaited_at_a_scroll();
        }
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let scale = self
            .host_state
            .as_ref()
            .map_or(Scale(1.0), |state| state.area.scale);
        let fraction_before = self
            .notebook_view_scrolling
            .scroller_fraction_at(offset_before, scale);
        let Some(view) = self.view.as_mut() else {
            return ViewportMove::None;
        };
        let bounce_before = self.notebook_view_scrolling.bounce_at(offset_before, view);
        let scrolled_before = view.scrolled_distance();
        let paper_before = view.paper_above_first_note();
        let offset_in_whole_pixels =
            u64::try_from(whole_pixels_at_most(pixels_from_f64(scroller_offset))).unwrap_or(0);
        view.scroll_to(offset_in_whole_pixels);
        let paper_put_right = paper_before.saturating_sub(view.paper_above_first_note());
        let scrolled = view.scrolled_distance() != scrolled_before;
        self.notebook_view_scrolling.followed_viewport_offset =
            Some(view.viewport_offset() + paper_put_right);
        let bounce = self.notebook_view_scrolling.bounce(view);
        if scrolled_by == ScrolledBy::Person && (scrolled || bounce > 0) {
            self.notebook_view_scrolling.forget_note_gone_to();
        }
        let fraction_moved = fraction_before
            .total_cmp(&self.notebook_view_scrolling.scroller_fraction(scale))
            .is_ne();
        if scrolled || bounce_before != bounce || fraction_moved {
            ViewportMove::NeedsFrame
        } else if offset_before.total_cmp(&scroller_offset).is_ne() {
            ViewportMove::WithinADevicePixel
        } else {
            ViewportMove::None
        }
    }
}

fn wheel_goes_down(scroll: &ScrollEvent) -> bool {
    let (ScrollDelta::Lines(delta) | ScrollDelta::Pixels(delta)) = scroll.delta;
    delta.y > 0.0
}

fn only_leading_edge_moved(from: Rect, to: Rect) -> bool {
    trailing_corners(from) == trailing_corners(to)
}

fn trailing_corners(region: Rect) -> [Point; 2] {
    let trailing = region.origin.x + region.size.width;
    [
        Point::new(trailing, region.origin.y),
        Point::new(trailing, region.origin.y + region.size.height),
    ]
}
