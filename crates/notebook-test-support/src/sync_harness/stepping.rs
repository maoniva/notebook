use std::sync::atomic::Ordering;

use notebook_sync::{PushedRecord, RoundStep, SyncPartWork};
use notebook_sync_contract::{ToApp, ToEngine};
use sync_protocol::{PushRequest, SignedIn};
use sync_test_server::contract::ContractServer;

use super::{AppSide, DeviceEngine, RoundDone, RoundEnd, lock};

type BeforeFirstPush<'a> = &'a mut dyn FnMut(&mut dyn ContractServer) -> Result<(), String>;

struct RoundRun<'s, 'a> {
    server: &'s mut dyn ContractServer,
    end: RoundEnd,
    before_first_push: BeforeFirstPush<'a>,
    done: RoundDone,
}

impl DeviceEngine {
    /// Runs a round on `server`, as a device does when the server says another device changed something, until
    /// `end`.
    ///
    /// # Errors
    ///
    /// Says why when the engine waits for an app that sends nothing, or storage fails.
    pub fn run_round(
        &mut self,
        server: &mut dyn ContractServer,
        app: &mut AppSide<'_>,
        end: RoundEnd,
    ) -> Result<RoundDone, String> {
        let run = RoundRun {
            server,
            end,
            before_first_push: &mut |_server| Ok(()),
            done: RoundDone::default(),
        };
        self.run_steps(run, app)
    }

    /// Runs a round until the engine rests, as [`Self::run_round`] does, but holds its first push until
    /// `before_push` has done its work on the server, as another device syncing between this one's pull and its push.
    ///
    /// # Errors
    ///
    /// Says why when the engine waits for an app that sends nothing, storage fails, or `before_push` fails.
    pub fn run_round_holding_the_first_push(
        &mut self,
        server: &mut dyn ContractServer,
        app: &mut AppSide<'_>,
        before_push: BeforeFirstPush<'_>,
    ) -> Result<RoundDone, String> {
        let run = RoundRun {
            server,
            end: RoundEnd::AtRest,
            before_first_push: before_push,
            done: RoundDone::default(),
        };
        self.run_steps(run, app)
    }

    fn run_steps(
        &mut self,
        mut run: RoundRun<'_, '_>,
        app: &mut AppSide<'_>,
    ) -> Result<RoundDone, String> {
        self.rounds.want_round();
        loop {
            run.done.endings.extend(self.rounds.take_round_ending());
            let messages: Vec<ToEngine> = lock(&self.queues).to_engine.drain(..).collect();
            for message in messages {
                self.rounds.take_message(message);
            }
            let step = self.rounds.next_step();
            self.let_requests_take_time(run.end, &step);
            match step {
                RoundStep::Pull(signed, request) => {
                    run.done.pulls += 1;
                    let answer = run.server.pull(signed, &request);
                    self.rounds.take_pull_answer(answer);
                }
                RoundStep::Push(signed, request) => self.push(&mut run, signed, &request)?,
                RoundStep::Account(request) => {
                    let answer = request.ask(&mut *run.server);
                    self.rounds.take_account_answer(answer);
                }
                RoundStep::RunPartWork(work) => {
                    if run.end == RoundEnd::CrashBeforeBasesAreStored && stores_bases(&work) {
                        run.done.crashed = true;
                        return Ok(run.done);
                    }
                    run.done.records_pushed += records_pushed(&work);
                    let answer = self.run_part_work(work)?;
                    self.rounds.take_part_work_answer(answer);
                }
                RoundStep::Tell(message) => {
                    note_told(&mut run.done, &message);
                    self.tell_app(message, app)?;
                }
                RoundStep::Wait => self.wait_for_the_app(app)?,
                RoundStep::Rest => {
                    run.done.endings.extend(self.rounds.take_round_ending());
                    return Ok(run.done);
                }
            }
        }
    }

    fn push(
        &mut self,
        run: &mut RoundRun<'_, '_>,
        signed: SignedIn,
        request: &PushRequest,
    ) -> Result<(), String> {
        if run.done.pushes == 0 {
            (run.before_first_push)(&mut *run.server)?;
        }
        run.done.pushes += 1;
        if run.end == RoundEnd::AtRestLosingThePushReply && !run.done.push_reply_lost {
            run.done.push_reply_lost = true;
            run.server.lose_next_reply();
        }
        let answer = run.server.push(signed, request);
        self.rounds.take_push_answer(answer);
        Ok(())
    }

    fn let_requests_take_time(&self, end: RoundEnd, step: &RoundStep) {
        if let (
            RoundEnd::AtRestWithRequestsTaking(milliseconds),
            RoundStep::Pull(..) | RoundStep::Push(..) | RoundStep::Account(_),
        ) = (end, step)
        {
            self.clock.fetch_add(milliseconds, Ordering::Relaxed);
        }
    }
}

fn note_told(done: &mut RoundDone, message: &ToApp) {
    match message {
        ToApp::RemoteChange { remote_change, .. } => {
            done.remote_changes.push(remote_change.items.len());
        }
        ToApp::Status(status) => done.statuses.push(*status),
        ToApp::AskKeyStore(_) => {}
    }
}

fn records_pushed(work: &SyncPartWork) -> usize {
    let SyncPartWork::RecordsPushed(pushed) = work else {
        return 0;
    };
    pushed
        .iter()
        .filter(|record| {
            matches!(
                record,
                PushedRecord::Saved { .. } | PushedRecord::Settled { forget: true, .. }
            )
        })
        .count()
}

fn stores_bases(work: &SyncPartWork) -> bool {
    matches!(work, SyncPartWork::RecordsPushed(pushed)
        if pushed.iter().any(|record| matches!(record, PushedRecord::Saved { .. })))
}
