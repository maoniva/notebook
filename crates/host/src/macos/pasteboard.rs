use host_contract::{ClipboardContent, ClipboardRepresentation, PLAIN_TEXT_FORMAT, ServiceFailure};
use objc2::rc::Retained;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString};

use crate::platform_clipboard::PlatformClipboard;

/// The platform's plain text, which the contract's plain text format is on Apple platforms.
const APPLE_PLAIN_TEXT_TYPE: &str = "public.utf8-plain-text";

/// A pasteboard of `AppKit`'s as the host's clipboard: the general one, which every app shares, or one of its own.
///
/// The contract's plain text is `public.utf8-plain-text`, and every other format is the pasteboard type of the same
/// name.
#[derive(Debug)]
pub struct Pasteboard {
    pasteboard: Retained<NSPasteboard>,
}

impl Pasteboard {
    /// The general pasteboard, which copy and paste in every app use.
    #[must_use]
    pub fn general() -> Self {
        Self {
            pasteboard: NSPasteboard::generalPasteboard(),
        }
    }

    /// The pasteboard named `name`, made if there is none, which no other app uses unless it asks for that name.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self {
            pasteboard: NSPasteboard::pasteboardWithName(&NSString::from_str(name)),
        }
    }
}

impl PlatformClipboard for Pasteboard {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        self.pasteboard.clearContents();
        for representation in &content.representations {
            let data = NSData::with_bytes(&representation.bytes);
            let pasteboard_type = pasteboard_type(&representation.format);
            if !self
                .pasteboard
                .setData_forType(Some(&data), &pasteboard_type)
            {
                return Err(ServiceFailure::Refused);
            }
        }
        Ok(())
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let representations = formats
            .iter()
            .filter_map(|format| {
                let data = self.pasteboard.dataForType(&pasteboard_type(format))?;
                Some(ClipboardRepresentation {
                    format: format.clone(),
                    bytes: data.to_vec(),
                })
            })
            .collect();
        Ok(ClipboardContent { representations })
    }
}

fn pasteboard_type(format: &str) -> Retained<NSString> {
    NSString::from_str(if format == PLAIN_TEXT_FORMAT {
        APPLE_PLAIN_TEXT_TYPE
    } else {
        format
    })
}
