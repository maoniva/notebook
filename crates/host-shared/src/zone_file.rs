use std::sync::Arc;

use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};

use crate::offset_changes::{OFFSETS_END_UNIX_SECONDS, push_if_offset_changes};

mod footer_rule;
mod zone_file_blocks;

use footer_rule::FooterRule;
use zone_file_blocks::ZoneFileBlock;

/// Why the bytes given for a zone file do not read as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneFileProblem {
    /// They do not start as a compiled zone file (`TZif`) does.
    NotAZoneFile,
    /// They end before the counts in the file's header say they do.
    CutShort,
    /// The file names no offset, or a change names an offset it does not hold.
    NoSuchOffset,
    /// The rule at the end of the file, for the times after its listed changes, does not read.
    FooterRuleDoesNotRead,
}

/// The offsets from UTC a compiled zone file (`TZif`, RFC 8536) gives from 1970 to 2100: the changes it lists, then
/// its footer rule carried on to 2100.
///
/// When the listed changes stop at or before the start of 1970 and the file has a footer rule, the offset then is the
/// footer rule's.
///
/// A change to the same offset, such as a new name for the same time, is left out, and of two changes at the same
/// time only the later in the file holds.
///
/// # Errors
///
/// When `bytes` do not read as a zone file: [`ZoneFileProblem`] says why.
pub fn time_zone_offsets_from_zone_file(bytes: &[u8]) -> Result<TimeZoneOffsets, ZoneFileProblem> {
    let (block, footer) = ZoneFileBlock::read_latest(bytes)?;
    let footer_rule = footer.map(FooterRule::read).transpose()?;
    let listed = block.listed_changes()?;
    let last_listed = listed.last().map_or(0, |change| change.at_unix_seconds);
    let offset_before_the_listed_changes_seconds =
        block.offset_before_the_listed_changes_seconds()?;
    let first_offset_seconds = match footer_rule {
        Some(rule) if last_listed <= 0 => rule.offset_seconds_at_1970(),
        _ => listed
            .iter()
            .take_while(|change| change.at_unix_seconds <= 0)
            .last()
            .map_or(offset_before_the_listed_changes_seconds, |change| {
                change.offset_seconds
            }),
    };
    let carried_on = footer_rule
        .map(|rule| rule.changes_since_1970_between(last_listed, OFFSETS_END_UNIX_SECONDS))
        .unwrap_or_default();
    let in_range = |change: &TimeZoneOffsetChange| {
        change.at_unix_seconds > 0 && change.at_unix_seconds < OFFSETS_END_UNIX_SECONDS
    };
    let mut changes: Vec<TimeZoneOffsetChange> = Vec::new();
    for change in listed.into_iter().chain(carried_on).filter(in_range) {
        if changes
            .last()
            .is_some_and(|last| last.at_unix_seconds == change.at_unix_seconds)
        {
            changes.pop();
        }
        push_if_offset_changes(&mut changes, first_offset_seconds, change);
    }
    Ok(TimeZoneOffsets {
        first_offset_seconds,
        changes: Arc::from(changes),
    })
}
