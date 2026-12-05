use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sync_protocol::{
    AdmissionCounter, AdmissionCounterReply, ChallengeNonce, ChallengeReply, ChallengeRequest,
    Cursor, DeviceId, FetchReply, FetchRequest, FetchResult, Generation, LibraryId, LibraryReply,
    PrepareReply, PullRequest, PushReply, PushResult, RecordKind, RecordName, RecordPayload,
    Sequence, ServerRecord, SessionReply, SessionRequest, SessionSignature, SessionToken,
    Timestamp, Version, Writer, parse_json, to_json,
};

const LIBRARY: &str = "AQEBAQEBAQEBAQEBAQEBAQ";
const DEVICE: &str = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI";
const NONCE: &str = "AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM";
const SIGNATURE: &str =
    "BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBA";
const TOKEN: &str = "BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU";
const RECORD: &str = concat!(
    r#"{"name":"note.a","kind":"note","parent":null,"writer":"device-one","version":7,"#,
    r#""payload":"aGk"}"#
);

fn written_and_read<T>(body: &T, text: &str) -> (String, Option<T>)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    (to_json(body), parse_json::<T>(text).ok())
}

fn generation(number: u64) -> Generation {
    Generation::new(number).unwrap_or(Generation::SMALLEST)
}

fn version(number: u64) -> Version {
    Version::new(number).unwrap_or(Version::SMALLEST)
}

fn timestamp(milliseconds: u64) -> Timestamp {
    Timestamp::new(milliseconds).unwrap_or_default()
}

fn name(text: &str) -> RecordName {
    RecordName::parse(text).unwrap_or_else(|| panic!("{text} is a record name"))
}

fn record() -> ServerRecord {
    ServerRecord {
        name: name("note.a"),
        kind: RecordKind::parse("note").unwrap_or_else(|| panic!("note is a kind")),
        parent: None,
        writer: Writer::parse("device-one").unwrap_or_else(|| panic!("device-one is a writer")),
        version: version(7),
        payload: RecordPayload::new(b"hi".to_vec()).unwrap_or_else(|| panic!("a payload")),
    }
}

fn cursor() -> Cursor {
    Cursor {
        generation: generation(1),
        seq: Sequence::new(9).unwrap_or_default(),
        floor: Sequence::new(2).unwrap_or_default(),
    }
}

#[test]
fn a_claim_is_answered_with_the_library_and_its_generation() {
    let reply = LibraryReply {
        library: LibraryId::new([1; 16]),
        generation: generation(3),
    };
    let text = format!(r#"{{"libraryID":"{LIBRARY}","generation":3}}"#);

    assert_eq!(written_and_read(&reply, &text), (text, Some(reply)));
}

#[test]
fn a_counter_reply_holds_four_bytes_at_most() {
    let reply = AdmissionCounterReply {
        counter: AdmissionCounter::new(5).unwrap_or_default(),
    };
    let text = r#"{"counter":5}"#;

    assert_eq!(
        (
            written_and_read(&reply, text),
            parse_json::<AdmissionCounterReply>(r#"{"counter":4294967295}"#)
                .ok()
                .map(|reply| reply.counter.get()),
            parse_json::<AdmissionCounterReply>(r#"{"counter":4294967296}"#)
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default()
                .split(" at line")
                .next()
                .map(str::to_owned),
        ),
        (
            (text.to_owned(), Some(reply)),
            Some(4_294_967_295),
            Some("must be an integer from 0 to 4294967295".to_owned())
        )
    );
}

#[test]
fn a_challenge_is_asked_for_by_the_device_and_answered_with_a_nonce_and_its_expiry() {
    let request = ChallengeRequest {
        device_id: DeviceId::new([2; 32]),
    };
    let reply = ChallengeReply {
        nonce: ChallengeNonce::new([3; 32]),
        expires_at: timestamp(1_000),
    };
    let request_text = format!(r#"{{"deviceID":"{DEVICE}"}}"#);
    let reply_text = format!(r#"{{"nonce":"{NONCE}","expiresAt":1000}}"#);

    assert_eq!(
        (
            written_and_read(&request, &request_text),
            written_and_read(&reply, &reply_text)
        ),
        ((request_text, Some(request)), (reply_text, Some(reply)))
    );
}

#[test]
fn a_session_is_asked_for_with_a_signed_nonce_and_answered_with_a_token_and_its_expiry() {
    let request = SessionRequest {
        device_id: DeviceId::new([2; 32]),
        nonce: ChallengeNonce::new([3; 32]),
        signature: SessionSignature::new([4; 64]),
    };
    let reply = SessionReply {
        token: SessionToken::new([5; 32]),
        expires_at: timestamp(2_000),
    };
    let request_text =
        format!(r#"{{"deviceID":"{DEVICE}","nonce":"{NONCE}","signature":"{SIGNATURE}"}}"#);
    let reply_text = format!(r#"{{"token":"{TOKEN}","expiresAt":2000}}"#);

    assert_eq!(
        (
            written_and_read(&request, &request_text),
            written_and_read(&reply, &reply_text)
        ),
        ((request_text, Some(request)), (reply_text, Some(reply)))
    );
}

#[test]
fn a_prepare_reply_names_the_library_its_generation_and_the_device() {
    let reply = PrepareReply {
        library: LibraryId::new([1; 16]),
        generation: generation(3),
        device_id: DeviceId::new([2; 32]),
    };
    let text = format!(r#"{{"libraryID":"{LIBRARY}","generation":3,"deviceID":"{DEVICE}"}}"#);

    assert_eq!(written_and_read(&reply, &text), (text, Some(reply)));
}

#[test]
fn a_pull_request_carries_its_cursor() {
    let request = PullRequest { cursor: cursor() };
    let text = r#"{"cursor":{"generation":1,"seq":9,"floor":2}}"#;

    assert_eq!(
        written_and_read(&request, text),
        (text.to_owned(), Some(request))
    );
}

#[test]
fn a_fetch_asks_by_name_and_is_answered_with_a_result_for_each() {
    let request = FetchRequest::new(generation(1), vec![name("note.a"), name("note.b")])
        .unwrap_or_else(|problem| panic!("{problem}"));
    let reply = FetchReply {
        results: vec![
            FetchResult::Current { record: record() },
            FetchResult::Deleted {
                name: name("note.b"),
            },
            FetchResult::NotFound {
                name: name("note.c"),
            },
        ],
    };
    let request_text = r#"{"generation":1,"names":["note.a","note.b"]}"#;
    let reply_text = format!(
        r#"{{"results":[{{"status":"current","record":{RECORD}}},{{"status":"deleted","name":"note.b"}},{{"status":"notFound","name":"note.c"}}]}}"#
    );

    assert_eq!(
        (
            written_and_read(&request, request_text),
            written_and_read(&reply, &reply_text)
        ),
        (
            (request_text.to_owned(), Some(request)),
            (reply_text, Some(reply))
        )
    );
}

#[test]
fn a_push_is_answered_with_a_result_for_each_save_and_deletion() {
    let reply = PushReply {
        results: vec![
            PushResult::Saved {
                name: name("note.a"),
                version: version(8),
            },
            PushResult::Deleted {
                name: name("note.b"),
            },
            PushResult::Conflict {
                name: name("note.a"),
                server: record(),
            },
            PushResult::NotFound {
                name: name("note.c"),
            },
        ],
    };
    let text = format!(
        concat!(
            r#"{{"results":[{{"status":"saved","name":"note.a","version":8}},{{"status":"deleted","name":"note.b"}},"#,
            r#"{{"status":"conflict","name":"note.a","server":{}}},{{"status":"notFound","name":"note.c"}}]}}"#
        ),
        RECORD
    );

    assert_eq!(written_and_read(&reply, &text), (text, Some(reply)));
}
