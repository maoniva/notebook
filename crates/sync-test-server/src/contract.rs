mod access;
mod library;
mod limits;
mod paging;
mod records;
mod run;
mod worker_test_build;

use sync_protocol::{LibraryId, SyncServer, Timestamp};

use crate::MemoryServer;

pub use self::worker_test_build::WorkerTestBuild;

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

/// The one list of the contract scenarios, from which the crate's `pub use`, its [`EVERY_SCENARIO`] and each test
/// program's tests of one scenario come.
///
/// It calls `$callback!` with the tokens given in its parentheses, a `;`, and every scenario as `module::name`, in
/// the order of their numbers.
#[macro_export]
macro_rules! for_every_scenario {
    ($callback:ident!($($arguments:tt)*)) => {
        $callback! {
            $($arguments)*;
            access::scenario_01_prepare_names_the_library_its_generation_and_the_device,
            access::scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof,
            records::scenario_03_an_empty_library_pulls_an_empty_last_page,
            records::scenario_04_a_full_pull_returns_every_live_record,
            records::scenario_05_a_cursor_returns_only_later_changes,
            records::scenario_06_every_record_once_across_pages,
            records::scenario_07_a_created_record_is_pulled_back,
            records::scenario_08_an_update_at_the_current_version_saves,
            records::scenario_09_an_update_at_a_stale_version_conflicts,
            records::scenario_10_creating_over_a_live_record_conflicts,
            records::scenario_11_deleting_at_a_stale_version_conflicts,
            records::scenario_12_updating_a_missing_record_is_not_found_and_a_deleted_one_answers_its_tombstone,
            records::scenario_13_deleting_a_missing_record_is_deleted,
            records::scenario_14_a_deletion_reaches_an_incremental_pull,
            records::scenario_16_the_writer_round_trips,
            records::scenario_17_a_push_replayed_after_a_lost_reply_conflicts_with_what_it_wrote,
            limits::scenario_18_a_batch_at_the_limits_round_trips,
            records::scenario_19_an_expired_cursor_fails_and_a_pull_from_0_recovers,
            library::scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes,
            library::scenario_21_a_push_by_another_device_sends_changes_available,
            limits::scenario_24_throttling_refuses_pull_and_push_with_a_delay,
            limits::scenario_25_the_quota_refuses_only_pushes_that_add_bytes,
            records::scenario_26_a_pull_whose_reply_is_lost_gives_no_part_of_a_page,
            records::scenario_28_a_save_against_the_tombstones_version_brings_the_record_back,
            access::scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again,
            access::scenario_30_a_claim_retried_by_an_admitted_device_answers_the_same_and_another_device_is_refused,
            access::scenario_31_a_challenge_is_used_once_and_bound_to_its_device,
            access::scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused,
            access::scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond,
            access::scenario_34_a_wrong_proof_leaves_the_counter,
            records::scenario_35_records_by_name_answer_current_deleted_and_not_found,
            records::scenario_36_a_request_of_another_generation_is_refused_with_the_generation,
            access::scenario_37_a_device_keeps_its_eight_newest_challenges,
            library::scenario_38_a_socket_with_a_token_that_is_no_session_is_refused,
            library::scenario_39_a_ready_socket_whose_session_expired_is_refused_at_the_next_push,
            paging::scenario_40_a_cursor_ahead_of_the_library_is_expired,
            paging::scenario_41_a_paged_pull_below_the_floor_keeps_going_until_the_floor_moves,
            paging::scenario_42_a_page_is_cut_by_its_bytes,
            paging::scenario_43_a_fetch_is_cut_by_its_bytes,
            paging::scenario_44_a_save_against_a_pruned_tombstone_is_not_found_and_a_create_is_saved,
            records::scenario_45_a_deletion_with_no_expected_version_deletes_the_live_record,
            records::scenario_46_a_record_of_the_kind_settings_is_saved_updated_and_pulled_back,
            records::scenario_47_a_record_of_the_kind_ignoredwords_is_saved_updated_and_pulled_back,
        }
    };
}

macro_rules! scenario_list {
    (; $($module:ident::$name:ident),* $(,)?) => {
        $(pub use $module::$name;)*

        #[doc = "Every scenario, by name, in the order of their numbers, for a client of the real Worker to run \
                 through its own network code."]
        pub const EVERY_SCENARIO: &[(&str, Scenario)] = &[$((stringify!($name), $name)),*];
    };
}

for_every_scenario!(scenario_list!());
