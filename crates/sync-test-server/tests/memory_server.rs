use sync_protocol::{
    Cursor, Generation, PullRequest, Sequence, ServerFailure, SyncServer, Timestamp,
};
use sync_test_server::contract::{EVERY_SCENARIO, founded_library};
use sync_test_server::{MemoryServer, ServerSettings};

use crate::contract_scenarios;

const LIBRARY_NO_SCENARIO_USES: u8 = 200;

fn memory_server() -> MemoryServer {
    MemoryServer::new(Timestamp::SMALLEST, 7)
}

contract_scenarios!(memory_server());

fn deployed_var(name: &str) -> Option<u64> {
    let wrangler = include_str!("../../../services/sync/wrangler.toml");
    wrangler.lines().find_map(|line| {
        let value = line.strip_prefix(name)?.strip_prefix(" = \"")?;
        value.strip_suffix('"')?.parse().ok()
    })
}

#[test]
fn the_settings_are_the_workers_deployed_ones() {
    let deployed = ServerSettings {
        tombstone_retention_ms: deployed_var("TOMBSTONE_RETENTION_MS").unwrap_or_default(),
        quota_bytes: deployed_var("QUOTA_BYTES").unwrap_or_default(),
        rate_limit_requests: deployed_var("RATE_LIMIT_REQUESTS").unwrap_or_default(),
        rate_limit_window_ms: deployed_var("RATE_LIMIT_WINDOW_MS").unwrap_or_default(),
    };

    assert_eq!(ServerSettings::DEPLOYED, deployed);
}

#[test]
fn every_scenario_is_the_design_notes_numbers() {
    let numbers: Vec<&str> = EVERY_SCENARIO
        .iter()
        .map(|(name, _)| name.get(9..11).unwrap_or(name))
        .collect();

    assert_eq!(
        numbers,
        [
            "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14",
            "16", "17", "18", "19", "20", "21", "24", "25", "26", "28", "29", "30", "31", "32",
            "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46",
            "47",
        ]
    );
}

#[test]
fn a_pull_that_loses_its_reply_spends_both_lost_reply_knobs() {
    let mut server = memory_server();
    let signed = founded_library(&mut server, LIBRARY_NO_SCENARIO_USES);
    let request = PullRequest {
        cursor: Cursor {
            generation: Generation::SMALLEST,
            seq: Sequence::SMALLEST,
            floor: Sequence::SMALLEST,
        },
    };
    server.lose_next_reply();
    server.lose_next_pull_reply();

    let lost = server.pull(signed, &request).map(|page| page.more_coming);
    let answered = server.pull(signed, &request).map(|page| page.more_coming);

    assert_eq!((lost, answered), (Err(ServerFailure::NoReply), Ok(false)));
}
