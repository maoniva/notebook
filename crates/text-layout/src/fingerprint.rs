const LAYOUT_LIBRARY: &str = "parley 0.13.0";

const LAYOUT_RULES_VERSION: u64 = 2;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

const fn mix(hash: u64, word: u64) -> u64 {
    (hash ^ word).wrapping_mul(FNV_PRIME)
}

const fn mix_bytes(hash: u64, bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let mut hash = hash;
    let mut index = 0;
    while index < words.len() {
        hash = mix(hash, u64::from_le_bytes(words[index]));
        index += 1;
    }
    index = 0;
    while index < rest.len() {
        hash = mix(hash, rest[index] as u64);
        index += 1;
    }
    mix(hash, bytes.len() as u64)
}

const FONT_FILE_HEAD_LENGTH: usize = 4096;

pub fn font_file_identity(font_file: &[u8]) -> Vec<u8> {
    let head = &font_file[..font_file.len().min(FONT_FILE_HEAD_LENGTH)];
    let mut identity = (font_file.len() as u64).to_le_bytes().to_vec();
    identity.extend_from_slice(head);
    identity
}

/// The layout library, the version of the layout rules and the font files of each of `bundled_families`, in their
/// order, mixed into one hash, which a build works out once, as it compiles.
pub const fn bundled_layout_hash(bundled_families: &[&[&[u8]]]) -> u64 {
    let mut hash = mix(
        mix_bytes(FNV_OFFSET_BASIS, LAYOUT_LIBRARY.as_bytes()),
        LAYOUT_RULES_VERSION,
    );
    let mut family = 0;
    while family < bundled_families.len() {
        let font_files = bundled_families[family];
        let mut file = 0;
        while file < font_files.len() {
            hash = mix_bytes(hash, font_files[file]);
            file += 1;
        }
        family += 1;
    }
    hash
}

pub fn layout_fingerprint(bundled_layout_hash: u64, emoji_font_identity: Option<&[u8]>) -> [u8; 8] {
    emoji_font_identity
        .map_or(bundled_layout_hash, |identity| {
            mix_bytes(bundled_layout_hash, identity)
        })
        .to_le_bytes()
}

pub const fn fingerprint_with_bytes(layout_fingerprint: [u8; 8], bytes: &[u8]) -> [u8; 8] {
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
