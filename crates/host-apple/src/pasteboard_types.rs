use host_contract::PLAIN_TEXT_FORMAT;
use objc2::rc::Retained;
use objc2_foundation::NSString;

/// The uniform type identifier Apple's pasteboards hold plain text in UTF-8 under.
pub const APPLE_PLAIN_TEXT_TYPE: &str = "public.utf8-plain-text";

/// The pasteboard type a format of the host contract's clipboard is held under on Apple's platforms.
///
/// The contract's plain text is `public.utf8-plain-text`, and every other format the pasteboard type of the same name.
#[must_use]
pub fn pasteboard_type(format: &str) -> Retained<NSString> {
    NSString::from_str(if format == PLAIN_TEXT_FORMAT {
        APPLE_PLAIN_TEXT_TYPE
    } else {
        format
    })
}
