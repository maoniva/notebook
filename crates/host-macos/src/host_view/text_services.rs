use host_apple::pasteboard_type;
use host_contract::{PLAIN_TEXT_FORMAT, TextToLookUp};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, Message, msg_send};
use objc2_app_kit::{NSApplication, NSFont, NSFontAttributeName, NSPasteboard};
use objc2_foundation::{NSArray, NSAttributedString, NSDictionary, NSPoint, NSString};

use super::HostContentView;

/// Says that the program's views give macOS's Services plain text and take it back, without which `AppKit` offers none.
pub fn register_for_text_services(mtm: MainThreadMarker) {
    let types = NSArray::from_retained_slice(&[pasteboard_type(PLAIN_TEXT_FORMAT)]);
    NSApplication::sharedApplication(mtm).registerServicesMenuSendTypes_returnTypes(&types, &types);
}

impl HostContentView {
    pub(super) fn requestor_for_service(
        &self,
        send_type: Option<&NSString>,
        return_type: Option<&NSString>,
    ) -> Option<Retained<AnyObject>> {
        if self.serves(send_type, return_type) {
            return Some(self.retain().into());
        }
        // SAFETY: the method takes the two types and answers an object or nil, on NSView as here.
        unsafe {
            msg_send![super(self), validRequestorForSendType: send_type, returnType: return_type]
        }
    }

    fn serves(&self, send_type: Option<&NSString>, return_type: Option<&NSString>) -> bool {
        let is_plain_text = |asked: Option<&NSString>| {
            asked.is_none_or(|asked| *asked == *pasteboard_type(PLAIN_TEXT_FORMAT))
        };
        is_plain_text(send_type)
            && is_plain_text(return_type)
            && self.ivars().following.borrow().text_input_started
            && !self.selected_text().is_empty()
    }

    pub(super) fn write_selection_for_service(&self, pasteboard: &NSPasteboard) -> bool {
        let text = self.selected_text();
        if text.is_empty() {
            return false;
        }
        pasteboard.clearContents();
        pasteboard.setString_forType(
            &NSString::from_str(&text),
            &pasteboard_type(PLAIN_TEXT_FORMAT),
        )
    }

    pub(super) fn read_selection_from_service(&self, pasteboard: &NSPasteboard) -> bool {
        let Some(text) = pasteboard.stringForType(&pasteboard_type(PLAIN_TEXT_FORMAT)) else {
            return false;
        };
        self.replace_selection_as_own_step(&text.to_string())
    }

    pub(super) fn show_what_the_platform_knows_of(&self, text: &TextToLookUp) {
        let font: Retained<AnyObject> = NSFont::systemFontOfSize(f64::from(text.text_size)).into();
        // SAFETY: the name is a constant AppKit defines before any code runs and never frees.
        let names = unsafe { [NSFontAttributeName] };
        let attributes = NSDictionary::from_retained_objects(&names, &[font]);
        // SAFETY: the one attribute has the kind of value AppKit names for it, a font.
        let drawn = unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(&text.text),
                Some(&attributes),
            )
        };
        let start = NSPoint::new(
            f64::from(text.baseline_start.x),
            f64::from(text.baseline_start.y),
        );
        self.showDefinitionForAttributedString_atPoint(Some(&drawn), start);
    }
}
