use std::fmt;

use clipboard_rs::{Clipboard, ClipboardContent as X11Content, ClipboardContext};
use host_contract::{ClipboardContent, ClipboardRepresentation, PLAIN_TEXT_FORMAT, ServiceFailure};

use super::platform_clipboard::PlatformClipboard;

const PLAIN_TEXT_TARGETS: [&str; 2] = ["UTF8_STRING", PLAIN_TEXT_FORMAT];

/// The X11 clipboard, the `CLIPBOARD` selection, through clipboard-rs. Plain text is offered and read as
/// `UTF8_STRING` and `text/plain;charset=utf-8`, and every other representation as the X11 target of its name.
pub struct X11Clipboard {
    context: ClipboardContext,
}

impl X11Clipboard {
    /// Connects to the X server named by `DISPLAY`, or gives `None` when there is none to reach.
    pub fn connect() -> Option<Self> {
        ClipboardContext::new().ok().map(|context| Self { context })
    }
}

impl fmt::Debug for X11Clipboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("X11Clipboard")
    }
}

impl PlatformClipboard for X11Clipboard {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        let targets = content
            .representations
            .iter()
            .flat_map(|representation| {
                x11_targets(&representation.format)
                    .into_iter()
                    .map(|target| {
                        X11Content::Other(target.to_owned(), representation.bytes.clone())
                    })
            })
            .collect();
        self.context
            .set(targets)
            .map_err(|_refused| ServiceFailure::Refused)
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let held = self.context.available_formats().unwrap_or_default();
        let representations = formats
            .iter()
            .filter_map(|format| {
                let targets = x11_targets(format);
                let target = targets
                    .iter()
                    .find(|target| held.iter().any(|name| name == *target))?;
                let bytes = self.context.get_buffer(target).ok()?;
                Some(ClipboardRepresentation {
                    format: format.clone(),
                    bytes,
                })
            })
            .collect();
        Ok(ClipboardContent { representations })
    }
}

fn x11_targets(format: &str) -> Vec<&str> {
    if format == PLAIN_TEXT_FORMAT {
        PLAIN_TEXT_TARGETS.to_vec()
    } else {
        vec![format]
    }
}
