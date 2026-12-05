use sync_protocol::{
    AdmissionCounter, AdmissionProof, ChallengeRequest, ClaimRequest, Cursor, DeviceKey,
    DeviceRegistration, Generation, LibraryId, LibraryKey, PullRequest, SealingRoot, Sequence,
    ServerFailure, SessionRequest, SignedIn, SyncServer, Timestamp, auth_message,
};
use sync_test_server::contract::EVERY_SCENARIO;
use sync_test_server::{MemoryServer, ServerSettings};

use crate::contract_scenarios;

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
            "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45",
        ]
    );
}

fn signed_in_library(server: &mut MemoryServer) -> SignedIn {
    let library = LibraryId::new([
        0x01, 0x9a, 0x7b, 0x3c, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 0xff,
    ]);
    let library_key = LibraryKey::new([0x5a; 16]);
    let device = DeviceKey::from_scalar([1; 32]).expect("a device key");
    let first_proof = AdmissionProof::derive(&library_key, library, AdmissionCounter::SMALLEST);
    let subkey = SealingRoot::derive(&library_key, library).device_subkey();
    let claim = ClaimRequest {
        device: DeviceRegistration {
            device_id: device.device_id(),
            label: device.label(&subkey, [7; 12]),
            sign_pub: device.sign_pub(),
        },
        verifier: first_proof.verifier(),
    };
    server.claim(library, &claim).expect("the claim");
    let device_id = device.device_id();
    let challenge = server
        .challenge(library, &ChallengeRequest { device_id })
        .expect("the challenge");
    let session = SessionRequest {
        device_id,
        nonce: challenge.nonce,
        signature: device.sign(&auth_message(library, &challenge.nonce)),
    };
    let token = server
        .session(library, &session)
        .expect("the session")
        .token;
    SignedIn { library, token }
}

#[test]
fn a_pull_that_loses_its_reply_spends_both_lost_reply_knobs() {
    let mut server = memory_server();
    let signed = signed_in_library(&mut server);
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
