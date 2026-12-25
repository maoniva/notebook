use std::ops::Range;

use host_contract::input_offset_from_utf16;
use objc2_foundation::NSRange;

/// The UTF-8 bytes of `text` that `range`, which Apple's libraries count in UTF-16 code units, covers.
#[must_use]
pub fn bytes_of_platform_range(text: &str, range: NSRange) -> Range<usize> {
    let offset = |units| input_offset_from_utf16(text, units).0;
    offset(range.location)..offset(range.location + range.length)
}
