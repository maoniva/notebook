use std::error::Error;
use std::fmt;

/// The value that fixes a block's place among the blocks of its note.
///
/// An order key is a non-empty string of bytes whose last byte is not `0x00`. Keys compare byte by byte, with a key
/// that is the start of a longer one coming first, which is how SQLite compares `BLOB`s. A new key can always be
/// made between two neighbours without changing theirs, with [`OrderKey::between`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrderKey(Vec<u8>);

/// Why bytes cannot be an [`OrderKey`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderKeyError {
    /// The bytes are empty.
    Empty,
    /// The last byte is `0x00`, which would leave no room for a key before this one.
    EndsInZero,
}

impl fmt::Display for OrderKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("an order key cannot be empty"),
            Self::EndsInZero => formatter.write_str("an order key cannot end in a zero byte"),
        }
    }
}

impl Error for OrderKeyError {}

const NO_LIMIT: u16 = 256;
const MIDDLE: u16 = 0x80;

impl OrderKey {
    /// Takes the bytes of an order key, such as one read back from storage.
    ///
    /// # Errors
    ///
    /// Returns an error when the bytes are empty or end in `0x00`.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, OrderKeyError> {
        match bytes.last() {
            None => Err(OrderKeyError::Empty),
            Some(0) => Err(OrderKeyError::EndsInZero),
            Some(_) => Ok(Self(bytes)),
        }
    }

    /// The key's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Makes a key greater than `low` and less than `high`, changing neither.
    ///
    /// `low` is `None` at the start of a note, `high` at the end, and both in an empty note. A key added at either end
    /// is barely longer than its neighbour, and repeated inserts into one gap halve it evenly.
    ///
    /// # Panics
    ///
    /// Panics when `low` is not less than `high`.
    #[must_use]
    pub fn between(low: Option<&Self>, high: Option<&Self>) -> Self {
        if let (Some(low), Some(high)) = (low, high) {
            assert!(low < high, "low must come before high: {low:?}, {high:?}");
        }
        let low = low.map_or(&[][..], Self::as_bytes);
        let mut high = high.map(Self::as_bytes);
        let mut new_key = Vec::new();
        for place in 0.. {
            let low_byte = low.get(place).map_or(0, |&byte| u16::from(byte));
            let high_byte = high.map_or(NO_LIMIT, |high| u16::from(high[place]));
            if low_byte == high_byte {
                new_key.push(byte_from(low_byte));
            } else if high_byte == low_byte + 1 {
                new_key.push(byte_from(low_byte));
                high = None;
            } else {
                let low_has_run_out = place >= low.len();
                new_key.push(byte_from(byte_in_gap(low_byte, high_byte, low_has_run_out)));
                break;
            }
        }
        Self(new_key)
    }
}

const fn byte_in_gap(low_byte: u16, high_byte: u16, low_has_run_out: bool) -> u16 {
    match (high_byte == NO_LIMIT, low_has_run_out) {
        (true, false) => low_byte + 1,
        (false, true) => high_byte - 1,
        (true, true) => MIDDLE,
        (false, false) => low_byte + (high_byte - low_byte) / 2,
    }
}

fn byte_from(value: u16) -> u8 {
    u8::try_from(value).expect("a byte of an order key is below 256")
}
