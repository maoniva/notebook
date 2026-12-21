use host_contract::TimeZoneOffsetChange;

use super::ZoneFileProblem;

const MAGIC: &[u8] = b"TZif";
const HEADER_LEN: usize = 44;
const HEADER_COUNTS_START: usize = 20;
const TIME_TYPE_LEN: usize = 6;

#[derive(Clone, Copy)]
struct BlockCounts {
    utc_marker_count: usize,
    standard_marker_count: usize,
    leap_seconds: usize,
    changes: usize,
    time_types: usize,
    name_bytes: usize,
}

impl BlockCounts {
    fn read(header: &[u8]) -> Self {
        let count = |place: usize| {
            header
                .get(HEADER_COUNTS_START + place * 4..HEADER_COUNTS_START + place * 4 + 4)
                .and_then(|word| word.try_into().ok())
                .map_or(0, |word| u32::from_be_bytes(word) as usize)
        };
        Self {
            utc_marker_count: count(0),
            standard_marker_count: count(1),
            leap_seconds: count(2),
            changes: count(3),
            time_types: count(4),
            name_bytes: count(5),
        }
    }

    const fn block_len(self, time_len: usize) -> usize {
        self.changes * (time_len + 1)
            + self.time_types * TIME_TYPE_LEN
            + self.name_bytes
            + self.leap_seconds * (time_len + 4)
            + self.standard_marker_count
            + self.utc_marker_count
    }
}

pub(super) struct ZoneFileBlock<'file> {
    counts: BlockCounts,
    time_len: usize,
    bytes: &'file [u8],
}

impl<'file> ZoneFileBlock<'file> {
    pub(super) fn read_latest(
        file: &'file [u8],
    ) -> Result<(Self, Option<&'file [u8]>), ZoneFileProblem> {
        let first = Self::read_at(file, 0, 4)?;
        let version = file.get(4).copied().unwrap_or(0);
        if version < b'2' {
            return Ok((first, None));
        }
        let second_start = HEADER_LEN + first.counts.block_len(4);
        let second = Self::read_at(file, second_start, 8)?;
        let footer_start = second_start + HEADER_LEN + second.counts.block_len(8);
        let footer = file
            .get(footer_start..)
            .and_then(|rest| rest.strip_prefix(b"\n"))
            .and_then(|rest| {
                rest.iter()
                    .position(|byte| *byte == b'\n')
                    .map(|end| &rest[..end])
            })
            .ok_or(ZoneFileProblem::CutShort)?;
        let footer = (!footer.is_empty()).then_some(footer);
        Ok((second, footer))
    }

    fn read_at(file: &'file [u8], start: usize, time_len: usize) -> Result<Self, ZoneFileProblem> {
        let header = file.get(start..start + HEADER_LEN).ok_or(if start == 0 {
            ZoneFileProblem::NotAZoneFile
        } else {
            ZoneFileProblem::CutShort
        })?;
        if !header.starts_with(MAGIC) {
            return Err(ZoneFileProblem::NotAZoneFile);
        }
        let counts = BlockCounts::read(header);
        let block_start = start + HEADER_LEN;
        let bytes = file
            .get(block_start..block_start + counts.block_len(time_len))
            .ok_or(ZoneFileProblem::CutShort)?;
        Ok(Self {
            counts,
            time_len,
            bytes,
        })
    }

    pub(super) fn offset_before_the_listed_changes_seconds(&self) -> Result<i32, ZoneFileProblem> {
        self.time_type_offset(0)
    }

    pub(super) fn listed_changes(&self) -> Result<Vec<TimeZoneOffsetChange>, ZoneFileProblem> {
        let types_start = self.counts.changes * self.time_len;
        (0..self.counts.changes)
            .map(|place| {
                let at_unix_seconds = self.change_time(place);
                let time_type = self
                    .bytes
                    .get(types_start + place)
                    .copied()
                    .unwrap_or(u8::MAX);
                Ok(TimeZoneOffsetChange {
                    at_unix_seconds,
                    offset_seconds: self.time_type_offset(usize::from(time_type))?,
                })
            })
            .collect()
    }

    fn change_time(&self, place: usize) -> i64 {
        let start = place * self.time_len;
        let time = self
            .bytes
            .get(start..start + self.time_len)
            .unwrap_or_default();
        match self.time_len {
            8 => time.try_into().map_or(0, i64::from_be_bytes),
            _ => time
                .try_into()
                .map_or(0, |word| i64::from(i32::from_be_bytes(word))),
        }
    }

    fn time_type_offset(&self, time_type: usize) -> Result<i32, ZoneFileProblem> {
        if time_type >= self.counts.time_types {
            return Err(ZoneFileProblem::NoSuchOffset);
        }
        let start = self.counts.changes * (self.time_len + 1) + time_type * TIME_TYPE_LEN;
        self.bytes
            .get(start..start + 4)
            .and_then(|word| word.try_into().ok())
            .map(i32::from_be_bytes)
            .ok_or(ZoneFileProblem::CutShort)
    }
}
