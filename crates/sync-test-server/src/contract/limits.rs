use sync_protocol::{
    CLIENT_PUSH_PAYLOAD_BYTES, ErrorReply, PUSH_RECORDS, PullRequest, PushResult, RetryAfter,
    ServerFailure,
};

use crate::contract::run::{FIRST_CURSOR, block, deletion, device, ok, record, shown};
use crate::contract::scenario;

const QUOTA_BYTES: u64 = 500_000_000;

scenario!(
    "18: a push at the client's limits, 400 records and 2,000,000 bytes of payloads, is saved whole and pulled back in one page.",
    fn scenario_18_a_batch_at_the_limits_round_trips(run, 18) {
        let payload = "x".repeat(CLIENT_PUSH_PAYLOAD_BYTES / PUSH_RECORDS);
        let batch = (1..=PUSH_RECORDS as u64)
            .map(|number| record(&block(number), &payload, None))
            .collect();
        let results = ok(run.push(batch, Vec::new()), "the push");
        let saved = results
            .iter()
            .filter(|result| matches!(result, PushResult::Saved { .. }))
            .count();
        let page = run.page(FIRST_CURSOR);
        let bytes: usize = page.records.iter().map(|record| record.payload.bytes().len()).sum();
        assert_eq!(
            (saved, page.records.len(), bytes, page.more_coming),
            (400, 400, 2_000_000, false)
        );
    }
);

scenario!(
    "24: a device's 1,201st signed request within a minute of its first, a pull or a push, is refused with the seconds left in that minute, while another device of the library is answered.",
    fn scenario_24_throttling_refuses_pull_and_push_with_a_delay(run, 24) {
        let founder = run.founder;
        let other = run.admit(&device(2));
        run.set_clock(7_000);
        let answered = (0..1_200)
            .filter(|_| run.server.prepare(founder).is_ok())
            .count();
        run.set_clock(22_000);
        let pull = run.pull(FIRST_CURSOR).map(|_| ());
        let push = run.push(vec![record(&block(1), "alpha", None)], Vec::new()).map(|_| ());
        let other_pull = run
            .server
            .pull(other, &PullRequest { cursor: FIRST_CURSOR })
            .map(|page| shown(&page.records));
        run.set_clock(67_000);
        let next_minute = run.pull(FIRST_CURSOR).map(|page| shown(&page.records));
        let wait = Err(ServerFailure::Refused(ErrorReply::Retry {
            retry_after: RetryAfter::new(45).unwrap_or(RetryAfter::LARGEST),
        }));
        assert_eq!(
            (answered, pull, push, other_pull, next_minute),
            (1_200, wait.clone(), wait, Ok(Vec::new()), Ok(Vec::new()))
        );
    }
);

scenario!(
    "25: a library at its quota of 500,000,000 bytes refuses a push that adds bytes, and still takes one that fits or frees bytes, and answers pulls.",
    fn scenario_25_the_quota_refuses_only_pushes_that_add_bytes(run, 25) {
        let library = run.library;
        run.server.set_used_bytes(library, QUOTA_BYTES - 4);
        let over = run.push(vec![record(&block(1), "alpha", None)], Vec::new());
        let pulled = run.page(FIRST_CURSOR);
        let fits = run.save(record(&block(1), "beta", None));
        let full = run.push(vec![record(&block(2), "gamma", None)], Vec::new());
        let frees = run.push(Vec::new(), vec![deletion(&block(1), Some(fits))]);
        let quota = Err(ServerFailure::Refused(ErrorReply::QuotaExceeded));
        assert_eq!(
            (over, shown(&pulled.records), fits, full, frees),
            (
                quota.clone(),
                Vec::new(),
                1,
                quota,
                Ok(vec![PushResult::Deleted { name: block(1) }])
            )
        );
    }
);
