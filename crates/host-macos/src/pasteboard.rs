use host_contract::{ClipboardContent, ClipboardRepresentation, ServiceFailure};
use objc2::rc::Retained;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSArray, NSData, NSString};

use host_apple::pasteboard_type;
use host_shared::PlatformClipboard;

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

    fn holds(&mut self, formats: &[String]) -> Result<bool, ServiceFailure> {
        let types: Vec<_> = formats
            .iter()
            .map(|format| pasteboard_type(format))
            .collect();
        let held = self
            .pasteboard
            .availableTypeFromArray(&NSArray::from_retained_slice(&types));
        Ok(held.is_some())
    }
}
