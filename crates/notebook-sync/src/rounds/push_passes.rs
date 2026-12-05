use notebook_store::ChangeNumber;
use sync_protocol::{PushReply, ServerAnswer, ServerRecord};

use super::{QUEUE_ROWS_READ, RoundState, RoundStep, SyncRounds};
use crate::part_work::{QueuedRecord, SyncPartWork};
use crate::pulling::PulledRecord;
use crate::pushing::PushBatch;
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
                let (pushed, conflicts) = batch.results(reply);
                self.state = RoundState::WritingPushed {
                    pass,
                    conflicts,
                    sent: true,
                };
                self.steps
                    .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(pushed)));
            }
            Err(failure) => self.fail_round(&failure),
        }
    }

    pub(super) fn start_push_pass(&mut self, pass: u32) {
        self.starter = None;
        if pass > PUSH_PASSES {
            self.state = RoundState::Resting;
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
            batch.add(self.syncing_access(), row, nonce);
        }
        if let Some(after) = after.filter(|_| !read_every_row && !batch.is_full()) {
            self.read_queue(pass, batch, after);
            return;
        }
        if batch.sends_nothing() {
            let settled = batch.take_settled();
            self.state = RoundState::WritingPushed {
                pass,
                conflicts: Vec::new(),
                sent: false,
            };
            self.steps
                .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(settled)));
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
}
