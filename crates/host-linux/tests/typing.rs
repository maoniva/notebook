use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    App, Capitalize, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent,
    HostEventKind, HostRequest, HostTime, InputContentType, InputOffset, InputRange,
    InputSelection, Key, NamedKey, RangeRect, ReturnKey, TextDirection, TextInputDocument,
    TextInputRequest, TextUnit, WritingDirection,
};
use host_linux::{KeyPress, SurfaceSize, WindowHost};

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

struct TypingApp {
    text: String,
    caret: usize,
    starts_text_input: bool,
    stops_on_escape: bool,
    requests: Vec<HostRequest>,
}

impl TypingApp {
    fn new(text: &str, starts_text_input: bool) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            starts_text_input,
            stops_on_escape: false,
            requests: Vec::new(),
        }
    }
}

impl App for TypingApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        match event.kind {
            HostEventKind::Started(_) if self.starts_text_input => {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Start {
                        content_type: NOTE_TEXT,
                        scroller: None,
                    }));
                EventOutcome::Handled
            }
            HostEventKind::Key(key)
                if self.stops_on_escape && key.key == Key::Named(NamedKey::Escape) =>
            {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Stop));
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let _ = request;
        Frame {
            size: geometry::Size::new(800.0, 600.0),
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

impl TextInputDocument for TypingApp {
    fn text_len(&self) -> InputOffset {
        InputOffset(self.text.len())
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.text[range.start.0..range.end.0].to_owned()
    }

    fn selection(&self) -> InputSelection {
        InputSelection {
            anchor: InputOffset(self.caret),
            head: InputOffset(self.caret),
        }
    }

    fn composing_range(&self) -> Option<InputRange> {
        None
    }

    fn line_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn character_rects(&self, _range: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn caret_rect(&self, _offset: InputOffset) -> Rect {
        Rect::default()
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
        self.text.replace_range(range.start.0..range.end.0, text);
        self.caret = range.start.0 + text.len();
    }

    fn set_composing(&mut self, _composition: Composition) {}

    fn end_composing(&mut self) {}

    fn set_selection(&mut self, selection: InputSelection) {
        self.caret = selection.head.0;
    }
}

fn key(text: &str) -> KeyPress {
    KeyPress {
        key: Key::Character(text.to_owned()),
        text: Some(text.to_owned()),
        repeat: false,
    }
}

fn named(key: NamedKey, text: &str) -> KeyPress {
    KeyPress {
        key: Key::Named(key),
        text: Some(text.to_owned()),
        repeat: false,
    }
}

#[test]
fn a_key_the_app_ignores_types_its_text_over_the_selection_once_text_input_is_started() {
    let mut host = WindowHost::new(TypingApp::new("ab", true), SURFACE, AT_START);

    let outcome = host.press_key(key("c"), AT_START);
    host.press_key(key("é"), AT_START);

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(host.app().text, "abcé");
}

#[test]
fn no_key_is_typed_before_text_input_starts_or_after_it_stops() {
    let mut unstarted = WindowHost::new(TypingApp::new("ab", false), SURFACE, AT_START);
    unstarted.press_key(key("c"), AT_START);

    let mut stopped_app = TypingApp::new("ab", true);
    stopped_app.stops_on_escape = true;
    let mut stopped = WindowHost::new(stopped_app, SURFACE, AT_START);
    stopped.press_key(named(NamedKey::Escape, "\u{1b}"), AT_START);
    stopped.press_key(key("c"), AT_START);

    assert_eq!(
        (unstarted.app().text.as_str(), stopped.app().text.as_str()),
        ("ab", "ab")
    );
}

#[test]
fn a_key_whose_text_is_a_control_character_types_nothing() {
    let mut host = WindowHost::new(TypingApp::new("ab", true), SURFACE, AT_START);

    host.press_key(named(NamedKey::Tab, "\t"), AT_START);
    host.press_key(named(NamedKey::Escape, "\u{1b}"), AT_START);
    host.press_key(named(NamedKey::Enter, "\r"), AT_START);
    host.press_key(named(NamedKey::Backspace, "\u{8}"), AT_START);

    assert_eq!(host.app().text, "ab");
}

#[test]
fn text_an_input_method_commits_replaces_the_selection() {
    let mut host = WindowHost::new(TypingApp::new("ab", true), SURFACE, AT_START);

    host.commit_text("日本", AT_START);

    assert_eq!(host.app().text, "ab日本");
    assert_eq!(host.app().caret, 8);
}
