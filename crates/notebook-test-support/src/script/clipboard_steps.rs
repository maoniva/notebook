use std::collections::VecDeque;

use host_contract::{
    AppData, ClipboardContent, HostRequest, RequestId, ServiceFailure, ServiceRequest,
    ServiceResult,
};
use notebook_editing::{FRAGMENT_FORMAT, fragment_bytes, fragment_plain_text};
use notebook_model::{Fragment, FragmentBlock, Indent, Kind};

use crate::script::block_lines::quoted;
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about the clipboard: input the script's clipboard gives the app, or an expectation of what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardStep {
    Answers,
    Refuses,
    Holds { blocks: usize, text: String },
    ExpectPlainText(String),
    ExpectUnanswered(usize),
}

impl ClipboardStep {
    /// Whether the step is input, rather than an expectation.
    pub const fn is_input(&self) -> bool {
        matches!(self, Self::Answers | Self::Refuses | Self::Holds { .. })
    }
}

/// The steps about the clipboard, read beside the others.
pub const CLIPBOARD_STEPS: &[(&str, ReadStep)] = &[
    ("clipboard answers", |_| {
        Ok(Step::Clipboard(ClipboardStep::Answers))
    }),
    ("clipboard refuses", |_| {
        Ok(Step::Clipboard(ClipboardStep::Refuses))
    }),
    ("clipboard holds a fragment of", read_clipboard_holds),
    ("expect clipboard plain text", |values| {
        Ok(Step::Clipboard(ClipboardStep::ExpectPlainText(quoted(
            values,
        )?)))
    }),
    ("expect unanswered clipboard requests", |values| {
        Ok(Step::Clipboard(ClipboardStep::ExpectUnanswered(
            values.number("how many requests")?,
        )))
    }),
];

fn read_clipboard_holds(values: &mut Values) -> Result<Step, String> {
    let blocks = values.number("how many blocks")?;
    for word in ["body", "blocks", "counting"] {
        values.exactly(word)?;
    }
    let text = quoted(values)?;
    Ok(Step::Clipboard(ClipboardStep::Holds { blocks, text }))
}

/// The clipboard as the script plays it: what it holds, and the requests the app made of it that are not answered
/// yet, oldest first.
#[derive(Debug, Default)]
pub struct ScriptClipboard {
    content: Option<ClipboardContent>,
    unanswered: VecDeque<(RequestId, ServiceRequest)>,
}

impl ScriptClipboard {
    /// Keeps the clipboard requests among `requests` to be answered.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::Service {
                id,
                service:
                    service @ (ServiceRequest::WriteClipboard(_) | ServiceRequest::ReadClipboard),
            } = request
            {
                self.unanswered.push_back((*id, service.clone()));
            }
        }
    }

    /// Forgets the requests of an app that is no longer running. What the clipboard holds stays.
    pub fn forget_requests(&mut self) {
        self.unanswered.clear();
    }

    /// The reply to the oldest unanswered request, as a clipboard gives it: a write is kept and answered as written,
    /// and a read is answered with what the clipboard holds.
    ///
    /// # Errors
    ///
    /// Returns an error when no request is unanswered.
    pub fn answer(&mut self) -> Result<(RequestId, ServiceResult), String> {
        let (id, service) = self.oldest("answer")?;
        let result = match service {
            ServiceRequest::WriteClipboard(content) => {
                self.content = Some(content);
                ServiceResult::ClipboardWritten
            }
            ServiceRequest::ReadClipboard => {
                ServiceResult::ClipboardRead(self.content.clone().unwrap_or(ClipboardContent {
                    plain_text: None,
                    app_data: None,
                }))
            }
            ServiceRequest::PlayHaptic(_) => unreachable!("the clipboard keeps no haptic request"),
        };
        Ok((id, result))
    }

    /// The reply refusing the oldest unanswered request.
    ///
    /// # Errors
    ///
    /// Returns an error when no request is unanswered.
    pub fn refuse(&mut self) -> Result<(RequestId, ServiceResult), String> {
        let (id, _) = self.oldest("refuse")?;
        Ok((id, ServiceResult::Failed(ServiceFailure::Refused)))
    }

    fn oldest(&mut self, verb: &str) -> Result<(RequestId, ServiceRequest), String> {
        self.unanswered.pop_front().ok_or_else(|| {
            format!("expected a clipboard request to {verb}, but the app has made none that is unanswered")
        })
    }

    /// Puts a fragment of `blocks` body blocks on the clipboard, each holding `text`, a space and its number from
    /// 1, with their plain text beside it, as a copy in another window of the app would.
    ///
    /// # Errors
    ///
    /// Returns an error when `blocks` is 0 or `text` holds a line break.
    pub fn hold_counted_blocks(&mut self, blocks: usize, text: &str) -> Result<(), String> {
        let indent = Indent::new(0).expect("0 is an indent");
        let counted = (1..=blocks)
            .map(|number| {
                FragmentBlock::new(Kind::Body, indent, format!("{text} {number}"), Vec::new())
                    .map_err(|error| error.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let fragment = Fragment::new(counted).map_err(|error| error.to_string())?;
        self.content = Some(ClipboardContent {
            plain_text: Some(fragment_plain_text(&fragment)),
            app_data: Some(AppData {
                format: FRAGMENT_FORMAT.to_owned(),
                bytes: fragment_bytes(&fragment),
            }),
        });
        Ok(())
    }

    /// Checks the plain text the clipboard holds.
    ///
    /// # Errors
    ///
    /// Returns what differed.
    pub fn check_plain_text(&self, expected: &str) -> Result<(), String> {
        let held = self
            .content
            .as_ref()
            .and_then(|content| content.plain_text.as_deref());
        match held {
            Some(text) if text == expected => Ok(()),
            Some(text) => Err(format!(
                "expected the clipboard to hold the plain text {expected:?}, but it holds {text:?}"
            )),
            None => Err(format!(
                "expected the clipboard to hold the plain text {expected:?}, but it holds none"
            )),
        }
    }

    /// Checks how many clipboard requests are unanswered.
    ///
    /// # Errors
    ///
    /// Returns what differed.
    pub fn check_unanswered(&self, expected: usize) -> Result<(), String> {
        let unanswered = self.unanswered.len();
        if unanswered == expected {
            Ok(())
        } else {
            Err(format!(
                "expected {expected} unanswered clipboard requests, but there are {unanswered}"
            ))
        }
    }
}
