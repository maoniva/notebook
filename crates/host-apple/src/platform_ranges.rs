use std::ops::Range;

use host_contract::{InputOffset, input_offset_from_utf16, utf16_from_input_offset};
use objc2_foundation::NSRange;

/// The UTF-8 bytes of `text` that `range`, which Apple's libraries count in UTF-16 code units, covers.
#[must_use]
pub fn bytes_of_platform_range(text: &str, range: NSRange) -> Range<usize> {
    let offset = |units| input_offset_from_utf16(text, units).0;
    offset(range.location)..offset(range.location + range.length)
}

/// `range`, UTF-8 bytes of `text`, in the UTF-16 code units Apple's libraries count in.
#[must_use]
pub fn platform_range(text: &str, range: &Range<usize>) -> NSRange {
    let units = |offset| utf16_from_input_offset(text, InputOffset(offset));
    let start = units(range.start);
    NSRange::new(start, units(range.end) - start)
}
