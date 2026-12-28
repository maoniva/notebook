use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Capitalize, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent,
    HostEventKind, HostRequest, HostTime, InputChanges, InputContentType, InputOffset, InputRange,
    InputSelection, Key, NamedKey, RangeRect, ReturnKey, TextDirection, TextInputDocument,
    TextInputRequest, TextUnit, WritingDirection,
};
use host_linux::{
    InputMethodEvent, InputMethodRequest, InputMethodState, KeyPress, MOST_SURROUNDING_TEXT_BYTES,
    SurfaceSize, SurroundingText, WindowHost,
};

const AT_START: HostTime = HostTime(Duration::ZERO);

const SURFACE: SurfaceSize = SurfaceSize {
    width: 800,
    height: 600,
    scale_factor: 1.0,
};

const NOTE_TEXT: InputContentType = InputContentType {
    multiline: true,
    autocorrect: true,
    spellcheck: true,
    capitalize: Capitalize::Sentences,
    return_key: ReturnKey::NewLine,
};

struct ComposingApp {
    text: String,
    selection: InputSelection,
    composing: Option<InputRange>,
    calls: Vec<String>,
    requests: Vec<HostRequest>,
}

impl ComposingApp {
    fn new(text: &str) -> Self {
        let end = InputOffset(text.len());
        Self {
            text: text.to_owned(),
            selection: InputSelection {
                anchor: end,
                head: end,
            },
            composing: None,
            calls: Vec::new(),
            requests: vec![HostRequest::TextInput(TextInputRequest::Start {
                content_type: NOTE_TEXT,
                scroller: None,
            })],
        }
    }

    fn replace(&mut self, range: InputRange, text: &str) {
        self.text.replace_range(range.start.0..range.end.0, text);
        let caret = InputOffset(range.start.0 + text.len());
        self.selection = InputSelection {
            anchor: caret,
            head: caret,
        };
    }
}

impl App for ComposingApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        let HostEventKind::Key(key) = event.kind else {
            return EventOutcome::Ignored;
        };
        let request = match key.key {
            Key::Named(NamedKey::Escape) => TextInputRequest::EndComposing,
            Key::Named(NamedKey::Tab) => {
                self.selection = InputSelection::default();
                TextInputRequest::Changed(InputChanges {
                    text: false,
                    selection: true,
                    geometry: false,
                })
            }
            _ => return EventOutcome::Ignored,
        };
        self.requests.push(HostRequest::TextInput(request));
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, _request: FrameRequest) -> Frame {
        Frame {
            size: Size::new(800.0, 600.0),
            scale: geometry::Scale(1.0),
            display_list: DisplayList::default(),
            sheet: None,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        Some(self)
    }

    fn hit_kind(&self, _point: Point) -> HitKind {
        HitKind::Text
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }
}

impl TextInputDocument for ComposingApp {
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

    fn line_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn character_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        let x = u16::try_from(offset.0 * 10).unwrap_or(u16::MAX);
        Rect::new(Point::new(f32::from(x), 200.0), Size::new(2.0, 20.0))
    }

    fn offset_at_point(&self, _point: Point) -> InputOffset {
        InputOffset(0)
    }

    fn unit_boundary(
        &self,
        _offset: InputOffset,
        _unit: TextUnit,
        _direction: TextDirection,
    ) -> Option<InputOffset> {
        None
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
        self.calls.push(format!(
            "replace_range({}..{}, {text:?})",
            range.start.0, range.end.0
        ));
        self.replace(range, text);
        self.composing = None;
    }

    fn set_composing(&mut self, composition: Composition) {
        let range = composition.range;
        self.calls.push(format!(
            "set_composing({}..{}, {:?}, {}..{})",
            range.start.0,
            range.end.0,
            composition.text,
            composition.selection_in_text.start.0,
            composition.selection_in_text.end.0
        ));
        if composition.text.is_empty() && self.composing.is_none() {
            return;
        }
        self.replace(range, &composition.text);
        let start = range.start.0;
        self.composing = (!composition.text.is_empty()).then_some(InputRange {
            start: InputOffset(start),
            end: InputOffset(start + composition.text.len()),
        });
        self.selection = InputSelection {
            anchor: InputOffset(start + composition.selection_in_text.start.0),
            head: InputOffset(start + composition.selection_in_text.end.0),
        };
    }

    fn end_composing(&mut self) {
        self.calls.push("end_composing".to_owned());
        self.composing = None;
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.selection = selection;
    }
}

fn preedit(text: &str, selection: Option<(usize, usize)>) -> InputMethodEvent {
    InputMethodEvent::Preedit {
        text: text.to_owned(),
        selection,
    }
}

fn state(text: &str, cursor: usize, caret_x: f32) -> InputMethodState {
    InputMethodState {
        content_type: NOTE_TEXT,
        surrounding_text: SurroundingText {
            text: text.to_owned(),
            head: cursor,
            anchor: cursor,
        },
        caret_area: Rect::new(Point::new(caret_x, 200.0), Size::new(2.0, 20.0)),
    }
}

const fn press(key: NamedKey) -> KeyPress {
    KeyPress {
        key: Key::Named(key),
        text: None,
        repeat: false,
    }
}

#[test]
fn text_input_starting_enables_the_input_method_with_the_text_around_the_caret() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);

    assert_eq!(
        host.take_input_method_requests(),
        vec![InputMethodRequest::Enable(state("ab", 2, 20.0))]
    );
}

#[test]
fn composing_text_goes_over_the_composing_text_and_a_commit_replaces_it() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.take_input_method_requests();

    host.pass_input_method_event(preedit("n", Some((1, 1))), AT_START);
    host.pass_input_method_event(preedit("ni", None), AT_START);
    host.pass_input_method_event(InputMethodEvent::Commit("你".to_owned()), AT_START);
    host.pass_input_method_event(preedit("", Some((0, 0))), AT_START);

    assert_eq!(
        host.app().calls,
        [
            "set_composing(2..2, \"n\", 1..1)",
            "set_composing(2..3, \"ni\", 2..2)",
            "replace_range(2..4, \"你\")",
            "set_composing(5..5, \"\", 0..0)",
        ]
    );
    assert_eq!(host.app().text, "ab你");
    assert_eq!(
        host.take_input_method_requests(),
        vec![InputMethodRequest::Update(state("ab你", 5, 50.0))]
    );
}

#[test]
fn the_surrounding_text_leaves_out_the_composing_text_and_puts_the_caret_where_it_starts() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.take_input_method_requests();

    host.pass_input_method_event(preedit("xyz", Some((1, 1))), AT_START);

    assert_eq!(
        host.take_input_method_requests(),
        vec![InputMethodRequest::Update(state("ab", 2, 30.0))]
    );
}

#[test]
fn deleting_around_the_selection_while_composing_is_measured_from_the_composing_text() {
    let mut app = ComposingApp::new("abcd");
    let caret = InputOffset(1);
    app.selection = InputSelection {
        anchor: caret,
        head: caret,
    };
    let mut host = WindowHost::new(app, SURFACE, AT_START);
    host.pass_input_method_event(preedit("xy", None), AT_START);

    host.pass_input_method_event(
        InputMethodEvent::DeleteSurrounding {
            before_bytes: 1,
            after_bytes: 2,
        },
        AT_START,
    );

    assert_eq!(
        host.app().calls[1..],
        ["replace_range(3..5, \"\")", "replace_range(0..1, \"\")"]
    );
}

#[test]
fn the_app_ending_the_composition_restarts_the_input_method_and_keeps_the_text() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.pass_input_method_event(preedit("xy", None), AT_START);
    host.take_input_method_requests();

    host.press_key(press(NamedKey::Escape), AT_START);

    assert_eq!(
        host.app().calls.last().map(String::as_str),
        Some("end_composing")
    );
    assert_eq!(host.app().text, "abxy");
    assert_eq!(
        host.take_input_method_requests(),
        vec![
            InputMethodRequest::Disable,
            InputMethodRequest::Enable(state("abxy", 4, 40.0)),
        ]
    );
}

#[test]
fn changes_the_app_reports_are_pushed_once_however_many_there_are() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.take_input_method_requests();

    host.press_key(press(NamedKey::Tab), AT_START);
    host.press_key(press(NamedKey::Tab), AT_START);

    assert_eq!(
        host.take_input_method_requests(),
        vec![InputMethodRequest::Update(state("ab", 0, 0.0))]
    );
    assert_eq!(host.take_input_method_requests(), Vec::new());
}

#[test]
fn the_input_method_is_not_told_again_what_it_was_last_told() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.take_input_method_requests();

    host.pass_input_method_event(InputMethodEvent::Enabled, AT_START);
    host.pass_input_method_event(preedit("", None), AT_START);

    assert_eq!(host.take_input_method_requests(), Vec::new());
}

#[test]
fn the_input_method_letting_go_takes_the_composing_text_away() {
    let mut host = WindowHost::new(ComposingApp::new("ab"), SURFACE, AT_START);
    host.pass_input_method_event(preedit("xy", None), AT_START);

    host.pass_input_method_event(InputMethodEvent::Disabled, AT_START);

    assert_eq!(host.app().text, "ab");
}

#[test]
fn the_surrounding_text_is_cut_on_character_boundaries_around_the_caret() {
    let text = "é".repeat(3_000);
    let mut app = ComposingApp::new(&text);
    let caret = InputOffset(3_000);
    app.selection = InputSelection {
        anchor: caret,
        head: caret,
    };

    let surrounding = host_linux::surrounding_text(&app);

    assert_eq!(surrounding.text.len(), 3_998);
    assert!(surrounding.text.len() <= MOST_SURROUNDING_TEXT_BYTES);
    assert_eq!((surrounding.head, surrounding.anchor), (1_998, 1_998));
}
