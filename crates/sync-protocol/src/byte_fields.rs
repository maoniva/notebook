use std::fmt;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serializer};

use crate::base64url::{decode_base64url, encode_base64url};

pub fn serialize_base64url<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&encode_base64url(bytes))
}

pub fn deserialize_base64url<'de, D: Deserializer<'de>>(
    deserializer: D,
    smallest: usize,
    largest: usize,
) -> Result<Vec<u8>, D::Error> {
    let text = String::deserialize(deserializer)?;
    let longest_text = (largest * 4).div_ceil(3);
    let bytes = (text.len() <= longest_text)
        .then(|| decode_base64url(&text))
        .flatten();
    bytes
        .filter(|bytes| (smallest..=largest).contains(&bytes.len()))
        .ok_or_else(|| {
            D::Error::custom(format!(
                "must be base64url of {smallest} to {largest} bytes"
            ))
        })
}

pub fn write_hex(bytes: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    bytes.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
}

macro_rules! fixed_bytes {
    ($doc:literal, $name:ident, $length:expr) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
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
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $crate::byte_fields::serialize_base64url(&self.0, serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let bytes =
                    $crate::byte_fields::deserialize_base64url(deserializer, $length, $length)?;
                bytes
                    .try_into()
                    .map(Self)
                    .map_err(|_: Vec<u8>| serde::de::Error::custom("wrong length"))
            }
        }
    };
}

macro_rules! bounded_bytes {
    ($doc:literal, $name:ident, $smallest:expr, $largest:expr) => {
        #[doc = $doc]
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub struct $name(Vec<u8>);

        impl $name {
            #[doc = "The fewest bytes it may hold."]
            pub const SMALLEST: usize = $smallest;
            #[doc = "The most bytes it may hold."]
            pub const LARGEST: usize = $largest;

            #[doc = "The value of these bytes, or `None` when there are too few or too many."]
            #[must_use]
            pub fn new(bytes: Vec<u8>) -> Option<Self> {
                (Self::SMALLEST..=Self::LARGEST)
                    .contains(&bytes.len())
                    .then_some(Self(bytes))
            }

            #[doc = "The bytes."]
            #[must_use]
            pub fn bytes(&self) -> &[u8] {
                &self.0
            }

            #[doc = "The bytes, given up."]
            #[must_use]
            pub fn into_bytes(self) -> Vec<u8> {
                self.0
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({} bytes)", stringify!($name), self.0.len())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $crate::byte_fields::serialize_base64url(&self.0, serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $crate::byte_fields::deserialize_base64url(deserializer, $smallest, $largest)
                    .map(Self)
            }
        }
    };
}

macro_rules! public_debug {
    ($name:ident) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}(", stringify!($name))?;
                $crate::byte_fields::write_hex(&self.0, f)?;
                write!(f, ")")
            }
        }
    };
}

macro_rules! secret_debug {
    ($name:ident) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}(secret)", stringify!($name))
            }
        }
    };
}

pub(crate) use {bounded_bytes, fixed_bytes, public_debug, secret_debug};
