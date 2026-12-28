use sync_protocol::{
    ErrorReply, FetchRequest, FetchResult, Generation, PullRequest, PushResult, RecordKind,
    RecordName, RecordSave, ServerFailure,
};

use crate::contract::run::{
    FIRST_CURSOR, block, cursor, deletion, device, names, ok, record, record_by, server_record,
    shown, version,
};
use crate::contract::scenario;

pub const NINETY_DAYS_MS: u64 = 7_776_000_000;

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(name, payload)| ((*name).to_owned(), (*payload).to_owned()))
        .collect()
}

pub const FIRST: &str = "block.0190a4b2-6c00-7000-8000-000000000001";
pub const SECOND: &str = "block.0190a4b2-6c00-7000-8000-000000000002";
pub const THIRD: &str = "block.0190a4b2-6c00-7000-8000-000000000003";

scenario!(
    "03: an empty library pulls an empty last page, its cursor where it started.",
    fn scenario_03_an_empty_library_pulls_an_empty_last_page(run, 3) {
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (shown(&page.records), names(&page.deletions), page.cursor, page.more_coming),
            (Vec::new(), Vec::new(), cursor(0, 0), false)
        );
    }
);

scenario!(
    "04: a pull from 0 returns every live record, in the order they were written.",
    fn scenario_04_a_full_pull_returns_every_live_record(run, 4) {
        run.save(record(&block(1), "alpha", None));
        run.save(record(&block(2), "beta", None));
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (shown(&page.records), page.cursor, page.more_coming),
            (pairs(&[(FIRST, "alpha"), (SECOND, "beta")]), cursor(2, 0), false)
        );
    }
);

scenario!(
    "05: a pull from a cursor returns only what changed after it, and one at the tip an empty last page.",
    fn scenario_05_a_cursor_returns_only_later_changes(run, 5) {
        let saved = run.save(record(&block(1), "alpha", None));
        run.save(record(&block(2), "beta", None));
        let before = run.page(FIRST_CURSOR);
        run.save(record(&block(1), "updated", Some(saved)));
        let after = run.page(before.cursor);
        assert_eq!(
            (shown(&after.records), after.cursor),
            (pairs(&[(FIRST, "updated")]), cursor(3, 0))
        );
        let at_the_tip = run.page(after.cursor);
        assert_eq!(
            (shown(&at_the_tip.records), at_the_tip.cursor, at_the_tip.more_coming),
            (pairs(&[]), cursor(3, 0), false)
        );
    }
);

scenario!(
    "06: 401 records come in two pages, 400 and 1, each record once.",
    fn scenario_06_every_record_once_across_pages(run, 6) {
        let first_push = (1..=400).map(|number| record(&block(number), "page", None)).collect();
        let results = ok(run.push(first_push, Vec::new()), "the first push");
        assert_eq!(results.len(), 400);
        run.save(record(&block(401), "last", None));
        let first = run.page(FIRST_CURSOR);
        let second = run.page(first.cursor);
        let mut every: Vec<String> = first
            .records
            .iter()
            .chain(&second.records)
            .map(|record| record.name.as_str().to_owned())
            .collect();
        every.sort();
        every.dedup();
        assert_eq!(
            (
                first.records.len(),
                first.cursor,
                first.more_coming,
                shown(&second.records),
                second.more_coming,
                every.len()
            ),
            (
                400,
                cursor(400, 0),
                true,
                pairs(&[("block.0190a4b2-6c00-7000-8000-000000000401", "last")]),
                false,
                401
            )
        );
    }
);

scenario!(
    "07: a created record is pulled back as it was written, at the version its save answered.",
    fn scenario_07_a_created_record_is_pulled_back(run, 7) {
        let saved = run.save(record(&block(1), "alpha", None));
        let page = run.page(FIRST_CURSOR);
        assert_eq!((saved, page.records), (1, vec![server_record(&block(1), "alpha", 1)]));
    }
);

scenario!(
    "08: an update at the current version saves at a new version.",
    fn scenario_08_an_update_at_the_current_version_saves(run, 8) {
        let first = run.save(record(&block(1), "alpha", None));
        let second = run.save(record(&block(1), "changed", Some(first)));
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (first, second, page.records),
            (1, 2, vec![server_record(&block(1), "changed", 2)])
        );
    }
);

scenario!(
    "09: an update at a stale version conflicts, with the server's copy.",
    fn scenario_09_an_update_at_a_stale_version_conflicts(run, 9) {
        let stale = run.save(record(&block(1), "alpha", None));
        run.save(record(&block(1), "server", Some(stale)));
        let results = run.push(vec![record(&block(1), "client", Some(stale))], Vec::new());
        assert_eq!(
            results,
            Ok(vec![PushResult::Conflict {
                name: block(1),
                server: server_record(&block(1), "server", 2)
            }])
        );
    }
);

scenario!(
    "10: creating a record that is live conflicts, with the server's copy.",
    fn scenario_10_creating_over_a_live_record_conflicts(run, 10) {
        run.save(record(&block(1), "alpha", None));
        let results = run.push(vec![record(&block(1), "duplicate", None)], Vec::new());
        assert_eq!(
            results,
            Ok(vec![PushResult::Conflict {
                name: block(1),
                server: server_record(&block(1), "alpha", 1)
            }])
        );
    }
);

scenario!(
    "11: deleting at a stale version conflicts, with the server's copy.",
    fn scenario_11_deleting_at_a_stale_version_conflicts(run, 11) {
        let stale = run.save(record(&block(1), "alpha", None));
        run.save(record(&block(1), "server", Some(stale)));
        let results = run.push(Vec::new(), vec![deletion(&block(1), Some(stale))]);
        assert_eq!(
            results,
            Ok(vec![PushResult::Conflict {
                name: block(1),
                server: server_record(&block(1), "server", 2)
            }])
        );
    }
);

scenario!(
    "12: updating a record that never was is `notFound`; updating or creating a deleted one answers its tombstone's version and changes nothing.",
    fn scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone(run, 12) {
        let missing = run.push(vec![record(&block(2), "beta", Some(5))], Vec::new());
        let saved = run.save(record(&block(1), "alpha", None));
        run.delete(&block(1), saved);
        let updated = run.push(vec![record(&block(1), "alpha", Some(saved))], Vec::new());
        let created = run.push(vec![record(&block(1), "alpha", None)], Vec::new());
        let page = run.page(FIRST_CURSOR);
        let tombstone = PushResult::Tombstone { name: block(1), version: version(2) };
        assert_eq!(
            (missing, updated, created, shown(&page.records), names(&page.deletions), page.cursor),
            (
                Ok(vec![PushResult::NotFound { name: block(2) }]),
                Ok(vec![tombstone.clone()]),
                Ok(vec![tombstone]),
                Vec::new(),
                vec![FIRST.to_owned()],
                cursor(2, 0)
            )
        );
    }
);

scenario!(
    "13: deleting a record that never was answers `deleted`.",
    fn scenario_13_deleting_a_missing_record_is_deleted(run, 13) {
        let results = run.push(Vec::new(), vec![deletion(&block(1), None)]);
        assert_eq!(results, Ok(vec![PushResult::Deleted { name: block(1) }]));
    }
);

scenario!(
    "14: a deletion reaches a pull from a cursor before it.",
    fn scenario_14_a_deletion_reaches_an_incremental_pull(run, 14) {
        let saved = run.save(record(&block(1), "alpha", None));
        let before = run.page(FIRST_CURSOR);
        run.delete(&block(1), saved);
        let after = run.page(before.cursor);
        assert_eq!(
            (shown(&after.records), names(&after.deletions), after.cursor),
            (Vec::new(), vec![FIRST.to_owned()], cursor(2, 0))
        );
    }
);

scenario!(
    "16: the writer a save names comes back on the record, and an update by another writer names that writer.",
    fn scenario_16_the_writer_round_trips(run, 16) {
        let first = run.save(record(&block(1), "alpha", None));
        run.save(record_by("device-two", &block(1), "beta", Some(first)));
        let page = run.page(FIRST_CURSOR);
        let writers: Vec<&str> = page.records.iter().map(|record| record.writer.as_str()).collect();
        assert_eq!(writers, ["device-two"]);
    }
);

scenario!(
    "17: a push replayed after its reply was lost conflicts with what it wrote.",
    fn scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote(run, 17) {
        run.server.lose_next_reply();
        let lost = run.push(vec![record(&block(1), "alpha", None)], Vec::new());
        let replayed = run.push(vec![record(&block(1), "alpha", None)], Vec::new());
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (lost, replayed, page.records.len()),
            (
                Err(ServerFailure::NoReply),
                Ok(vec![PushResult::Conflict {
                    name: block(1),
                    server: server_record(&block(1), "alpha", 1)
                }]),
                1
            )
        );
    }
);

scenario!(
    "19: a tombstone is kept 90 days to the millisecond and then pruned; a cursor from before a pruned tombstone is expired, and a pull from 0 recovers.",
    fn scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers(run, 19) {
        run.save(record(&block(1), "alpha", None));
        let doomed = run.save(record(&block(2), "beta", None));
        let before = run.page(FIRST_CURSOR);
        run.delete(&block(2), doomed);
        run.set_clock(NINETY_DAYS_MS);
        run.founder = ok(run.sign_in(&device(1)), "signing in again");
        run.save(record(&block(3), "gamma", None));
        let kept = run.page(before.cursor);
        run.set_clock(NINETY_DAYS_MS + 1);
        run.save(record(&block(4), "delta", None));
        let expired = run.pull(before.cursor);
        let recovered = run.page(FIRST_CURSOR);
        assert_eq!(
            (
                (shown(&kept.records), names(&kept.deletions), kept.cursor),
                expired,
                shown(&recovered.records),
                names(&recovered.deletions),
                recovered.cursor
            ),
            (
                (pairs(&[(THIRD, "gamma")]), vec![SECOND.to_owned()], cursor(4, 0)),
                Err(ServerFailure::Refused(ErrorReply::CursorExpired)),
                pairs(&[
                    (FIRST, "alpha"),
                    (THIRD, "gamma"),
                    ("block.0190a4b2-6c00-7000-8000-000000000004", "delta")
                ]),
                Vec::new(),
                cursor(5, 3)
            )
        );
    }
);

scenario!(
    "26: a pull of 401 records whose reply never arrives gives no part of a page, and the next pull from the same cursor gives the whole first page of 400, then the last page.",
    fn scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page(run, 26) {
        let first_push = (1..=400).map(|number| record(&block(number), "page", None)).collect();
        ok(run.push(first_push, Vec::new()), "the first push");
        run.save(record(&block(401), "last", None));
        run.server.lose_next_reply();
        let lost = run.pull(FIRST_CURSOR).map(|page| page.cursor);
        let whole = run.page(FIRST_CURSOR);
        let final_page = run.page(whole.cursor);
        assert_eq!(
            (
                lost,
                whole.records.len(),
                whole.records.last().map(|record| record.name.as_str().to_owned()),
                whole.cursor,
                whole.more_coming,
                shown(&final_page.records),
                final_page.cursor,
                final_page.more_coming
            ),
            (
                Err(ServerFailure::NoReply),
                400,
                Some("block.0190a4b2-6c00-7000-8000-000000000400".to_owned()),
                cursor(400, 0),
                true,
                pairs(&[("block.0190a4b2-6c00-7000-8000-000000000401", "last")]),
                cursor(401, 0),
                false
            )
        );
    }
);

scenario!(
    "28: a save against the tombstone's version brings the record back under its name, and a second save against it conflicts.",
    fn scenario_28_a_save_against_the_tombstones_version_brings_the_record_back(run, 28) {
        let saved = run.save(record(&block(1), "alpha", None));
        run.delete(&block(1), saved);
        let back = run.save(record(&block(1), "back", Some(2)));
        let again = run.push(vec![record(&block(1), "again", Some(2))], Vec::new());
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (back, again, page.records, names(&page.deletions)),
            (
                3,
                Ok(vec![PushResult::Conflict {
                    name: block(1),
                    server: server_record(&block(1), "back", 3)
                }]),
                vec![server_record(&block(1), "back", 3)],
                Vec::new()
            )
        );
    }
);

scenario!(
    "35: records asked for by name answer the live copy, `deleted` or `notFound`, in the order asked.",
    fn scenario_35_records_by_name_answer_current_deleted_and_not_found(run, 35) {
        run.save(record(&block(1), "alpha", None));
        let doomed = run.save(record(&block(2), "beta", None));
        run.delete(&block(2), doomed);
        let request = ok(
            FetchRequest::new(Generation::SMALLEST, vec![block(3), block(2), block(1)]),
            "the fetch",
        );
        let reply = run.server.fetch_records(run.founder, &request).map(|reply| reply.results);
        assert_eq!(
            reply,
            Ok(vec![
                FetchResult::NotFound { name: block(3) },
                FetchResult::Deleted { name: block(2) },
                FetchResult::Current { record: server_record(&block(1), "alpha", 1) },
            ])
        );
    }
);

scenario!(
    "36: a pull, a push and a fetch of another generation are refused with the library's generation.",
    fn scenario_36_a_request_of_another_generation_is_refused_with_the_generation(run, 36) {
        let other = Generation::new(2).unwrap_or(Generation::LARGEST);
        let mut stale = FIRST_CURSOR;
        stale.generation = other;
        let pull = run.server.pull(run.founder, &PullRequest { cursor: stale }).map(|_| ());
        let push_request = ok(
            sync_protocol::PushRequest::new(other, vec![record(&block(1), "alpha", None)], Vec::new()),
            "the push",
        );
        let push = run.server.push(run.founder, &push_request).map(|_| ());
        let fetch_request = ok(FetchRequest::new(other, vec![block(1)]), "the fetch");
        let fetch = run.server.fetch_records(run.founder, &fetch_request).map(|_| ());
        let refused = Err(ServerFailure::Refused(ErrorReply::GenerationMismatch {
            generation: Generation::SMALLEST,
        }));
        assert_eq!((pull, push, fetch), (refused.clone(), refused.clone(), refused));
    }
);

scenario!(
    "45: a deletion with no expected version deletes the live record whatever its version, and the next pull names it among the deletions.",
    fn scenario_45_a_deletion_with_no_expected_version_deletes_the_live_record(run, 45) {
        let first = run.save(record(&block(1), "alpha", None));
        run.save(record(&block(1), "changed", Some(first)));
        let results = run.push(Vec::new(), vec![deletion(&block(1), None)]);
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            (results, shown(&page.records), names(&page.deletions), page.cursor),
            (
                Ok(vec![PushResult::Deleted { name: block(1) }]),
                Vec::new(),
                vec![FIRST.to_owned()],
                cursor(3, 0)
            )
        );
    }
);

scenario!(
    "46: a record of the kind `settings`, under the name of a library's settings, is saved, updated and pulled back.",
    fn scenario_46_a_record_of_the_kind_settings_is_saved_updated_and_pulled_back(run, 46) {
        let name = RecordName::parse("settings.00000000-0000-0000-0000-000000000000")
            .unwrap_or_else(|| panic!("no name for the settings"));
        let kind = RecordKind::parse("settings").unwrap_or_else(|| panic!("no kind"));
        let settings = |payload: &str, expected| RecordSave {
            kind: kind.clone(),
            ..record(&name, payload, expected)
        };
        let saved = run.save(settings("font", None));
        run.save(settings("font and weight", Some(saved)));
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            shown(&page.records),
            pairs(&[("settings.00000000-0000-0000-0000-000000000000", "font and weight")])
        );
        assert_eq!(page.records[0].kind, kind);
    }
);

scenario!(
    "47: a record of the kind `ignoredwords`, under the name of a library's ignored words, is saved, updated and pulled back.",
    fn scenario_47_a_record_of_the_kind_ignoredwords_is_saved_updated_and_pulled_back(run, 47) {
        let name = RecordName::parse("ignoredwords.00000000-0000-0000-0000-000000000000")
            .unwrap_or_else(|| panic!("no name for the ignored words"));
        let kind = RecordKind::parse("ignoredwords").unwrap_or_else(|| panic!("no kind"));
        let words = |payload: &str, expected| RecordSave {
            kind: kind.clone(),
            ..record(&name, payload, expected)
        };
        let saved = run.save(words("teh", None));
        run.save(words("recieve and teh", Some(saved)));
        let page = run.page(FIRST_CURSOR);
        assert_eq!(
            shown(&page.records),
            pairs(&[("ignoredwords.00000000-0000-0000-0000-000000000000", "recieve and teh")])
        );
        assert_eq!(page.records[0].kind, kind);
    }
);
