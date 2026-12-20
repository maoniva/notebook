use std::sync::Arc;

use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};

mod footer_rule;
mod zone_file_blocks;

use footer_rule::FooterRule;
use zone_file_blocks::ZoneFileBlock;

/// The start of 2100, in seconds since the Unix epoch: the offsets a zone file gives stop before it.
pub const OFFSETS_END_UNIX_SECONDS: i64 = 4_102_444_800;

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
/// A change to the same offset, such as a new name for the same time, is left out.
///
/// # Errors
///
/// When `bytes` do not read as a zone file: [`ZoneFileProblem`] says why.
pub fn time_zone_offsets_from_zone_file(bytes: &[u8]) -> Result<TimeZoneOffsets, ZoneFileProblem> {
    let (block, footer) = ZoneFileBlock::read_latest(bytes)?;
    let footer_rule = footer.map(FooterRule::read).transpose()?;
    let listed = block.listed_changes()?;
    let first_offset_seconds = listed
        .iter()
        .take_while(|change| change.at_unix_seconds <= 0)
        .last()
        .map_or(block.first_offset_seconds()?, |change| {
            change.offset_seconds
        });
    let last_listed = listed.last().map_or(0, |change| change.at_unix_seconds);
    let carried_on = footer_rule
        .map(|rule| rule.changes_between(last_listed, OFFSETS_END_UNIX_SECONDS))
        .unwrap_or_default();
    let mut changes: Vec<TimeZoneOffsetChange> = Vec::new();
    let mut offset_seconds = first_offset_seconds;
    for change in listed.into_iter().chain(carried_on) {
        let in_range =
            change.at_unix_seconds > 0 && change.at_unix_seconds < OFFSETS_END_UNIX_SECONDS;
        if in_range && change.offset_seconds != offset_seconds {
            offset_seconds = change.offset_seconds;
            changes.push(change);
        }
    }
    Ok(TimeZoneOffsets {
        first_offset_seconds,
        changes: Arc::from(changes),
    })
}
