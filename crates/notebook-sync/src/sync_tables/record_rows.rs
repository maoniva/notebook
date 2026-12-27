use notebook_store::{ContentId, StoreError, Value};
use sync_protocol::Version;

use super::stored_values::{bad_row, number};

/// What this device and the server last agreed on for one record: the server's version, and the payload as the
/// base of the next merge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreed {
    /// The server's version, or `None` when the bytes are kept and the version is not.
    pub version: Option<Version>,
    /// The payload last agreed.
    pub base: Vec<u8>,
}

/// A record a pull from the start has not seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnconfirmedRecord {
    /// The record.
    pub id: ContentId,
    /// Whether nothing shows that the library ever held it, as for a record of a device that joined and has not
    /// pushed it.
    pub never_held: bool,
}

pub fn agreed_from_row(version: &Value, base: &Value) -> Result<Agreed, StoreError> {
    let version = match *version {
        Value::Integer(version) => Some(number(version, Version::new)?),
        _ => None,
    };
    let Value::Bytes(base) = base else {
        return Err(bad_row("a record's base is not bytes"));
    };
    Ok(Agreed {
        version,
        base: base.clone(),
    })
}
