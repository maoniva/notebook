use std::ffi::OsString;
use std::path::{Path, PathBuf};

use host_contract::TimeZoneOffsets;
use host_shared::zone_file::time_zone_offsets_from_zone_file;

/// Where the Linux host reads the person's time zone, as the C library does: the zone the `TZ` variable names when
/// it is set, or else the local time file.
///
/// `TZ` names a compiled zone file by its whole path, or by its path in the zone folder, either after an optional
/// `:`. An empty `TZ` is UTC, and so is a zone whose file does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeZoneFiles {
    /// The `TZ` variable's value, when it is set.
    pub tz_variable: Option<OsString>,
    /// The file that holds the machine's zone when `TZ` is not set, `/etc/localtime` on the platform.
    pub local_time_file: PathBuf,
    /// The folder of compiled zone files that a zone's name is read in, `/usr/share/zoneinfo` on the platform.
    pub zone_folder: PathBuf,
}

impl TimeZoneFiles {
    /// The platform's own: `TZ` as the program was started with it, `/etc/localtime` and `/usr/share/zoneinfo`.
    #[must_use]
    pub fn platform() -> Self {
        Self {
            tz_variable: std::env::var_os("TZ"),
            local_time_file: PathBuf::from("/etc/localtime"),
            zone_folder: PathBuf::from("/usr/share/zoneinfo"),
        }
    }

    /// The zone the files hold now.
    #[must_use]
    pub fn time_zone(&self) -> TimeZoneOffsets {
        self.zone_file()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| time_zone_offsets_from_zone_file(&bytes).ok())
            .unwrap_or_else(TimeZoneOffsets::utc)
    }

    fn zone_file(&self) -> Option<PathBuf> {
        let Some(tz_variable) = &self.tz_variable else {
            return Some(self.local_time_file.clone());
        };
        let bytes = tz_variable.as_encoded_bytes();
        let zone_name = bytes.strip_prefix(b":").unwrap_or(bytes);
        if zone_name.is_empty() {
            return None;
        }
        let zone_path = Path::new(std::str::from_utf8(zone_name).ok()?);
        Some(self.zone_folder.join(zone_path))
    }
}
