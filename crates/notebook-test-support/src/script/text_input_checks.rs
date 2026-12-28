use geometry::Rect;
use host_contract::{App, Capitalize, HostRequest, InputOffset, InputRange, TextInputRequest};
use host_test::TestHost;

use crate::script::touch_steps::WrittenTextInputRequest;

/// The text input requests the app made that no expectation has checked yet, each as a script writes it.
#[derive(Debug, Default)]
pub struct ScriptTextInputRequests {
    made: Vec<String>,
    capitalize: Option<Capitalize>,
}

impl ScriptTextInputRequests {
    /// Keeps the text input requests among `requests`.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::TextInput(text_input) = request {
                match text_input {
                    TextInputRequest::Start { content_type, .. } => {
                        self.capitalize = Some(content_type.capitalize);
                    }
                    TextInputRequest::Stop => self.capitalize = None,
                    TextInputRequest::Changed(_)
                    | TextInputRequest::EndComposing
                    | TextInputRequest::RaiseKeyboard => {}
                }
                self.made
                    .push(WrittenTextInputRequest(text_input).to_string());
            }
        }
    }

    /// Checks what the text input started last asks the platform's keyboard to capitalize.
    pub fn check_keyboard_capitalizes(&self, expected: Capitalize) -> Result<(), String> {
        match self.capitalize {
            Some(capitalize) if capitalize == expected => Ok(()),
            Some(capitalize) => Err(format!(
                "expected the keyboard asked for capitals in {expected:?}, but it is asked in {capitalize:?}"
            )),
            None => {
                Err("expected the keyboard asked for capitals, but nothing takes text".to_owned())
            }
        }
    }

    /// Checks that the requests made since the last check are `expected`, in order.
    pub fn check(&mut self, expected: &[String]) -> Result<(), String> {
        let made = std::mem::take(&mut self.made);
        if made == expected {
            return Ok(());
        }
        let said = |requests: &[String]| {
            if requests.is_empty() {
                "none".to_owned()
            } else {
                requests.join(", ")
            }
        };
        Err(format!(
            "expected the text input requests {}, but the app made {}",
            said(expected),
            said(&made)
        ))
    }
}

/// Checks that the text input document's composing range, `composing`, is `expected`.
pub fn check_composing_range(
    composing: Option<InputRange>,
    expected: Option<InputRange>,
) -> Result<(), String> {
    if composing == expected {
        return Ok(());
    }
    let said = |range: Option<InputRange>| {
        range.map_or_else(
            || "no composing range".to_owned(),
            |range| format!("the composing range {} to {}", range.start.0, range.end.0),
        )
    };
    Err(format!(
        "expected {}, but there is {}",
        said(expected),
        said(composing)
    ))
}

/// Checks that the text input document answered `expected` for the caret at `offset`; `answered` is `None` when the
/// app lends no document.
pub fn check_caret_rect_answered(
    answered: Option<Rect>,
    offset: InputOffset,
    expected: Rect,
) -> Result<(), String> {
    let found = match answered {
        Some(answered) if answered == expected => return Ok(()),
        Some(answered) => format!("it was answered at {}", said_rect(answered)),
        None => "the app lends no text input document".to_owned(),
    };
    Err(format!(
        "expected the caret rect at {} answered at {}, but {found}",
        offset.0,
        said_rect(expected)
    ))
}

/// Checks that the text input document answered `expected` for the lines of the selection; `answered` is `None` when
/// the app lends no document.
pub fn check_selection_rects_answered(
    answered: Option<Vec<Rect>>,
    expected: &[Rect],
) -> Result<(), String> {
    let Some(answered) = answered else {
        return Err(
            "expected the selection rects answered, but the app lends no text input document"
                .to_owned(),
        );
    };
    if answered == expected {
        return Ok(());
    }
    let said = |rects: &[Rect]| {
        rects
            .iter()
            .map(|rect| said_rect(*rect))
            .collect::<Vec<_>>()
            .join(", ")
    };
    Err(format!(
        "expected the selection rects answered {}, but they were {}",
        said(expected),
        said(&answered)
    ))
}

/// The rectangles the text input document of `host`'s app answers for the lines of the selection, or `None` when the
/// app lends no document.
pub fn selection_rects_answered_on<A: App>(host: &mut TestHost<A>) -> Option<Vec<Rect>> {
    host.text_input().map(|document| {
        let lines = document.line_rects(document.selection().range());
        lines.into_iter().map(|line| line.rect).collect()
    })
}

/// A rectangle as a script writes it.
pub fn said_rect(rect: Rect) -> String {
    format!(
        "{} {} {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}
