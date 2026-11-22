use std::fmt;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::base64url::{decode_base64url, encode_base64url};
use crate::byte_fields::{public_debug, secret_debug};

fn decode_exactly<const N: usize>(text: &str) -> Option<[u8; N]> {
    let canonical_length = (N * 4).div_ceil(3);
    if text.len() != canonical_length {
        return None;
    }
    decode_base64url(text)?.try_into().ok()
}

macro_rules! base64url_identifier {
    ($doc:literal, $name:ident, $length:expr, $description:expr) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; $length]);

        impl $name {
            #[doc = "The value of these bytes."]
            #[must_use]
            pub const fn new(bytes: [u8; $length]) -> Self {
                Self(bytes)
            }

            #[doc = "The bytes."]
            #[must_use]
            pub const fn bytes(&self) -> &[u8; $length] {
                &self.0
            }

            #[doc = "The value written as unpadded base64url, the server's form."]
            #[must_use]
            pub fn to_text(&self) -> String {
                encode_base64url(&self.0)
            }

            #[doc = "The value `text` writes, or `None` unless it is the server's form of exactly this many bytes."]
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                decode_exactly(text).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.to_text())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                Self::parse(&text).ok_or_else(|| D::Error::custom(concat!("must be ", $description)))
            }
        }
    };
}

base64url_identifier!(
    "The id of a library, its 16 bytes, written as 22 characters.",
    LibraryId,
    16,
    "a library id"
);

base64url_identifier!(
    "The id of a device: the SHA-256 of its public key's SPKI encoding, written as 43 characters.",
    DeviceId,
    32,
    "a device id"
);

base64url_identifier!(
    "The token that signs a device's requests in, made by the server, written as 43 characters.",
    SessionToken,
    32,
    "a session token"
);

public_debug!(LibraryId);
public_debug!(DeviceId);
secret_debug!(SessionToken);

/// A text the protocol refuses because it breaks the rule of its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAllowed {
    description: &'static str,
}

impl fmt::Display for NotAllowed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "must be {}", self.description)
    }
}

impl std::error::Error for NotAllowed {}

const fn is_name_character(character: u8) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, b'.' | b'_' | b':' | b'-')
}

macro_rules! checked_text {
    ($doc:literal, $name:ident, $description:expr, $rule:expr) => {
        #[doc = $doc]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            #[doc = "The value `text`, or `None` when it breaks the field's rule."]
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                let rule: fn(&[u8]) -> bool = $rule;
                rule(text.as_bytes()).then(|| Self(text.to_owned()))
            }

            #[doc = "The text."]
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = NotAllowed;

            fn try_from(text: String) -> Result<Self, NotAllowed> {
                Self::parse(&text).ok_or(NotAllowed {
                    description: $description,
                })
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

checked_text!(
    "The name of a record: 1 to 160 of `A-Z a-z 0-9 . _ : -`, starting with a letter or digit.",
    RecordName,
    "a record name",
    |text| {
        (1..=160).contains(&text.len())
            && text[0].is_ascii_alphanumeric()
            && text.iter().all(|character| is_name_character(*character))
    }
);

checked_text!(
    "The kind of a record: 1 to 16 of `a-z 0-9`, starting with a letter.",
    RecordKind,
    "a record kind",
    |text| {
        (1..=16).contains(&text.len())
            && text[0].is_ascii_lowercase()
            && text
                .iter()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
    }
);

checked_text!(
    "Which device wrote a record's copy, as the writer says: 1 to 64 of `A-Z a-z 0-9 . _ : -`.",
    Writer,
    "a writer",
    |text| (1..=64).contains(&text.len())
        && text.iter().all(|character| is_name_character(*character))
);

checked_text!(
    "The message of a refused request: at most 500 UTF-16 units, as the server counts them.",
    RefusalMessage,
    "a message",
    |text| std::str::from_utf8(text).is_ok_and(|text| text.encode_utf16().count() <= 500)
);
