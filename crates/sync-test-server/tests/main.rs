//! The contract scenarios against the in-memory server, and against the real Worker under `wrangler dev` through a
//! plain HTTP client, which only `livetree task sync-worker` runs (`.config/nextest.toml`).

mod memory_server;
mod real_worker;

macro_rules! contract_scenarios {
    ($server:expr) => {
        contract_scenarios!(
            @each $server;
            scenario_01_prepare_names_the_library_its_generation_and_the_device,
            scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof,
            scenario_03_an_empty_library_pulls_an_empty_last_page,
            scenario_04_a_full_pull_returns_every_live_record,
            scenario_05_a_cursor_returns_only_later_changes,
            scenario_06_every_record_once_across_pages,
            scenario_07_a_created_record_is_pulled_back,
            scenario_08_an_update_at_the_current_version_saves,
            scenario_09_an_update_at_a_stale_version_conflicts,
            scenario_10_creating_over_a_live_record_conflicts,
            scenario_11_deleting_at_a_stale_version_conflicts,
            scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone,
            scenario_13_deleting_a_missing_record_is_deleted,
            scenario_14_a_deletion_reaches_an_incremental_pull,
            scenario_16_the_writer_round_trips,
            scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote,
            scenario_18_a_batch_at_the_limits_round_trips,
            scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers,
            scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes,
            scenario_21_a_push_by_another_device_sends_changes_available,
            scenario_24_throttling_refuses_pull_and_push_with_a_delay,
            scenario_25_the_quota_refuses_only_pushes_that_add_bytes,
            scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page,
            scenario_28_a_save_against_the_tombstones_version_brings_the_record_back,
            scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again,
            scenario_30_a_claim_retried_by_its_device_answers_the_same_and_another_device_is_refused,
            scenario_31_a_challenge_is_used_once_and_bound_to_its_device,
            scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused,
            scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond,
            scenario_34_a_wrong_proof_leaves_the_counter,
            scenario_35_records_by_name_answer_current_deleted_and_not_found,
            scenario_36_a_request_of_another_generation_is_refused_with_the_generation,
        );
    };
    (@each $server:expr; $($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let mut server = $server;
                sync_test_server::contract::$name(&mut server);
            }
        )*
    };
}

use contract_scenarios;
