use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use host_contract::TimeZoneOffsets;
use host_shared::zone_file::time_zone_offsets_from_zone_file;

const PLATFORM_ZONE_FOLDER: &str = "/usr/share/zoneinfo";

/// Where the Linux host reads the person's time zone, as the C library does: the zone the `TZ` variable names when
/// it is set, or else the local time file.
///
/// `TZ` names a compiled zone file by its whole path, or by its path in the zone folder, which `TZDIR` chooses when it
/// is set, either after an optional `:`. An empty `TZ` is UTC, and so is a zone whose file does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeZoneFiles {
    /// The `TZ` variable's value, when it is set.
    pub tz_variable: Option<OsString>,
    /// The file that holds the machine's zone when `TZ` is not set, `/etc/localtime` on the platform.
    pub local_time_file: PathBuf,
    /// The folder of compiled zone files that a zone's name is read in.
    pub zone_folder: PathBuf,
}

impl TimeZoneFiles {
    /// The platform's own: `TZ` and `TZDIR` as the program was started with them, and `/etc/localtime`.
    #[must_use]
    pub fn platform() -> Self {
        Self::from_variables(std::env::var_os("TZ"), std::env::var_os("TZDIR"))
    }

    /// The files the variables `TZ` and `TZDIR` name, with `/etc/localtime`. The zone folder is the one `TZDIR` names
    /// when it is set and not empty, as the C library takes it, or else `/usr/share/zoneinfo`.
    #[must_use]
    pub fn from_variables(tz_variable: Option<OsString>, tzdir_variable: Option<OsString>) -> Self {
        let zone_folder = tzdir_variable
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| PathBuf::from(PLATFORM_ZONE_FOLDER), PathBuf::from);
        Self {
            tz_variable,
            local_time_file: PathBuf::from("/etc/localtime"),
            zone_folder,
        }
    }

    /// Reads the zone the files hold now.
    #[must_use]
    pub fn read_time_zone(&self) -> TimeZoneOffsets {
        self.zone_file_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| time_zone_offsets_from_zone_file(&bytes).ok())
            .unwrap_or_else(TimeZoneOffsets::utc)
    }

    fn zone_file_path(&self) -> Option<PathBuf> {
        let Some(tz_variable) = &self.tz_variable else {
            return Some(self.local_time_file.clone());
        };
        let bytes = tz_variable.as_bytes();
        let zone_name = bytes.strip_prefix(b":").unwrap_or(bytes);
        if zone_name.is_empty() {
            return None;
        }
        Some(
            self.zone_folder
                .join(Path::new(OsStr::from_bytes(zone_name))),
        )
    }
}
