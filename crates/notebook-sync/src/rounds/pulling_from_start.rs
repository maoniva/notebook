use notebook_store::ContentId;
use notebook_sync_contract::SyncStatus;
use sync_protocol::{Cursor, Generation};

use super::{
    AfterApplying, Applying, Awaited, FIRST_CURSOR, QUEUE_ROWS_READ, RoundState, RoundStep,
    SyncRounds,
};
use crate::part_work::{PartWorkAnswer, SyncPartWork};
use crate::pulling::PulledRecord;

const PULLS_FROM_START_IN_A_ROUND: u32 = 1;

/// A page pulled from the start, whose records are marked as held by the server before it is applied.
#[derive(Debug)]
pub struct PageToConfirm {
    unconfirmed: Vec<ContentId>,
    records: Vec<PulledRecord>,
    cursor: Cursor,
    then: AfterApplying,
}

impl PageToConfirm {
    pub(super) const fn new(
        unconfirmed: Vec<ContentId>,
        records: Vec<PulledRecord>,
        cursor: Cursor,
        then: AfterApplying,
    ) -> Self {
        Self {
            unconfirmed,
            records,
            cursor,
            then,
        }
    }
}

impl SyncRounds {
    pub(super) fn pull_from_start(&mut self, generation: Generation, forget_versions: bool) {
        if self.progress.refusals_pulled_from_start >= PULLS_FROM_START_IN_A_ROUND {
            self.end_round(SyncStatus::Unavailable);
            return;
        }
        self.progress.refusals_pulled_from_start += 1;
        self.progress.server_failure = None;
        self.generation = generation;
        self.state = RoundState::StartingPullFromStart;
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::StartPullFromStart {
                generation,
                forget_versions,
            }));
    }

    pub(super) const fn start_cursor(&self) -> Cursor {
        Cursor {
            generation: self.generation,
            ..FIRST_CURSOR
        }
    }

    pub(super) fn confirm_page(&mut self, mut page: PageToConfirm) {
        if page.unconfirmed.is_empty() {
            self.apply_page(page.records, page.cursor, page.then);
            return;
        }
        let most = page.unconfirmed.len().min(QUEUE_ROWS_READ as usize);
        let rest = page.unconfirmed.split_off(most);
        let confirmed = std::mem::replace(&mut page.unconfirmed, rest);
        self.state = RoundState::ConfirmingPage(page);
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ConfirmRecords(
                confirmed,
            )));
    }

    pub(super) fn read_unconfirmed(&mut self, after: Option<ContentId>, cursor: Cursor) {
        self.state = RoundState::ReadingUnconfirmed(cursor);
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadUnconfirmed {
                after,
                count: QUEUE_ROWS_READ,
            }));
    }

    pub(super) fn take_unconfirmed(&mut self, cursor: Cursor, answer: PartWorkAnswer) {
        let PartWorkAnswer::Unconfirmed(unconfirmed) = answer else {
            self.end_round(SyncStatus::Unavailable);
            return;
        };
        let Some(last) = unconfirmed.last().copied() else {
            self.progress.pulled_from_start = false;
            self.finish_page(Applying {
                deleted_in_page: Vec::new(),
                notes_losing_blocks: Vec::new(),
                waiting: Vec::new(),
                slice: Vec::new(),
                attempts: 0,
                cursor: Some(cursor),
                cursor_stored: false,
                then: AfterApplying::Push(1),
                awaited: Awaited::CursorWritten,
            });
            return;
        };
        let deletions = unconfirmed
            .into_iter()
            .map(|id| PulledRecord { id, copy: None })
            .collect();
        self.start_applying(
            deletions,
            None,
            AfterApplying::DeleteUnconfirmed {
                after: Some(last),
                cursor,
            },
        );
    }
}
