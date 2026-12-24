const LAYOUT_LIBRARY: &str = "parley 0.13.0";

const LAYOUT_RULES_VERSION: u64 = 2;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

const fn mix(hash: u64, word: u64) -> u64 {
    (hash ^ word).wrapping_mul(FNV_PRIME)
}

fn mix_bytes(hash: u64, bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let hash = words
        .iter()
        .fold(hash, |hash, word| mix(hash, u64::from_le_bytes(*word)));
    let hash = rest
        .iter()
        .fold(hash, |hash, &byte| mix(hash, u64::from(byte)));
    mix(hash, bytes.len() as u64)
}

const FONT_FILE_HEAD_LENGTH: usize = 4096;

pub fn font_file_identity(font_file: &[u8]) -> Vec<u8> {
    let head = &font_file[..font_file.len().min(FONT_FILE_HEAD_LENGTH)];
    let mut identity = (font_file.len() as u64).to_le_bytes().to_vec();
    identity.extend_from_slice(head);
    identity
}

pub fn layout_fingerprint<'a>(
    bundled_font_files: impl Iterator<Item = &'a &'static [u8]>,
    emoji_font_identity: Option<&[u8]>,
) -> [u8; 8] {
    let hash = mix_bytes(FNV_OFFSET_BASIS, LAYOUT_LIBRARY.as_bytes());
    let hash = mix(hash, LAYOUT_RULES_VERSION);
    let hash = bundled_font_files.fold(hash, |hash, font_file| mix_bytes(hash, font_file));
    emoji_font_identity
        .map_or(hash, |identity| mix_bytes(hash, identity))
        .to_le_bytes()
}

pub fn fingerprint_with_bytes(layout_fingerprint: [u8; 8], bytes: &[u8]) -> [u8; 8] {
    mix_bytes(u64::from_le_bytes(layout_fingerprint), bytes).to_le_bytes()
}

/// A layout fingerprint with `values` mixed in, in their order.
///
/// The eight bytes differ whenever the fingerprint or any of the values does, for what changes a height beyond the
/// fonts and the way lines break.
#[must_use]
pub fn fingerprint_with(layout_fingerprint: [u8; 8], values: &[u32]) -> [u8; 8] {
    values
        .iter()
        .fold(u64::from_le_bytes(layout_fingerprint), |hash, value| {
            mix(hash, u64::from(*value))
        })
        .to_le_bytes()
}
