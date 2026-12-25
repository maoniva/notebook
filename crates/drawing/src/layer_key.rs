const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_PRIME: u64 = 0x0100_0000_01b3;

/// The key of a layer group at the root of everything that is given a key.
pub const ROOT_LAYER_KEY: u64 = HASH_START;

/// The key one step of `bytes` further from `key`.
///
/// It is an FNV-1a hash of every step from the root, so that the same steps give the same key on every frame. A first byte of 0xff marks the step of a list's row, and one of 0xfe that of
/// a stretch.
pub fn layer_key_after(key: u64, bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(key, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(HASH_PRIME)
    })
}
