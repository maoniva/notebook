use sync_protocol::{
    ErrorReply, FetchRequest, FetchResult, Generation, PushResult, ServerFailure, ServerRecord,
};

use crate::contract::records::{FIRST, NINETY_DAYS_MS, SECOND, THIRD};
use crate::contract::run::{FIRST_CURSOR, Run, block, cursor, device, names, ok, record, version};
use crate::contract::scenario;

const LARGE_PAYLOAD_BYTES: usize = 700_000;

fn record_names(records: &[ServerRecord]) -> Vec<String> {
    records
        .iter()
        .map(|record| record.name.as_str().to_owned())
        .collect()
}

fn save_large(run: &mut Run<'_>, number: u64) {
    run.save(record(
        &block(number),
        &"x".repeat(LARGE_PAYLOAD_BYTES),
        None,
    ));
}

scenario!(
    "40: a cursor ahead of the library's last change is expired.",
    fn scenario_40_a_cursor_ahead_of_the_library_is_expired(run, 40) {
        run.save(record(&block(1), "alpha", None));
        let ahead = run.pull(cursor(2, 0)).map(|_| ());
        assert_eq!(ahead, Err(ServerFailure::Refused(ErrorReply::CursorExpired)));
    }
);

scenario!(
    "41: a pull from 0 whose first page ends below the tombstone floor keeps going while its cursor carries the current floor, and is expired once the floor moves again.",
    fn scenario_41_a_paged_pull_below_the_floor_keeps_going_until_the_floor_moves(run, 41) {
        save_large(run, 1);
        save_large(run, 2);
        save_large(run, 3);
        let first_doomed = run.save(record(&block(4), "doomed", None));
        run.delete(&block(4), first_doomed);
        run.set_clock(1_000);
        let second_doomed = run.save(record(&block(6), "doomed", None));
        run.delete(&block(6), second_doomed);
        run.set_clock(NINETY_DAYS_MS + 1);
        run.founder = ok(run.sign_in(&device(1)), "signing in again");
        run.save(record(&block(8), "epsilon", None));
        let first = run.page(FIRST_CURSOR);
        let second = run.page(first.cursor);
        run.set_clock(NINETY_DAYS_MS + 1_001);
        run.save(record(&block(9), "zeta", None));
        let again = run.pull(first.cursor).map(|_| ());
        assert_eq!(
            (
                (record_names(&first.records), first.cursor, first.more_coming),
                (record_names(&second.records), names(&second.deletions), second.cursor, second.more_coming),
                again
            ),
            (
                (vec![FIRST.to_owned(), SECOND.to_owned()], cursor(2, 5), true),
                (
                    vec![THIRD.to_owned(), "block.0190a4b2-6c00-7000-8000-000000000008".to_owned()],
                    vec!["block.0190a4b2-6c00-7000-8000-000000000006".to_owned()],
                    cursor(8, 5),
                    false
                ),
                Err(ServerFailure::Refused(ErrorReply::CursorExpired))
            )
        );
    }
);

scenario!(
    "42: three records of 700,000 bytes come in two pages, since a page holds at most 2,000,000 bytes of payloads.",
    fn scenario_42_a_page_is_cut_by_its_bytes(run, 42) {
        save_large(run, 1);
        save_large(run, 2);
        save_large(run, 3);
        let first = run.page(FIRST_CURSOR);
        let second = run.page(first.cursor);
        assert_eq!(
            (
                (record_names(&first.records), first.cursor, first.more_coming),
                (record_names(&second.records), second.cursor, second.more_coming)
            ),
            (
                (vec![FIRST.to_owned(), SECOND.to_owned()], cursor(2, 0), true),
                (vec![THIRD.to_owned()], cursor(3, 0), false)
            )
        );
    }
);

scenario!(
    "43: a fetch of three records of 700,000 bytes answers the first two, since a reply holds at most 2,000,000 bytes of payloads.",
    fn scenario_43_a_fetch_is_cut_by_its_bytes(run, 43) {
        save_large(run, 1);
        save_large(run, 2);
        save_large(run, 3);
        let request = ok(
            FetchRequest::new(Generation::SMALLEST, vec![block(1), block(2), block(3)]),
            "the fetch",
        );
        let reply = ok(run.server.fetch_records(run.founder, &request), "the fetch");
        let answered: Vec<String> = reply
            .results
            .iter()
            .map(|result| match result {
                FetchResult::Current { record } => record.name.as_str().to_owned(),
                FetchResult::Deleted { name } | FetchResult::NotFound { name } => name.as_str().to_owned(),
            })
            .collect();
        assert_eq!(answered, [FIRST, SECOND]);
    }
);

scenario!(
    "44: once a tombstone is pruned, a save against its version is `notFound` and a save that creates is `saved`.",
    fn scenario_44_a_save_against_a_pruned_tombstone_is_not_found_and_a_create_is_saved(run, 44) {
        let saved = run.save(record(&block(1), "alpha", None));
        run.delete(&block(1), saved);
        run.set_clock(NINETY_DAYS_MS + 1);
        run.founder = ok(run.sign_in(&device(1)), "signing in again");
        run.save(record(&block(2), "beta", None));
        let updated = run.push(vec![record(&block(1), "again", Some(2))], Vec::new());
        let created = run.push(vec![record(&block(1), "again", None)], Vec::new());
        assert_eq!(
            (updated, created),
            (
                Ok(vec![PushResult::NotFound { name: block(1) }]),
                Ok(vec![PushResult::Saved { name: block(1), version: version(4) }])
            )
        );
    }
);
