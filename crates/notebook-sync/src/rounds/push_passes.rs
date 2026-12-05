use notebook_store::{ChangeNumber, ContentId};
use sync_protocol::{PushReply, ServerAnswer, ServerRecord};

use super::{
    AfterApplying, PUSHED_RECORDS_WRITTEN, PassAnswered, QUEUE_ROWS_READ, RoundEnding, RoundState,
    RoundStep, SyncRounds,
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
                    mut pushed,
                    conflicts,
                    tombstoned,
                } = batch.results(reply);
                let (queued_beside, tombstoned): (Vec<_>, Vec<_>) =
                    tombstoned.into_iter().partition(|(id, _)| {
                        !matches!(id, ContentId::Note(_))
                            && self.progress.queued_beside.contains(id)
                    });
                pushed.extend(
                    queued_beside
                        .into_iter()
                        .map(|(id, version)| PushedRecord::Tombstoned { id, version }),
                );
                let pass_answered = PassAnswered {
                    pass,
                    conflicts,
                    sent: true,
                    tombstoned,
                };
                self.write_pushed(pass_answered, pushed);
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
            batch.add(self.syncing_access(), row, nonce);
        }
        if let Some(after) = after.filter(|_| !read_every_row && !batch.is_full()) {
            self.read_queue(pass, batch, after);
            return;
        }
        if batch.sends_nothing() {
            let settled = batch.take_settled();
            let pass_answered = PassAnswered {
                pass,
                conflicts: Vec::new(),
                sent: false,
                tombstoned: Vec::new(),
            };
            self.write_pushed(pass_answered, settled);
            return;
        }
        self.progress.records_moved = true;
        let request = batch.request(self.generation);
        let signed = self.syncing_access().signed;
        self.state = RoundState::Pushing { pass, batch };
        self.steps.push_back(RoundStep::Push(signed, request));
    }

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

    pub(super) fn write_pushed(
        &mut self,
        pass_answered: PassAnswered,
        mut unwritten: Vec<PushedRecord>,
    ) {
        let rest = unwritten.split_off(unwritten.len().min(PUSHED_RECORDS_WRITTEN));
        self.state = RoundState::WritingPushed {
            pass_answered,
            unwritten: rest,
        };
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(
                unwritten,
            )));
    }

    pub(super) fn records_pushed_stored(&mut self, pass_answered: PassAnswered) {
        let PassAnswered {
            pass,
            ref conflicts,
            sent,
            ref tombstoned,
        } = pass_answered;
        if !tombstoned.is_empty() {
            self.queue_beside(pass_answered, None);
        } else if !conflicts.is_empty() {
            let records = opened_records(self.syncing_access(), conflicts, &[]);
            self.leave_out_conflicts_not_opened(conflicts, &records);
            self.start_applying(records, None, AfterApplying::Push(pass + 1));
        } else if sent {
            self.round_wanted |= pass == PUSH_PASSES;
            self.start_push_pass(pass + 1);
        } else {
            self.push_ended();
        }
    }

    fn queue_beside(&mut self, pass_answered: PassAnswered, after: Option<ContentId>) {
        let Some((record, version)) = pass_answered.tombstoned.first().copied() else {
            self.records_pushed_stored(pass_answered);
            return;
        };
        self.state = RoundState::QueueingBeside(pass_answered);
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::QueueBesideTombstone {
                record,
                version,
                after,
            }));
    }

    pub(super) fn queued_beside(
        &mut self,
        mut pass_answered: PassAnswered,
        queued: Vec<ContentId>,
        last: Option<ContentId>,
    ) {
        self.progress.queued_beside.extend(queued);
        if last.is_some() {
            self.queue_beside(pass_answered, last);
            return;
        }
        if !pass_answered.tombstoned.is_empty() {
            pass_answered.tombstoned.remove(0);
        }
        self.records_pushed_stored(pass_answered);
    }
}
