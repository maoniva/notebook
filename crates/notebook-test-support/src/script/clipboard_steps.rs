use std::collections::VecDeque;

use host_contract::{
    ClipboardContent, ClipboardRepresentation, HostRequest, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult,
};
use notebook_editing::{FRAGMENT_FORMAT, fragment_bytes};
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
    HoldsPlainText(ClipboardContent),
    ExpectPlainText(String),
    ExpectUnanswered(usize),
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
    (
        "clipboard holds plain text",
        read_clipboard_holds_plain_text,
    ),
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

fn read_clipboard_holds_plain_text(values: &mut Values) -> Result<Step, String> {
    let text = quoted(values)?;
    let mut representations = vec![ClipboardRepresentation::plain_text(&text)];
    if values.next_is("beside") {
        values.exactly("beside")?;
        let format = quoted(values)?;
        values.exactly("holding")?;
        let bytes = quoted(values)?.into_bytes();
        representations.push(ClipboardRepresentation { format, bytes });
    }
    Ok(Step::Clipboard(ClipboardStep::HoldsPlainText(
        ClipboardContent { representations },
    )))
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
                    service @ (ServiceRequest::WriteClipboard(_)
                    | ServiceRequest::ReadClipboard { .. }
                    | ServiceRequest::CheckClipboard { .. }),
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
    /// a read is answered with the representations the clipboard holds of the formats it asks for, in its order, and
    /// a check with whether it holds any of them.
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
            ServiceRequest::ReadClipboard { formats } => {
                ServiceResult::ClipboardRead(self.read(&formats))
            }
            ServiceRequest::CheckClipboard { formats } => {
                ServiceResult::ClipboardChecked(self.holds(&formats))
            }
            ServiceRequest::PlayHaptic(_)
            | ServiceRequest::ReadSecrets { .. }
            | ServiceRequest::WriteSecret { .. }
            | ServiceRequest::DeleteSecret { .. }
            | ServiceRequest::FindMisspelledWords { .. }
            | ServiceRequest::SuggestSpellings { .. }
            | ServiceRequest::ReplaceTyped { .. }
            | ServiceRequest::LearnSpelling { .. }
            | ServiceRequest::ShowMenu(_)
            | ServiceRequest::ShowAlert(_)
            | ServiceRequest::ShowDayPicker(_)
            | ServiceRequest::MeasureSegmentedControl { .. } => {
                unreachable!("the clipboard keeps no request but the clipboard's")
            }
        };
        Ok((id, result))
    }

    /// Whether the clipboard holds any of `formats`.
    pub fn holds(&self, formats: &[String]) -> bool {
        !self.read(formats).representations.is_empty()
    }

    fn read(&self, formats: &[String]) -> ClipboardContent {
        let held = self.content.clone().unwrap_or_default();
        let representations = formats
            .iter()
            .filter_map(|format| {
                held.representations
                    .iter()
                    .find(|representation| representation.format == *format)
                    .cloned()
            })
            .collect();
        ClipboardContent { representations }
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
        let plain_text = counted
            .iter()
            .map(FragmentBlock::text)
            .collect::<Vec<_>>()
            .join("\n");
        let fragment = Fragment::new(counted).map_err(|error| error.to_string())?;
        self.content = Some(ClipboardContent {
            representations: vec![
                ClipboardRepresentation {
                    format: FRAGMENT_FORMAT.to_owned(),
                    bytes: fragment_bytes(&fragment),
                },
                ClipboardRepresentation::plain_text(&plain_text),
            ],
        });
        Ok(())
    }

    /// Puts `content` on the clipboard, as a copy in another app would.
    pub fn hold(&mut self, content: ClipboardContent) {
        self.content = Some(content);
    }

    /// Checks the plain text the clipboard holds.
    ///
    /// # Errors
    ///
    /// Returns what differed.
    pub fn check_plain_text(&self, expected: &str) -> Result<(), String> {
        let held = self.content.as_ref().and_then(ClipboardContent::plain_text);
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
