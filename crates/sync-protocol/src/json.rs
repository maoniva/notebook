use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// A body the protocol refuses: not JSON, or JSON that breaks a rule of the body it should be.
#[derive(Debug)]
pub struct ProtocolError(serde_json::Error);

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ProtocolError {}

/// The body `text` holds, refusing a field the body does not have, a missing field, and every value its field's
/// rule refuses.
///
/// # Errors
///
/// A [`ProtocolError`] that says what is wrong and where.
pub fn parse_json<T: DeserializeOwned>(text: &str) -> Result<T, ProtocolError> {
    serde_json::from_str(text).map_err(ProtocolError)
}

/// The body written as JSON, with its fields in the order the server writes them.
///
/// # Panics
///
/// Never: every body of the protocol is a JSON object with text keys.
#[must_use]
pub fn to_json<T: Serialize>(body: &T) -> String {
    serde_json::to_string(body).expect("every body of the protocol is a JSON object with text keys")
}

pub fn required<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

pub fn at_most<'de, D, T, const LARGEST: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    let list = Vec::<T>::deserialize(deserializer)?;
    if list.len() > LARGEST {
        return Err(serde::de::Error::custom(format!(
            "must be a list of at most {LARGEST} items"
        )));
    }
    Ok(list)
}

/// The fields of a tagged body that has none of its own, which refuses a field beside its tag.
pub struct NoFields;

impl<'de> Deserialize<'de> for NoFields {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(NoFieldsVisitor)
    }
}

struct NoFieldsVisitor;

impl<'de> serde::de::Visitor<'de> for NoFieldsVisitor {
    type Value = NoFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("no fields beside the tag")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<NoFields, A::Error> {
        map.next_key::<String>()?.map_or(Ok(NoFields), |field| {
            Err(serde::de::Error::unknown_field(&field, &[]))
        })
    }
}
