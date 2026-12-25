const HASH_PRIME: u64 = 0x0100_0000_01b3;
const ROW_STEP: u8 = 0xff;
const STRETCH_STEP: u8 = 0xfe;

/// The hash of a place reached by no steps, where every path starts.
pub const HASH_OF_NO_STEPS: u64 = 0xcbf2_9ce4_8422_2325;

/// The hash one step further than `hash`, into the item or child at `index` of what `hash` stands for.
///
/// Hashes of steps are what layer groups' keys, views' paths and the places of slots are made of. Each is an FNV-1a
/// hash of every step, so that the same steps give the same hash on every frame.
///
/// # Panics
///
/// If `index` is more than a `u64` counts, which no machine the app runs on has.
#[must_use]
pub fn hash_after_index(hash: u64, index: usize) -> u64 {
    hash_after_bytes(hash, bytes_of(index))
}

/// The hash one step further than `hash`, into a list's row of `key`: a marker byte more than the step into an index,
/// so that the two are told apart.
#[must_use]
pub fn hash_after_row(hash: u64, key: u64) -> u64 {
    hash_after_bytes(hash, marked(ROW_STEP, key.to_le_bytes()))
}

pub fn hash_after_stretch(hash: u64, number: usize) -> u64 {
    hash_after_bytes(hash, marked(STRETCH_STEP, bytes_of(number)))
}

pub fn hash_after_bytes(hash: u64, bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(hash, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(HASH_PRIME)
    })
}

fn marked(marker: u8, bytes: [u8; 8]) -> impl Iterator<Item = u8> {
    std::iter::once(marker).chain(bytes)
}

fn bytes_of(count: usize) -> [u8; 8] {
    u64::try_from(count)
        .expect("a count of things in memory fits a u64")
        .to_le_bytes()
}
