const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The bytes as base64url with no padding, as the server writes them.
#[must_use]
pub fn encode_base64url(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let first = group[0];
        let second = group.get(1).copied().unwrap_or(0);
        let third = group.get(2).copied().unwrap_or(0);
        let digits = [
            first >> 2,
            (first & 3) << 4 | second >> 4,
            (second & 15) << 2 | third >> 6,
            third & 63,
        ];
        for digit in &digits[..=group.len()] {
            text.push(char::from(ALPHABET[usize::from(*digit)]));
        }
    }
    text
}

/// The bytes that `text` encodes, or `None` unless it is base64url exactly as the server writes it.
///
/// It refuses padding, any other alphabet, a length that leaves a single character, and bits left over in the last
/// character.
#[must_use]
pub fn decode_base64url(text: &str) -> Option<Vec<u8>> {
    let characters = text.as_bytes();
    if characters.len() % 4 == 1 {
        return None;
    }
    let mut bytes = Vec::with_capacity(characters.len() * 3 / 4);
    for group in characters.chunks(4) {
        let digits = group
            .iter()
            .map(|character| digit_value(*character))
            .collect::<Option<Vec<u8>>>()?;
        let value = digits
            .iter()
            .enumerate()
            .fold(0_u32, |value, (place, digit)| {
                value | u32::from(*digit) << (18 - 6 * place)
            });
        let [_, first, second, third] = value.to_be_bytes();
        let decoded = &[first, second, third][..group.len() - 1];
        let bits_left_over = value & ((1 << (32 - 8 * group.len())) - 1);
        if bits_left_over != 0 {
            return None;
        }
        bytes.extend_from_slice(decoded);
    }
    Some(bytes)
}

const fn digit_value(character: u8) -> Option<u8> {
    match character {
        b'A'..=b'Z' => Some(character - b'A'),
        b'a'..=b'z' => Some(character - b'a' + 26),
        b'0'..=b'9' => Some(character - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}
