use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    App, AppArea, ComposingClause, Composition, EventOutcome, Frame, FrameRequest, HeldRow,
    HitKind, HostEvent, HostEventKind, HostRequest, InputChanges, InputOffset, InputRange,
    InputSelection, RangeRect, TextDirection, TextInputDocument, TextInputRequest, TextUnit,
    ThreadWaker, WritingDirection,
};

type Response = Box<dyn FnMut(&HostEventKind) -> Vec<HostRequest>>;

pub struct RecordingApp {
    pub events: Vec<HostEvent>,
    pub frame_request_times: Vec<std::time::Duration>,
    pub document: Option<PlainDocument>,
    pub requests_from_draw_frame: Vec<HostRequest>,
    pub thread_waker: Option<ThreadWaker>,
    pub wakes_in_event: Option<fn(&HostEventKind) -> bool>,
    pub hit_kind_everywhere: Option<HitKind>,
    pub held_row: Option<HeldRow>,
    started_area: Option<AppArea>,
    response: Response,
    queued: Vec<HostRequest>,
}

impl RecordingApp {
    pub fn new() -> Self {
        Self::responding(|_| Vec::new())
    }

    pub fn responding(response: impl FnMut(&HostEventKind) -> Vec<HostRequest> + 'static) -> Self {
        Self {
            events: Vec::new(),
            frame_request_times: Vec::new(),
            document: None,
            requests_from_draw_frame: Vec::new(),
            thread_waker: None,
            wakes_in_event: None,
            hit_kind_everywhere: None,
            held_row: None,
            started_area: None,
            response: Box::new(response),
            queued: Vec::new(),
        }
    }

    pub fn with_document(mut self, text: &str, selection: InputSelection) -> Self {
        self.document = Some(PlainDocument {
            text: text.to_owned(),
            selection,
            composition: None,
            reports_its_changes: false,
            reported: Vec::new(),
        });
        self
    }

    pub const fn reporting_document_changes(mut self) -> Self {
        if let Some(document) = self.document.as_mut() {
            document.reports_its_changes = true;
        }
        self
    }

    pub fn event_kinds(&self) -> Vec<HostEventKind> {
        self.events.iter().map(|event| event.kind.clone()).collect()
    }

    pub const fn document(&self) -> &PlainDocument {
        self.document.as_ref().unwrap()
    }
}

impl App for RecordingApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) = &event.kind {
            self.started_area = Some(state.area);
        }
        if let (Some(waker), Some(wakes)) = (&self.thread_waker, self.wakes_in_event)
            && wakes(&event.kind)
        {
            waker.wake();
        }
        let requests = (self.response)(&event.kind);
        self.queued.extend(requests);
        self.events.push(event);
        EventOutcome::Ignored
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.frame_request_times.push(request.time.0);
        self.queued.extend(self.requests_from_draw_frame.clone());
        let area = self.started_area.unwrap();
        Frame {
            size: area.size,
            scale: area.scale,
            display_list: DisplayList::new(),
            sheet: None,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.document
            .as_mut()
            .map(|document| document as &mut dyn TextInputDocument)
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        if let Some(kind) = self.hit_kind_everywhere {
            return kind;
        }
        if point.y < 20.0 {
            HitKind::Control
        } else {
            HitKind::Text
        }
    }

    fn held_row(&self) -> Option<HeldRow> {
        self.held_row.clone()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        assert!(
            self.events.is_empty(),
            "the waker came after the first event"
        );
        self.thread_waker = Some(waker);
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.queued);
        if let Some(document) = self.document.as_mut() {
            requests.append(&mut document.reported);
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct PlainDocument {
    pub text: String,
    pub selection: InputSelection,
    pub composition: Option<Composition>,
    pub reports_its_changes: bool,
    pub reported: Vec<HostRequest>,
}

impl PlainDocument {
    fn clamped(&self, offset: InputOffset) -> InputOffset {
        let mut clamped = offset.0.min(self.text.len());
        while !self.text.is_char_boundary(clamped) {
            clamped -= 1;
        }
        InputOffset(clamped)
    }

    fn replace(&mut self, range: InputRange, text: &str) -> InputRange {
        let start = self.clamped(range.start);
        let end = self.clamped(range.end);
        self.text.replace_range(start.0..end.0, text);
        InputRange {
            start,
            end: InputOffset(start.0 + text.len()),
        }
    }
}

impl TextInputDocument for PlainDocument {
    fn text_len(&self) -> InputOffset {
        InputOffset(self.text.len())
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.text[self.clamped(range.start).0..self.clamped(range.end).0].to_owned()
    }

    fn selection(&self) -> InputSelection {
        self.selection
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.composition
            .as_ref()
            .map(|composition| composition.range)
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        vec![RangeRect {
            range,
            rect: Rect::default(),
        }]
    }

    fn character_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn caret_rect(&self, _offset: InputOffset) -> Rect {
        Rect::default()
    }

    fn offset_at_point(&self, _point: Point) -> InputOffset {
        self.selection.head
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        _unit: TextUnit,
        _direction: TextDirection,
    ) -> Option<InputOffset> {
        Some(offset)
    }

    fn writing_direction(&self, _offset: InputOffset) -> WritingDirection {
        WritingDirection::LeftToRight
    }

    fn has_step_to_undo(&self) -> bool {
        false
    }

    fn has_step_to_redo(&self) -> bool {
        false
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        let replaced = self.replace(range, text);
        self.composition = None;
        self.selection = InputSelection {
            anchor: replaced.end,
            head: replaced.end,
        };
        if self.reports_its_changes {
            self.reported
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text: true,
                        selection: true,
                        geometry: false,
                    },
                )));
        }
    }

    fn set_composing(&mut self, composition: Composition) {
        let replaced = self.replace(composition.range, &composition.text);
        let start = replaced.start.0;
        self.selection = InputSelection {
            anchor: InputOffset(start + composition.selection_in_text.start.0),
            head: InputOffset(start + composition.selection_in_text.end.0),
        };
        self.composition = (!composition.text.is_empty()).then_some(Composition {
            range: replaced,
            ..composition
        });
    }

    fn end_composing(&mut self) {
        self.composition = None;
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.selection = InputSelection {
            anchor: self.clamped(selection.anchor),
            head: self.clamped(selection.head),
        };
    }
}

pub const fn caret(offset: usize) -> InputSelection {
    InputSelection {
        anchor: InputOffset(offset),
        head: InputOffset(offset),
    }
}

pub const fn range(start: usize, end: usize) -> InputRange {
    InputRange {
        start: InputOffset(start),
        end: InputOffset(end),
    }
}

pub const fn active_clause(start: usize, end: usize) -> ComposingClause {
    ComposingClause {
        range: range(start, end),
        active: true,
    }
}
