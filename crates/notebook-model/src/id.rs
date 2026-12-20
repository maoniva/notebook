use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// A moment, as whole milliseconds since the Unix epoch in UTC.
///
/// Nothing in this crate reads the clock: a time always comes from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(i64);

impl Time {
    /// The time `millis` milliseconds after the Unix epoch.
    #[must_use]
    pub const fn from_unix_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// Milliseconds since the Unix epoch.
    #[must_use]
    pub const fn unix_millis(self) -> i64 {
        self.0
    }

    /// The time `duration` after this one, to the millisecond, kept within `i64` milliseconds.
    #[must_use]
    pub fn after(self, duration: std::time::Duration) -> Self {
        let millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        Self(self.0.saturating_add(millis))
    }

    /// How long after `earlier` this time is, or zero when it is before it.
    #[must_use]
    pub fn since(self, earlier: Self) -> std::time::Duration {
        let millis = self.0.saturating_sub(earlier.0);
        std::time::Duration::from_millis(u64::try_from(millis).unwrap_or(0))
    }
}

/// An id made on the device: 16 bytes laid out as a UUID of version 7.
///
/// The first 48 bits are the milliseconds of the time it was made, so ids made one after another are close in
/// value. The other bits are the version and variant and 74 random bits, which keep two devices from making the
/// same id.
///
/// It is written as a UUID: 32 lowercase hexadecimal digits in groups of 8, 4, 4, 4 and 12, joined by hyphens, and
/// read back from that text form alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id([u8; 16]);

const TIME_BITS_MASK: u64 = (1 << 48) - 1;

const HYPHENS_BEFORE_BYTES: [usize; 4] = [4, 6, 8, 10];
const TEXT_LENGTH: usize = 36;

impl Id {
    /// Makes an id from the time it is made and 10 random bytes, of which 74 bits are used.
    ///
    /// A time before the Unix epoch counts as the epoch itself.
    #[must_use]
    pub fn new(time: Time, random: [u8; 10]) -> Self {
        let millis = u64::try_from(time.unix_millis()).unwrap_or(0) & TIME_BITS_MASK;
        let mut bytes = [0; 16];
        bytes[..6].copy_from_slice(&millis.to_be_bytes()[2..]);
        bytes[6] = 0x70 | (random[0] & 0x0f);
        bytes[7] = random[1];
        bytes[8] = 0x80 | (random[2] & 0x3f);
        bytes[9..].copy_from_slice(&random[3..]);
        Self(bytes)
    }

    /// The time it was made, to the millisecond, as its first 48 bits hold it.
    #[must_use]
    pub fn time(self) -> Time {
        let mut millis = [0; 8];
        millis[2..].copy_from_slice(&self.0[..6]);
        Time::from_unix_millis(i64::from_be_bytes(millis))
    }

    /// Takes the 16 bytes of an id, such as one read back from storage.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The id's 16 bytes.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (place, byte) in self.0.iter().enumerate() {
            if HYPHENS_BEFORE_BYTES.contains(&place) {
                f.write_str("-")?;
            }
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

/// Why text is not an id's text form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdTextError;

impl fmt::Display for IdTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an id is written as a UUID: 32 lowercase hexadecimal digits in groups of 8, 4, 4, 4 and 12")
    }
}

impl Error for IdTextError {}

impl FromStr for Id {
    type Err = IdTextError;

    fn from_str(text: &str) -> Result<Self, IdTextError> {
        if text.len() != TEXT_LENGTH {
            return Err(IdTextError);
        }
        let mut rest = text.as_bytes();
        let mut bytes = [0; 16];
        for (place, byte) in bytes.iter_mut().enumerate() {
            if HYPHENS_BEFORE_BYTES.contains(&place) {
                rest = rest.strip_prefix(b"-").ok_or(IdTextError)?;
            }
            let (&[high, low], after) = rest.split_first_chunk::<2>().ok_or(IdTextError)?;
            *byte = (digit_value(high)? << 4) | digit_value(low)?;
            rest = after;
        }
        Ok(Self(bytes))
    }
}

const fn digit_value(character: u8) -> Result<u8, IdTextError> {
    match character {
        b'0'..=b'9' => Ok(character - b'0'),
        b'a'..=b'f' => Ok(character - b'a' + 10),
        _ => Err(IdTextError),
    }
}

/// The id of a notebook.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NotebookId(Id);

impl fmt::Display for NotebookId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl NotebookId {
    /// Names a notebook by its id.
    #[must_use]
    pub const fn new(id: Id) -> Self {
        Self(id)
    }

    /// The id.
    #[must_use]
    pub const fn id(self) -> Id {
        self.0
    }
}

/// The id of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(Id);

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl NoteId {
    /// Names a note by its id.
    #[must_use]
    pub const fn new(id: Id) -> Self {
        Self(id)
    }

    /// The id.
    #[must_use]
    pub const fn id(self) -> Id {
        self.0
    }
}

/// The id of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(Id);

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl BlockId {
    /// Names a block by its id.
    #[must_use]
    pub const fn new(id: Id) -> Self {
        Self(id)
    }

    /// The id.
    #[must_use]
    pub const fn id(self) -> Id {
        self.0
    }
}
