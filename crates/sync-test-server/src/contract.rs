mod access;
mod library;
mod limits;
mod records;
mod run;

use sync_protocol::{LibraryId, SyncServer, Timestamp};

use crate::MemoryServer;

/// A server the contract scenarios run against: the requests of [`SyncServer`], and the knobs that both the
/// in-memory server and the Worker's test build turn.
pub trait ContractServer: SyncServer {
    /// Sets the server's clock, which stays at this time until it is set again.
    fn set_clock(&mut self, now: Timestamp);

    /// Loses the reply to the next request, after the server has done its work.
    fn lose_next_reply(&mut self);

    /// Counts the library as holding this many bytes of payloads.
    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64);
}

impl ContractServer for MemoryServer {
    fn set_clock(&mut self, now: Timestamp) {
        Self::set_clock(self, now);
    }

    fn lose_next_reply(&mut self) {
        Self::lose_next_reply(self);
    }

    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        Self::set_used_bytes(self, library, bytes);
    }
}

macro_rules! scenario {
    ($doc:literal, fn $name:ident($run:ident, $number:literal) $body:block) => {
        #[doc = $doc]
        #[doc = ""]
        #[doc = "# Panics"]
        #[doc = ""]
        #[doc = "When the server breaks the contract."]
        pub fn $name(server: &mut dyn $crate::contract::ContractServer) {
            let $run = &mut $crate::contract::run::Run::start(server, $number);
            $body
        }
    };
}

use scenario;

pub use access::{
    scenario_01_prepare_names_the_library_its_generation_and_the_device,
    scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof,
    scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again,
    scenario_30_a_claim_retried_by_its_device_answers_the_same_and_another_device_is_refused,
    scenario_31_a_challenge_is_used_once_and_bound_to_its_device,
    scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused,
    scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond,
    scenario_34_a_wrong_proof_leaves_the_counter,
};
pub use library::{
    scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes,
    scenario_21_a_push_by_another_device_sends_changes_available,
};
pub use limits::{
    scenario_18_a_batch_at_the_limits_round_trips,
    scenario_24_throttling_refuses_pull_and_push_with_a_delay,
    scenario_25_the_quota_refuses_only_pushes_that_add_bytes,
};
pub use records::{
    scenario_03_an_empty_library_pulls_an_empty_last_page,
    scenario_04_a_full_pull_returns_every_live_record,
    scenario_05_a_cursor_returns_only_later_changes, scenario_06_every_record_once_across_pages,
    scenario_07_a_created_record_is_pulled_back,
    scenario_08_an_update_at_the_current_version_saves,
    scenario_09_an_update_at_a_stale_version_conflicts,
    scenario_10_creating_over_a_live_record_conflicts,
    scenario_11_deleting_at_a_stale_version_conflicts,
    scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone,
    scenario_13_deleting_a_missing_record_is_deleted,
    scenario_14_a_deletion_reaches_an_incremental_pull, scenario_16_the_writer_round_trips,
    scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote,
    scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers,
    scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page,
    scenario_28_a_save_against_the_tombstones_version_brings_the_record_back,
    scenario_35_records_by_name_answer_current_deleted_and_not_found,
    scenario_36_a_request_of_another_generation_is_refused_with_the_generation,
};

/// Starts the library of `scenario` on `server` with the scenarios' founding device, and signs it in, for a test
/// of a client that needs a session and is no scenario of its own.
///
/// # Panics
///
/// When the server refuses the claim or the session.
pub fn founded_library(server: &mut dyn ContractServer, scenario: u8) -> sync_protocol::SignedIn {
    run::Run::start(server, scenario).founder
}

/// A contract scenario: it runs against a server and panics when the server breaks the contract.
pub type Scenario = fn(&mut dyn ContractServer);

/// Every scenario, by name, in the order of their numbers, for a client of the real Worker to run through its own
/// network code.
pub const EVERY_SCENARIO: &[(&str, Scenario)] = &[
    ("scenario_01_prepare_names_the_library_its_generation_and_the_device", scenario_01_prepare_names_the_library_its_generation_and_the_device),
    ("scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof", scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof),
    ("scenario_03_an_empty_library_pulls_an_empty_last_page", scenario_03_an_empty_library_pulls_an_empty_last_page),
    ("scenario_04_a_full_pull_returns_every_live_record", scenario_04_a_full_pull_returns_every_live_record),
    ("scenario_05_a_cursor_returns_only_later_changes", scenario_05_a_cursor_returns_only_later_changes),
    ("scenario_06_every_record_once_across_pages", scenario_06_every_record_once_across_pages),
    ("scenario_07_a_created_record_is_pulled_back", scenario_07_a_created_record_is_pulled_back),
    ("scenario_08_an_update_at_the_current_version_saves", scenario_08_an_update_at_the_current_version_saves),
    ("scenario_09_an_update_at_a_stale_version_conflicts", scenario_09_an_update_at_a_stale_version_conflicts),
    ("scenario_10_creating_over_a_live_record_conflicts", scenario_10_creating_over_a_live_record_conflicts),
    ("scenario_11_deleting_at_a_stale_version_conflicts", scenario_11_deleting_at_a_stale_version_conflicts),
    ("scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone", scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone),
    ("scenario_13_deleting_a_missing_record_is_deleted", scenario_13_deleting_a_missing_record_is_deleted),
    ("scenario_14_a_deletion_reaches_an_incremental_pull", scenario_14_a_deletion_reaches_an_incremental_pull),
    ("scenario_16_the_writer_round_trips", scenario_16_the_writer_round_trips),
    ("scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote", scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote),
    ("scenario_18_a_batch_at_the_limits_round_trips", scenario_18_a_batch_at_the_limits_round_trips),
    ("scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers", scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers),
    ("scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes", scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes),
    ("scenario_21_a_push_by_another_device_sends_changes_available", scenario_21_a_push_by_another_device_sends_changes_available),
    ("scenario_24_throttling_refuses_pull_and_push_with_a_delay", scenario_24_throttling_refuses_pull_and_push_with_a_delay),
    ("scenario_25_the_quota_refuses_only_pushes_that_add_bytes", scenario_25_the_quota_refuses_only_pushes_that_add_bytes),
    ("scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page", scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page),
    ("scenario_28_a_save_against_the_tombstones_version_brings_the_record_back", scenario_28_a_save_against_the_tombstones_version_brings_the_record_back),
    ("scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again", scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again),
    ("scenario_30_a_claim_retried_by_its_device_answers_the_same_and_another_device_is_refused", scenario_30_a_claim_retried_by_its_device_answers_the_same_and_another_device_is_refused),
    ("scenario_31_a_challenge_is_used_once_and_bound_to_its_device", scenario_31_a_challenge_is_used_once_and_bound_to_its_device),
    ("scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused", scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused),
    ("scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond", scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond),
    ("scenario_34_a_wrong_proof_leaves_the_counter", scenario_34_a_wrong_proof_leaves_the_counter),
    ("scenario_35_records_by_name_answer_current_deleted_and_not_found", scenario_35_records_by_name_answer_current_deleted_and_not_found),
    ("scenario_36_a_request_of_another_generation_is_refused_with_the_generation", scenario_36_a_request_of_another_generation_is_refused_with_the_generation),
];
