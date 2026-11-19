use geometry::Rect;
use host_contract::{
    App, Composition, InputContentType, InputOffset, InputRange, InputSelection, TextInputDocument,
};

use super::WindowHost;

/// The most bytes of surrounding text an input method is given, fewer than winit's limit of 4,000.
pub const MOST_SURROUNDING_TEXT_BYTES: usize = 3_999;

/// What an input method sends, as winit reports it, in UTF-8 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMethodEvent {
    /// The input method is ready for the window, which winit says twice.
    Enabled,
    /// Composing text at the caret, with the selection within it, or `None` to hide the caret; empty text clears
    /// it.
    Preedit {
        /// The composing text.
        text: String,
        /// The selection within the composing text, as its start and end.
        selection: Option<(usize, usize)>,
    },
    /// Text to put over the composing text, or over the selection when there is none.
    Commit(String),
    /// Text to delete before and after the selection, measured from its ends in the text without the composing text.
    DeleteSurrounding {
        /// Bytes before the selection.
        before_bytes: usize,
        /// Bytes after the selection.
        after_bytes: usize,
    },
    /// The input method let go of the window.
    Disabled,
}

/// What the host tells the platform's input method, for the window to pass on.
#[derive(Clone, Debug, PartialEq)]
pub enum InputMethodRequest {
    /// Start taking input, with what the input method is told first.
    Enable(InputMethodState),
    /// What changed since it was last told.
    Update(InputMethodState),
    /// Stop taking input, which throws away any composing text the platform holds.
    Disable,
}

/// What an input method is told about the text: the content type, the text around the caret and where the caret is.
#[derive(Clone, Debug, PartialEq)]
pub struct InputMethodState {
    /// The kind of text.
    pub content_type: InputContentType,
    /// The text around the caret, without the composing text.
    pub surrounding_text: SurroundingText,
    /// The caret's rectangle, in the app area.
    pub caret_area: Rect,
}

/// An excerpt of the input text around the caret, of at most [`MOST_SURROUNDING_TEXT_BYTES`], without the composing
/// text, with the selection in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurroundingText {
    /// The excerpt.
    pub text: String,
    /// The selection head, in bytes from the excerpt's start.
    pub cursor: usize,
    /// The selection anchor, in bytes from the excerpt's start.
    pub anchor: usize,
}

#[derive(Debug, Default)]
pub struct InputMethodPushes {
    requests: Vec<InputMethodRequest>,
    pub stale: bool,
    told: Option<InputMethodState>,
}

impl<A: App> WindowHost<A> {
    /// Passes the app what an input method sent, by the host contract's rules for winit: composing text and
    /// commits go over the composing text or else the selection, and deletions around the selection are measured
    /// from the composing text's ends while there is any.
    pub fn pass_input_method_event(&mut self, event: InputMethodEvent) {
        if self.text_input.is_none() {
            return;
        }
        let Some(document) = self.app.text_input() else {
            return;
        };
        match event {
            InputMethodEvent::Enabled => {}
            InputMethodEvent::Preedit { text, selection } => {
                let range = composing_range_or_selection(document);
                let end = text.len();
                let (start_in_text, end_in_text) = selection.unwrap_or((end, end));
                document.set_composing(Composition {
                    range,
                    text,
                    selection_in_text: InputRange {
                        start: InputOffset(start_in_text),
                        end: InputOffset(end_in_text),
                    },
                    clauses: Vec::new(),
                });
            }
            InputMethodEvent::Commit(text) => {
                let range = composing_range_or_selection(document);
                document.replace_range(range, &text);
            }
            InputMethodEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            } => delete_surrounding(document, before_bytes, after_bytes),
            InputMethodEvent::Disabled => {
                let range = composing_range_or_selection(document);
                document.set_composing(Composition {
                    range,
                    ..Composition::default()
                });
            }
        }
        self.input_method.stale = true;
        self.take_app_requests();
    }

    /// What to tell the platform's input method since the last call, in order: whether to start or stop taking
    /// input, and, once after any number of changes, what it should know of the text when that differs from what
    /// it was last told. An input method may answer an update with events of its own, so telling it the same again
    /// would never end.
    pub fn take_input_method_requests(&mut self) -> Vec<InputMethodRequest> {
        let mut requests = std::mem::take(&mut self.input_method.requests);
        if std::mem::take(&mut self.input_method.stale)
            && let Some(state) = self.input_method_state()
        {
            requests.push(InputMethodRequest::Update(state));
        }
        requests.retain(|request| match request {
            InputMethodRequest::Enable(state) => {
                self.input_method.told = Some(state.clone());
                true
            }
            InputMethodRequest::Update(state) => {
                self.input_method.told.replace(state.clone()).as_ref() != Some(state)
            }
            InputMethodRequest::Disable => {
                self.input_method.told = None;
                true
            }
        });
        requests
    }

    pub(super) fn start_input_method(&mut self, content_type: InputContentType) {
        let started = self.text_input.replace(content_type).is_some();
        if started {
            self.input_method.stale = true;
        } else if let Some(state) = self.input_method_state() {
            self.input_method
                .requests
                .push(InputMethodRequest::Enable(state));
        }
    }

    pub(super) fn stop_input_method(&mut self) {
        if self.text_input.take().is_some() {
            self.input_method.requests.push(InputMethodRequest::Disable);
        }
    }

    pub(super) fn end_platform_composition(&mut self) {
        if self.text_input.is_none() {
            return;
        }
        self.input_method.requests.push(InputMethodRequest::Disable);
        if let Some(document) = self.app.text_input() {
            document.end_composing();
        }
        if let Some(state) = self.input_method_state() {
            self.input_method
                .requests
                .push(InputMethodRequest::Enable(state));
        }
        self.input_method.stale = false;
    }

    fn input_method_state(&mut self) -> Option<InputMethodState> {
        let content_type = self.text_input?;
        let document = self.app.text_input()?;
        let selection = document.selection();
        Some(InputMethodState {
            content_type,
            surrounding_text: surrounding_text(&*document),
            caret_area: document.caret_rect(selection.head),
        })
    }
}

fn composing_range_or_selection(document: &dyn TextInputDocument) -> InputRange {
    document
        .composing_range()
        .unwrap_or_else(|| document.selection().range())
}

fn delete_surrounding(
    document: &mut dyn TextInputDocument,
    before_bytes: usize,
    after_bytes: usize,
) {
    let around = composing_range_or_selection(document);
    let after = InputRange {
        start: around.end,
        end: InputOffset(around.end.0.saturating_add(after_bytes)),
    };
    let before = InputRange {
        start: InputOffset(around.start.0.saturating_sub(before_bytes)),
        end: around.start,
    };
    for range in [after, before] {
        if range.start < range.end {
            document.replace_range(range, "");
        }
    }
}

/// The surrounding text an input method is given from `document`, with the selection in it.
///
/// It is the input text without the composing text, cut to at most [`MOST_SURROUNDING_TEXT_BYTES`] around the
/// selection head, on character boundaries. While there is composing text, the selection is where it starts.
#[must_use]
pub fn surrounding_text(document: &dyn TextInputDocument) -> SurroundingText {
    let whole = document.text_in_range(InputRange {
        start: InputOffset(0),
        end: document.text_len(),
    });
    let (text, selection) = match document.composing_range() {
        Some(composing) => {
            let start = composing.start.0.min(whole.len());
            let end = composing.end.0.clamp(start, whole.len());
            let without = format!("{}{}", &whole[..start], &whole[end..]);
            let at = InputOffset(start);
            (
                without,
                InputSelection {
                    anchor: at,
                    head: at,
                },
            )
        }
        None => (whole, document.selection()),
    };
    let head = selection.head.0.min(text.len());
    let anchor = selection.anchor.0.min(text.len());
    let half = MOST_SURROUNDING_TEXT_BYTES / 2;
    let mut start = head.saturating_sub(half);
    let mut end = (start + MOST_SURROUNDING_TEXT_BYTES).min(text.len());
    start = end.saturating_sub(MOST_SURROUNDING_TEXT_BYTES).min(start);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    SurroundingText {
        text: text[start..end].to_owned(),
        cursor: head - start,
        anchor: anchor.clamp(start, end) - start,
    }
}
