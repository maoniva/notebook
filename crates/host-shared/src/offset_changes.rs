use host_contract::TimeZoneOffsetChange;

pub const OFFSETS_END_UNIX_SECONDS: i64 = 4_102_444_800;

pub fn push_if_offset_changes(
    changes: &mut Vec<TimeZoneOffsetChange>,
    first_offset_seconds: i32,
    change: TimeZoneOffsetChange,
) {
    let offset_before = changes
        .last()
        .map_or(first_offset_seconds, |last| last.offset_seconds);
    if change.offset_seconds != offset_before {
        changes.push(change);
    }
}
