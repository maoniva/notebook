use objc2::rc::Retained;
use objc2_foundation::NSString;

pub fn units(text: &NSString) -> Vec<u16> {
    text.to_string().encode_utf16().collect()
}

pub fn ns_string(units: &[u16]) -> Retained<NSString> {
    NSString::from_str(&String::from_utf16_lossy(units))
}
