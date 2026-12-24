use geometry::Rect;
use host_contract::{HostRequest, InputOffset, InputRange};

use crate::script::touch_steps::WrittenTextInputRequest;

/// The text input requests the app made that no expectation has checked yet, each as a script writes it.
#[derive(Debug, Default)]
pub struct ScriptTextInputRequests {
    made: Vec<String>,
}

impl ScriptTextInputRequests {
    /// Keeps the text input requests among `requests`.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::TextInput(text_input) = request {
                self.made
                    .push(WrittenTextInputRequest(text_input).to_string());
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

/// A rectangle as a script writes it.
pub fn said_rect(rect: Rect) -> String {
    format!(
        "{} {} {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}
