use std::fmt;

/// The largest whole number a JavaScript number holds exactly, and so the largest the server sends.
pub const LARGEST_EXACT_NUMBER: u64 = 9_007_199_254_740_991;

/// A number the protocol refuses because it falls outside the range its field allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange {
    /// The smallest the field allows.
    pub smallest: u64,
    /// The largest the field allows.
    pub largest: u64,
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "must be an integer from {} to {}",
            self.smallest, self.largest
        )
    }
}

impl std::error::Error for OutOfRange {}

macro_rules! bounded_number {
    ($doc:literal, $name:ident, $smallest:expr, $largest:expr) => {
        #[doc = $doc]
        #[derive(
            Clone,
            Copy,
            Debug,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            serde::Serialize,
            serde::Deserialize,
        )]
        #[serde(try_from = "u64", into = "u64")]
        pub struct $name(u64);

        impl $name {
            #[doc = "The smallest value the field allows."]
            pub const SMALLEST: Self = Self($smallest);
            #[doc = "The largest value the field allows."]
            pub const LARGEST: Self = Self($largest);

            #[doc = "The value `value`, or `None` outside the field's range."]
            #[must_use]
            pub const fn new(value: u64) -> Option<Self> {
                match value {
                    $smallest..=$largest => Some(Self(value)),
                    _ => None,
                }
            }

            #[doc = "The number."]
            #[must_use]
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl TryFrom<u64> for $name {
            type Error = OutOfRange;

            fn try_from(value: u64) -> Result<Self, OutOfRange> {
                Self::new(value).ok_or(OutOfRange {
                    smallest: $smallest,
                    largest: $largest,
                })
            }
        }

        impl From<$name> for u64 {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

bounded_number!(
    "Which life of a library a cursor and a push belong to. Every library stays at its first, 1.",
    Generation,
    1,
    2_147_483_647
);

bounded_number!(
    "The server's sequence number of the write that made a record's copy.",
    Version,
    1,
    LARGEST_EXACT_NUMBER
);

bounded_number!(
    "A place in the server's sequence of writes, from 0 before the first: a cursor's position and its floor.",
    Sequence,
    0,
    LARGEST_EXACT_NUMBER
);

bounded_number!(
    "A time in whole milliseconds since the Unix epoch, in UTC.",
    Timestamp,
    0,
    LARGEST_EXACT_NUMBER
);

bounded_number!(
    "How many devices a library has admitted by proof, which names the proof the next admission uses. It is at most the largest number of four bytes, since a proof's info holds it in four.",
    AdmissionCounter,
    0,
    4_294_967_295
);

bounded_number!(
    "How many seconds a refused device waits before it asks again.",
    RetryAfter,
    1,
    86_400
);

impl Default for Sequence {
    fn default() -> Self {
        Self::SMALLEST
    }
}

impl Default for Timestamp {
    fn default() -> Self {
        Self::SMALLEST
    }
}

impl Default for AdmissionCounter {
    fn default() -> Self {
        Self::SMALLEST
    }
}

impl Timestamp {
    /// Whether this time, as an expiry, has come by `now`: a thing that expires at this time is alive until the
    /// millisecond before.
    #[must_use]
    pub const fn has_passed(self, now: Self) -> bool {
        now.0 >= self.0
    }
}

impl AdmissionCounter {
    /// The counter as the four bytes, big-endian, that close a proof's info.
    #[must_use]
    pub fn to_be_bytes(self) -> [u8; 4] {
        u32::try_from(self.0).unwrap_or(u32::MAX).to_be_bytes()
    }

    /// The counter after one more admission, or `None` past the largest.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        Self::new(self.0 + 1)
    }
}

/// How long something the server issues stays alive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetime {
    milliseconds: u64,
}

/// A sign-in challenge lives 60 seconds.
pub const CHALLENGE_LIFETIME: Lifetime = Lifetime {
    milliseconds: 60_000,
};

/// A session lives 7 days.
pub const SESSION_LIFETIME: Lifetime = Lifetime {
    milliseconds: 604_800_000,
};

impl Lifetime {
    /// The lifetime in milliseconds.
    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        self.milliseconds
    }

    /// When something issued at `issued` expires, no later than the largest time.
    #[must_use]
    pub fn expiry(self, issued: Timestamp) -> Timestamp {
        Timestamp(
            issued
                .0
                .saturating_add(self.milliseconds)
                .min(LARGEST_EXACT_NUMBER),
        )
    }
}
