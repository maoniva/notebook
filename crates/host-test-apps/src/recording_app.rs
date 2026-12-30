use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, AppArea, EventOutcome, Frame, FrameRequest, HeldRow, HeldRowId, HitKind, HostEvent,
    HostEventKind, HostRequest, TextInputDocument, ThreadWaker,
};

type Response = Box<dyn FnMut(&HostEventKind) -> Vec<HostRequest>>;

const SQUARE_COLOUR: Colour = Colour::opaque(200, 40, 40);

/// An app that records every event its host sends it and the time of every frame it draws.
///
/// It answers each event with the requests its response gives, and draws a white app area with a small square at its
/// top left.
pub struct RecordingApp {
    /// Every event the host sent, in order.
    pub events: Vec<HostEvent>,
    /// The host time of every frame drawn, in order.
    pub frame_times: Vec<std::time::Duration>,
    /// The waker the host handed the app, once it has.
    pub thread_waker: Option<ThreadWaker>,
    /// The row it says a finger rests on, or `None`.
    pub held_row: Option<HeldRow>,
    /// What it asks for as it draws its next frame.
    pub requests_in_next_frame: Vec<HostRequest>,
    area: Option<AppArea>,
    response: Response,
    queued: Vec<HostRequest>,
}

impl std::fmt::Debug for RecordingApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingApp")
            .field("events", &self.events)
            .finish_non_exhaustive()
    }
}

impl RecordingApp {
    /// An app answering each event with the requests `response` gives.
    pub fn responding(response: impl FnMut(&HostEventKind) -> Vec<HostRequest> + 'static) -> Self {
        Self {
            events: Vec::new(),
            frame_times: Vec::new(),
            thread_waker: None,
            held_row: None,
            requests_in_next_frame: Vec::new(),
            area: None,
            response: Box::new(response),
            queued: Vec::new(),
        }
    }

    /// The kind of every event the host sent, in order.
    #[must_use]
    pub fn event_kinds(&self) -> Vec<HostEventKind> {
        self.events.iter().map(|event| event.kind.clone()).collect()
    }
}

impl App for RecordingApp {
    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.thread_waker = Some(waker);
    }

    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.area = Some(state.area);
        }
        let requests = (self.response)(&event.kind);
        self.queued.extend(requests);
        self.events.push(event);
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.frame_times.push(request.time.0);
        self.queued.append(&mut self.requests_in_next_frame);
        let area = self.area.unwrap();
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), area.size),
            colour: Colour::WHITE,
        });
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
            colour: SQUARE_COLOUR,
        });
        Frame {
            size: area.size,
            scale: area.scale,
            display_list,
            sheet: None,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _point: Point) -> HitKind {
        HitKind::Background
    }

    fn held_row(&self) -> Option<HeldRow> {
        self.held_row.clone()
    }

    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> {
        self.held_row
            .as_ref()
            .filter(|held| held.id == row)
            .map(|held| held.rect)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.queued);
    }
}
