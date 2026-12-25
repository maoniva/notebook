use std::path::Path;

use host_contract::TimeZoneOffsets;
use host_shared::zone_file::time_zone_offsets_from_zone_file;

use crate::script::words::Values;

const ZONE_FILES_FOLDER: &str = "/usr/share/zoneinfo";

/// The time zone the next word names, `UTC` or an IANA name such as `America/New_York`, read from the machine's zone
/// file of that name.
pub fn read_time_zone(values: &mut Values<'_>) -> Result<TimeZoneOffsets, String> {
    let name = &values
        .word("a time zone, such as UTC or America/New_York")?
        .text;
    if name == "UTC" {
        return Ok(TimeZoneOffsets::utc());
    }
    if name.starts_with('/') || name.split('/').any(|part| part == "..") {
        return Err(format!(
            "the time zone {name} is not a name under {ZONE_FILES_FOLDER}"
        ));
    }
    let path = Path::new(ZONE_FILES_FOLDER).join(name);
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("there is no time zone {name}: {}: {error}", path.display()))?;
    time_zone_offsets_from_zone_file(&bytes)
        .map_err(|problem| format!("the zone file of {name} does not read: {problem:?}"))
}
