use drawing::DisplayList;
use geometry::{Point, Rect, Scale, Size, pixels_from_f64};
use host_contract::{
    App, ComposingClause, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent,
    HostEventKind, HostRequest, InputOffset, InputRange, InputSelection, RangeRect, ScrollerName,
    TextDirection, TextInputDocument, TextUnit, WritingDirection,
};

const CHARACTER_WIDTH: f32 = 10.0;
const LINE_HEIGHT: f32 = 20.0;

type Response = Box<dyn FnMut(&HostEventKind) -> Vec<HostRequest>>;

/// An app whose text input document is one line of text, each character 10 points wide, which records the events
/// it is sent and answers each with the requests its response gives.
pub struct DocumentApp {
    /// The one line of text.
    pub text: String,
    /// The selection in the text.
    pub selection: InputSelection,
    /// Each selection the host set, in order, one that changed nothing too.
    pub selections_set: Vec<InputSelection>,
    /// The range being composed, if there is one.
    pub composing: Option<InputRange>,
    /// Every event the host sent, in order.
    pub events: Vec<HostEventKind>,
    /// What every point of the app area is.
    pub hit_kind: HitKind,
    /// Whether the document has a step to undo.
    pub has_step_to_undo: bool,
    /// Whether the document has a step to redo.
    pub has_step_to_redo: bool,
    takes_keys_before_text_input: bool,
    event_outcome: EventOutcome,
    response: Response,
    queued: Vec<HostRequest>,
    text_top: f32,
    scrolls_with: Option<ScrollerName>,
    scrolled: f32,
    /// The clauses of the composing text the host last set.
    pub clauses: Vec<ComposingClause>,
    /// Each text the host put in as an undo step of its own, in order.
    pub put_in_as_own_steps: Vec<String>,
}

impl std::fmt::Debug for DocumentApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentApp")
            .field("text", &self.text)
            .field("selection", &self.selection)
            .finish_non_exhaustive()
    }
}

impl DocumentApp {
    /// An app holding `text` with the selection between the byte offsets `selection`, answering no event.
    #[must_use]
    pub fn holding(text: &str, selection: (usize, usize)) -> Self {
        Self {
            text: text.to_owned(),
            selection: InputSelection {
                anchor: InputOffset(selection.0),
                head: InputOffset(selection.1),
            },
            selections_set: Vec::new(),
            composing: None,
            events: Vec::new(),
            hit_kind: HitKind::Text,
            has_step_to_undo: false,
            has_step_to_redo: false,
            takes_keys_before_text_input: false,
            event_outcome: EventOutcome::Handled,
            response: Box::new(|_| Vec::new()),
            queued: Vec::new(),
            text_top: 0.0,
            scrolls_with: None,
            scrolled: 0.0,
            clauses: Vec::new(),
            put_in_as_own_steps: Vec::new(),
        }
    }

    /// The same app, answering each event with the requests `response` gives.
    #[must_use]
    pub fn responding(
        mut self,
        response: impl FnMut(&HostEventKind) -> Vec<HostRequest> + 'static,
    ) -> Self {
        self.response = Box::new(response);
        self
    }

    /// The same app, with something over its text that takes the keys that type before the text input system does.
    #[must_use]
    pub const fn taking_keys_before_text_input(mut self) -> Self {
        self.takes_keys_before_text_input = true;
        self
    }

    /// The same app, ignoring every event it is sent.
    #[must_use]
    pub const fn ignoring_events(mut self) -> Self {
        self.event_outcome = EventOutcome::Ignored;
        self
    }

    /// The same app, its text `text_top` points down the app area while `scroller` is at its start, and scrolling with
    /// it.
    #[must_use]
    pub const fn scrolling_with(mut self, scroller: ScrollerName, text_top: f32) -> Self {
        self.scrolls_with = Some(scroller);
        self.text_top = text_top;
        self
    }

    /// The same app, composing the text between the byte offsets `range`.
    #[must_use]
    pub const fn composing(mut self, range: (usize, usize)) -> Self {
        self.composing = Some(InputRange {
            start: InputOffset(range.0),
            end: InputOffset(range.1),
        });
        self
    }

    /// The selection's anchor and head, as byte offsets.
    #[must_use]
    pub const fn selection_bytes(&self) -> (usize, usize) {
        (self.selection.anchor.0, self.selection.head.0)
    }

    /// The start and end of the composing range, as byte offsets.
    #[must_use]
    pub fn composing_bytes(&self) -> Option<(usize, usize)> {
        self.composing.map(|range| (range.start.0, range.end.0))
    }

    fn x_at(&self, offset: InputOffset) -> f32 {
        let characters = self.text[..offset.0.min(self.text.len())].chars().count();
        CHARACTER_WIDTH * f32::from(u16::try_from(characters).unwrap())
    }

    fn rect_between(&self, start: InputOffset, end: InputOffset) -> Rect {
        let left = self.x_at(start);
        Rect::new(
            Point::new(left, self.text_top - self.scrolled),
            Size::new(self.x_at(end) - left, LINE_HEIGHT),
        )
    }
}

impl App for DocumentApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::ScrollerMoved {
            scroller,
            scroller_offset,
            ..
        } = &event.kind
            && self.scrolls_with == Some(*scroller)
        {
            self.scrolled = pixels_from_f64(*scroller_offset);
        }
        let requests = (self.response)(&event.kind);
        self.queued.extend(requests);
        self.events.push(event.kind);
        self.event_outcome
    }

    fn draw_frame(&mut self, _request: FrameRequest) -> Frame {
        Frame {
            size: Size::new(375.0, 812.0),
            scale: Scale(3.0),
            display_list: DisplayList::new(),
            sheet: None,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        Some(self)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.takes_keys_before_text_input
    }

    fn hit_kind(&self, _point: Point) -> HitKind {
        self.hit_kind
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.queued);
    }
}

impl TextInputDocument for DocumentApp {
    fn text_len(&self) -> InputOffset {
        InputOffset(self.text.len())
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.text[range.start.0..range.end.0].to_owned()
    }

    fn selection(&self) -> InputSelection {
        self.selection
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.composing
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        vec![RangeRect {
            range,
            rect: self.rect_between(range.start, range.end),
        }]
    }

    fn character_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        Rect::new(
            Point::new(self.x_at(offset), self.text_top - self.scrolled),
            Size::new(2.0, LINE_HEIGHT),
        )
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        let characters = (point.x / CHARACTER_WIDTH).round().max(0.0);
        self.text
            .char_indices()
            .map(|(start, _)| start)
            .zip(0_u16..)
            .find(|(_, index)| f32::from(*index) >= characters)
            .map_or(InputOffset(self.text.len()), |(start, _)| {
                InputOffset(start)
            })
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        _unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        match direction {
            TextDirection::Forward => self.text[offset.0..]
                .chars()
                .next()
                .map(|character| InputOffset(offset.0 + character.len_utf8())),
            TextDirection::Backward => self.text[..offset.0]
                .chars()
                .next_back()
                .map(|character| InputOffset(offset.0 - character.len_utf8())),
        }
    }

    fn writing_direction(&self, _offset: InputOffset) -> WritingDirection {
        WritingDirection::LeftToRight
    }

    fn has_step_to_undo(&self) -> bool {
        self.has_step_to_undo
    }

    fn has_step_to_redo(&self) -> bool {
        self.has_step_to_redo
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.text.replace_range(range.start.0..range.end.0, text);
        let caret = InputOffset(range.start.0 + text.len());
        self.selection = InputSelection {
            anchor: caret,
            head: caret,
        };
        self.composing = None;
    }

    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) {
        self.replace_range(range, text);
        self.put_in_as_own_steps.push(text.to_owned());
    }

    fn set_composing(&mut self, composition: Composition) {
        self.clauses.clone_from(&composition.clauses);
        let range = composition.range;
        self.text
            .replace_range(range.start.0..range.end.0, &composition.text);
        let start = range.start.0;
        self.composing = (!composition.text.is_empty()).then_some(InputRange {
            start: range.start,
            end: InputOffset(start + composition.text.len()),
        });
        self.selection = InputSelection {
            anchor: InputOffset(start + composition.selection_in_text.start.0),
            head: InputOffset(start + composition.selection_in_text.end.0),
        };
    }

    fn end_composing(&mut self) {
        self.composing = None;
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.selection = selection;
        self.selections_set.push(selection);
    }
}
