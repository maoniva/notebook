use host_contract::{
    ClipboardContent, ClipboardRepresentation, Haptic, PLAIN_TEXT_FORMAT, ServiceFailure,
};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_ui_kit::{
    UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UIPasteboard, UISelectionFeedbackGenerator,
    UIView,
};

use host_apple::pasteboard_type;
use host_shared::FrameLog;
use host_shared::{PlatformClipboard, PlatformHaptics};

/// UIKit's general pasteboard as the host's clipboard, which copy and paste in every app use.
///
/// A write puts every representation into one pasteboard item, under the types `host_apple::pasteboard_type` names. A
/// read of plain text takes the item's UTF-8 plain text, or else the plain text UIKit gives as a string, since an
/// app may write plain text under another of its types. Whether it holds a format is answered from the pasteboard's
/// types and `hasStrings`, which iOS answers without reading the contents, so a check neither asks the person to
/// allow a paste nor shows a banner.
#[derive(Debug)]
pub struct GeneralPasteboard {
    pasteboard: Retained<UIPasteboard>,
}

impl GeneralPasteboard {
    /// The general pasteboard.
    pub fn new() -> Self {
        Self {
            pasteboard: UIPasteboard::generalPasteboard(),
        }
    }
}

impl PlatformClipboard for GeneralPasteboard {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        let types: Vec<Retained<NSString>> = content
            .representations
            .iter()
            .map(|representation| pasteboard_type(&representation.format))
            .collect();
        let data: Vec<Retained<AnyObject>> = content
            .representations
            .iter()
            .map(|representation| {
                Retained::into_super(Retained::into_super(NSData::with_bytes(
                    &representation.bytes,
                )))
            })
            .collect();
        let type_names: Vec<&NSString> = types.iter().map(|name| &**name).collect();
        let item = NSDictionary::from_retained_objects(&type_names, &data);
        let items = NSArray::from_retained_slice(&[item]);
        // SAFETY: the one item maps pasteboard types to `NSData`, which is what UIKit takes as an item's values.
        unsafe { self.pasteboard.setItems(&items) };
        Ok(())
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let representations = formats
            .iter()
            .filter_map(|format| {
                let bytes = self
                    .pasteboard
                    .dataForPasteboardType(&pasteboard_type(format))
                    .map(|data| data.to_vec())
                    .or_else(|| self.plain_text_string(format))?;
                Some(ClipboardRepresentation {
                    format: format.clone(),
                    bytes,
                })
            })
            .collect();
        Ok(ClipboardContent { representations })
    }

    fn holds(&mut self, formats: &[String]) -> Result<bool, ServiceFailure> {
        Ok(formats.iter().any(|format| self.holds_format(format)))
    }
}

impl GeneralPasteboard {
    fn holds_format(&self, format: &str) -> bool {
        let types = NSArray::from_retained_slice(&[pasteboard_type(format)]);
        if self.pasteboard.containsPasteboardTypes(&types) {
            return true;
        }
        // SAFETY: `hasStrings` is read on the main thread, where the host answers services, and reads no contents.
        format == PLAIN_TEXT_FORMAT && unsafe { self.pasteboard.hasStrings() }
    }

    fn plain_text_string(&self, format: &str) -> Option<Vec<u8>> {
        if format != PLAIN_TEXT_FORMAT {
            return None;
        }
        // SAFETY: `string` is read on the main thread, where the host answers services, and gives a copy.
        let string = unsafe { self.pasteboard.string() }?;
        Some(string.to_string().into_bytes())
    }
}

/// UIKit's feedback generators as the host's haptics, as the host contract's table of haptics says: `Armed` as a
/// medium impact, `Disarmed`, `Lifted` and `Caught` as a light one, and `PlaceChanged` as selection feedback, which
/// `Lifted` and each `PlaceChanged` prepare so the next one is not late.
pub struct ImpactHaptics {
    medium_impact: Retained<UIImpactFeedbackGenerator>,
    light_impact: Retained<UIImpactFeedbackGenerator>,
    selection: Retained<UISelectionFeedbackGenerator>,
    frame_log: Option<FrameLog>,
}

impl ImpactHaptics {
    /// Haptics played for touches on `view`, which the generators are attached to as interactions, each written to
    /// `frame_log` as it is played, when there is one.
    pub fn for_view(view: &UIView, frame_log: Option<FrameLog>) -> Self {
        let generator =
            |style| UIImpactFeedbackGenerator::feedbackGeneratorWithStyle_forView(style, view);
        Self {
            medium_impact: generator(UIImpactFeedbackStyle::Medium),
            light_impact: generator(UIImpactFeedbackStyle::Light),
            selection: UISelectionFeedbackGenerator::feedbackGeneratorForView(view),
            frame_log,
        }
    }
}

impl std::fmt::Debug for ImpactHaptics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImpactHaptics").finish_non_exhaustive()
    }
}

impl PlatformHaptics for ImpactHaptics {
    fn play(&mut self, haptic: Haptic) {
        if let Some(frame_log) = &self.frame_log {
            frame_log.happening("haptic played", &format!("haptic={haptic:?}"));
        }
        match haptic {
            Haptic::Armed => self.medium_impact.impactOccurred(),
            Haptic::Disarmed | Haptic::Caught => self.light_impact.impactOccurred(),
            Haptic::Lifted => {
                self.light_impact.impactOccurred();
                self.selection.prepare();
            }
            Haptic::PlaceChanged => {
                self.selection.selectionChanged();
                self.selection.prepare();
            }
        }
    }
}
