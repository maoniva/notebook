use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use notebook_sync::SyncPartWork;

/// The pieces of part work a device's engine ran, each with how long it took, once [`DeviceEngine::time_part_work`]
/// is asked.
#[derive(Debug, Clone, Default)]
pub struct PartWorkTimes(Arc<Mutex<Vec<(TimedPartWork, Duration)>>>);

impl PartWorkTimes {
    /// Every piece timed so far, oldest first.
    #[must_use]
    pub fn taken(&self) -> Vec<(TimedPartWork, Duration)> {
        lock_times(&self.0).clone()
    }

    pub(super) fn record(&self, piece: TimedPartWork, took: Duration) {
        lock_times(&self.0).push((piece, took));
    }
}

/// What kind of part work was timed, and how many records it named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPartWork {
    /// The kind, as `SyncPartWork` names it, such as `RecordsPushed`.
    pub kind: &'static str,
    /// How many records it read or wrote, or the most it may read; 0 for one that names none.
    pub records: usize,
}

impl TimedPartWork {
    pub(super) fn of(work: &SyncPartWork) -> Self {
        let (kind, records) = match work {
            SyncPartWork::ReadCursor => ("ReadCursor", 0),
            SyncPartWork::WriteCursor(_) => ("WriteCursor", 0),
            SyncPartWork::ReadForMerge(records) => ("ReadForMerge", records.len()),
            SyncPartWork::ReadChangeQueue { count, .. } => (
                "ReadChangeQueue",
                usize::try_from(*count).unwrap_or(usize::MAX),
            ),
            SyncPartWork::RecordsPushed(pushed) => ("RecordsPushed", pushed.len()),
            SyncPartWork::ReadSyncLibrary => ("ReadSyncLibrary", 0),
            SyncPartWork::JoinLibrary(_) => ("JoinLibrary", 0),
            SyncPartWork::WriteSession(_) => ("WriteSession", 0),
            SyncPartWork::ForgetLeftLibrary => ("ForgetLeftLibrary", 0),
            SyncPartWork::ReadStarterToDrop(_) => ("ReadStarterToDrop", 0),
            SyncPartWork::StartPullFromStart { .. } => ("StartPullFromStart", 0),
            SyncPartWork::ConfirmRecords(records) => ("ConfirmRecords", records.len()),
            SyncPartWork::ReadNotesWithoutBlocks(notes) => ("ReadNotesWithoutBlocks", notes.len()),
            SyncPartWork::QueueBesideTombstone { .. } => ("QueueBesideTombstone", 0),
            SyncPartWork::ReadUnconfirmed { count, .. } => (
                "ReadUnconfirmed",
                usize::try_from(*count).unwrap_or(usize::MAX),
            ),
        };
        Self { kind, records }
    }
}

fn lock_times(
    times: &Mutex<Vec<(TimedPartWork, Duration)>>,
) -> std::sync::MutexGuard<'_, Vec<(TimedPartWork, Duration)>> {
    times.lock().unwrap_or_else(PoisonError::into_inner)
}
