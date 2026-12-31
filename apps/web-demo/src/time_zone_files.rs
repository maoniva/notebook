use std::cell::RefCell;

use host_contract::TimeZoneOffsets;

thread_local! {
    pub static ZONE: RefCell<TimeZoneOffsets> = RefCell::new(TimeZoneOffsets::utc());
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeZoneFiles;

impl TimeZoneFiles {
    pub fn read_time_zone(&self) -> TimeZoneOffsets {
        ZONE.with_borrow(Clone::clone)
    }
}
