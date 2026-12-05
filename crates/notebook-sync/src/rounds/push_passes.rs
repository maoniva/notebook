use notebook_store::{ChangeNumber, ContentId};
use sync_protocol::{PushReply, ServerAnswer, ServerRecord};

use super::{
    AfterApplying, PUSHED_RECORDS_WRITTEN, QUEUE_ROWS_READ, RoundEnding, RoundState, RoundStep,
    SyncRounds,
};
use crate::part_work::{PushedRecord, QueuedRecord, SyncPartWork};
use crate::pulling::{PulledRecord, opened_records};
use crate::pushing::{PushBatch, PushResults};
use crate::record_names::content_of_record_name;
use crate::rounds::PUSH_PASSES;

impl SyncRounds {
    /// Takes the answer to the last [`RoundStep::Push`].
    pub fn take_push_answer(&mut self, answer: ServerAnswer<PushReply>) {
        let RoundState::Pushing { pass, batch } =
            std::mem::replace(&mut self.state, RoundState::Resting)
        else {
            return;
        };
        match answer {
            Ok(reply) => {
                let PushResults {
                    pushed,
                    conflicts,
                    mut tombstoned,
                } = batch.results(reply);
                tombstoned.retain(|id| !self.progress.sent_unchanged.contains(id));
                self.write_pushed(pass, conflicts, true, tombstoned, pushed);
            }
            Err(failure) => self.fail_round(&failure),
        }
    }

    pub(super) fn start_push_pass(&mut self, pass: u32) {
        self.starter = None;
        if pass > PUSH_PASSES {
            self.state = RoundState::Resting;
            self.ending = Some(RoundEnding::WithoutFailure);
            return;
        }
        self.read_queue(pass, PushBatch::default(), ChangeNumber(0));
    }

    fn read_queue(&mut self, pass: u32, batch: PushBatch, after: ChangeNumber) {
        self.state = RoundState::ReadingQueue { pass, batch };
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadChangeQueue {
                after,
                count: QUEUE_ROWS_READ,
            }));
    }

    pub(super) fn take_queue_rows(
        &mut self,
        pass: u32,
        mut batch: PushBatch,
        rows: Vec<QueuedRecord>,
    ) {
        let read_every_row = rows.len() < usize::try_from(QUEUE_ROWS_READ).unwrap_or(usize::MAX);
        let after = rows.last().map(|row| row.change.change_number);
        let left_out = &self.progress.left_out_of_pushes;
        let to_send: Vec<QueuedRecord> = rows
            .into_iter()
            .filter(|row| !row.held_back && !left_out.contains(&row.change.id))
            .collect();
        for row in to_send {
            if batch.is_full() {
                break;
            }
            let mut nonce = [0; 12];
            self.sources.fill_random(&mut nonce);
            let sent_unchanged = self.progress.sent_unchanged.contains(&row.change.id);
            batch.add(self.syncing_access(), row, nonce, sent_unchanged);
        }
        if let Some(after) = after.filter(|_| !read_every_row && !batch.is_full()) {
            self.read_queue(pass, batch, after);
            return;
        }
        if batch.sends_nothing() {
            let settled = batch.take_settled();
            self.write_pushed(pass, Vec::new(), false, Vec::new(), settled);
            return;
        }
        self.progress.records_moved = true;
        let request = batch.request(self.generation);
        let signed = self.syncing_access().signed;
        self.state = RoundState::Pushing { pass, batch };
        self.steps.push_back(RoundStep::Push(signed, request));
    }

    /// Leaves out of the round's later pushes each record whose server copy, among `conflicts`, could not be opened
    /// into `opened`, such as one of a newer format, since the same save would conflict again.
    pub(super) fn leave_out_conflicts_not_opened(
        &mut self,
        conflicts: &[ServerRecord],
        opened: &[PulledRecord],
    ) {
        let not_opened = conflicts
            .iter()
            .filter_map(|record| content_of_record_name(record.name.as_str()))
            .filter(|id| !opened.iter().any(|pulled| pulled.id == *id));
        self.progress.left_out_of_pushes.extend(not_opened);
    }

    /// Stores the first [`PUSHED_RECORDS_WRITTEN`] of `unwritten`, what the server did with each record of a push,
    /// keeping the rest for the pieces after.
    pub(super) fn write_pushed(
        &mut self,
        pass: u32,
        conflicts: Vec<ServerRecord>,
        sent: bool,
        tombstoned: Vec<ContentId>,
        mut unwritten: Vec<PushedRecord>,
    ) {
        let rest = unwritten.split_off(unwritten.len().min(PUSHED_RECORDS_WRITTEN));
        self.state = RoundState::WritingPushed {
            pass,
            conflicts,
            sent,
            tombstoned,
            unwritten: rest,
        };
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(
                unwritten,
            )));
    }

    /// Goes on once what a push's reply says is stored: queues what each record answered `tombstone` needs, applies
    /// the copies of those that conflicted, then makes the next pass, or ends the pushes when this one sent nothing.
    pub(super) fn records_pushed_stored(
        &mut self,
        pass: u32,
        conflicts: Vec<ServerRecord>,
        sent: bool,
        tombstoned: Vec<ContentId>,
    ) {
        if let Some(record) = tombstoned.first().copied() {
            self.queue_beside(pass, conflicts, tombstoned, record, None);
        } else if !conflicts.is_empty() {
            let records = opened_records(self.syncing_access(), &conflicts, &[]);
            self.leave_out_conflicts_not_opened(&conflicts, &records);
            self.start_applying(records, None, AfterApplying::Push(pass + 1));
        } else if sent {
            self.round_wanted |= pass == PUSH_PASSES;
            self.start_push_pass(pass + 1);
        } else {
            self.push_ended();
        }
    }

    fn queue_beside(
        &mut self,
        pass: u32,
        conflicts: Vec<ServerRecord>,
        tombstoned: Vec<ContentId>,
        record: ContentId,
        after: Option<ContentId>,
    ) {
        self.state = RoundState::QueueingBeside {
            pass,
            conflicts,
            tombstoned,
        };
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::QueueBesideTombstone {
                record,
                after,
            }));
    }

    /// Takes the records queued beside the first of `tombstoned`, which go in the next pass even though unchanged,
    /// so that each meets its own tombstone and comes back.
    pub(super) fn queued_beside(
        &mut self,
        pass: u32,
        conflicts: Vec<ServerRecord>,
        mut tombstoned: Vec<ContentId>,
        queued: Vec<ContentId>,
        last: Option<ContentId>,
    ) {
        self.progress.sent_unchanged.extend(queued);
        if let (Some(record), Some(last)) = (tombstoned.first().copied(), last) {
            self.queue_beside(pass, conflicts, tombstoned, record, Some(last));
            return;
        }
        if !tombstoned.is_empty() {
            tombstoned.remove(0);
        }
        self.records_pushed_stored(pass, conflicts, true, tombstoned);
    }
}
