use std::time::Duration;

use sync_protocol::{
    AdmissionCounter, AdmissionCounterReply, AdmissionProof, AdmissionRequest, ChallengeRequest,
    ClaimRequest, Cursor, DeviceKey, DeviceRegistration, Generation, LibraryId, LibraryKey,
    LibraryReply, PullReply, PullRequest, PushRequest, PushResult, RecordDeletion, RecordKind,
    RecordName, RecordPayload, RecordSave, SealingRoot, Sequence, ServerAnswer, ServerRecord,
    SessionRequest, SignedIn, SocketEvent, SocketId, Timestamp, Version, Writer, auth_message,
};

use crate::contract::ContractServer;

pub const START_MS: u64 = 1_800_000_000_000;

pub const SEVEN_DAYS_MS: u64 = 604_800_000;

pub const FIRST_CURSOR: Cursor = Cursor {
    generation: Generation::SMALLEST,
    seq: Sequence::SMALLEST,
    floor: Sequence::SMALLEST,
};

const FRAME_WAIT: Duration = Duration::from_secs(5);

const QUIET_WAIT: Duration = Duration::from_millis(300);

pub fn ok<T, E: std::fmt::Debug>(answer: Result<T, E>, what: &str) -> T {
    answer.unwrap_or_else(|failure| panic!("{what} failed: {failure:?}"))
}

pub fn device(number: u8) -> DeviceKey {
    DeviceKey::from_scalar([number; 32]).unwrap_or_else(|| panic!("no device key {number}"))
}

pub fn block(number: u64) -> RecordName {
    RecordName::parse(&format!("block.0190a4b2-6c00-7000-8000-{number:012}"))
        .unwrap_or_else(|| panic!("no block name for {number}"))
}

pub fn version(number: u64) -> Version {
    Version::new(number).unwrap_or_else(|| panic!("no version {number}"))
}

pub fn sequence(number: u64) -> Sequence {
    Sequence::new(number).unwrap_or_else(|| panic!("no sequence {number}"))
}

pub fn cursor(seq: u64, floor: u64) -> Cursor {
    Cursor {
        generation: Generation::SMALLEST,
        seq: sequence(seq),
        floor: sequence(floor),
    }
}

pub fn record(name: &RecordName, payload: &str, expected: Option<u64>) -> RecordSave {
    record_by("device-one", name, payload, expected)
}

pub fn record_by(
    writer: &str,
    name: &RecordName,
    payload: &str,
    expected: Option<u64>,
) -> RecordSave {
    RecordSave {
        name: name.clone(),
        kind: RecordKind::parse("block").unwrap_or_else(|| panic!("no kind")),
        parent: None,
        writer: Writer::parse(writer).unwrap_or_else(|| panic!("no writer {writer}")),
        expected_version: expected.map(version),
        payload: RecordPayload::new(payload.as_bytes().to_vec())
            .unwrap_or_else(|| panic!("payload too large")),
    }
}

pub fn server_record(name: &RecordName, payload: &str, at: u64) -> ServerRecord {
    let saved = record(name, payload, None);
    ServerRecord {
        name: saved.name,
        kind: saved.kind,
        parent: None,
        writer: saved.writer,
        version: version(at),
        payload: saved.payload,
    }
}

pub fn deletion(name: &RecordName, expected: Option<u64>) -> RecordDeletion {
    RecordDeletion {
        name: name.clone(),
        expected_version: expected.map(version),
    }
}

pub fn shown(records: &[ServerRecord]) -> Vec<(String, String)> {
    records
        .iter()
        .map(|record| {
            (
                record.name.as_str().to_owned(),
                String::from_utf8_lossy(record.payload.bytes()).into_owned(),
            )
        })
        .collect()
}

pub fn names(names: &[RecordName]) -> Vec<String> {
    names.iter().map(|name| name.as_str().to_owned()).collect()
}

pub const fn scenario_library(scenario: u8) -> LibraryId {
    LibraryId::new([
        0x01, 0x9a, 0x7b, 0x3c, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        scenario,
    ])
}

pub const fn library_key() -> LibraryKey {
    LibraryKey::new([0x5a; 16])
}

pub fn proof(library: LibraryId, counter: u64) -> AdmissionProof {
    let counter = AdmissionCounter::new(counter).unwrap_or_else(|| panic!("no counter {counter}"));
    AdmissionProof::derive(&library_key(), library, counter)
}

pub fn registration(library: LibraryId, key: &DeviceKey) -> DeviceRegistration {
    let subkey = SealingRoot::derive(&library_key(), library).device_subkey();
    DeviceRegistration {
        device_id: key.device_id(),
        label: key.label(&subkey, [7; 12]),
        sign_pub: key.sign_pub(),
    }
}

/// One scenario's library on a server, started by its founding device, with the clock at a fixed time.
pub struct Run<'server> {
    pub server: &'server mut dyn ContractServer,
    pub library: LibraryId,
    pub founder: SignedIn,
}

impl<'server> Run<'server> {
    pub fn start(server: &'server mut dyn ContractServer, scenario: u8) -> Self {
        let library = scenario_library(scenario);
        server.set_clock(at(0));
        let reply = claim(server, library, &device(1));
        assert_eq!(
            reply.ok(),
            Some(LibraryReply {
                library,
                generation: Generation::SMALLEST
            }),
            "the claim"
        );
        let founder = ok(sign_in(server, library, &device(1)), "signing in");
        Self {
            server,
            library,
            founder,
        }
    }

    pub fn set_clock(&mut self, after_start_ms: u64) {
        self.server.set_clock(at(after_start_ms));
    }

    pub fn sign_in(&mut self, key: &DeviceKey) -> ServerAnswer<SignedIn> {
        sign_in(self.server, self.library, key)
    }

    pub fn admit_with(
        &mut self,
        key: &DeviceKey,
        counter: u64,
    ) -> ServerAnswer<AdmissionCounterReply> {
        let request = AdmissionRequest {
            device: registration(self.library, key),
            proof: proof(self.library, counter),
            next_verifier: proof(self.library, counter + 1).verifier(),
        };
        self.server.admit(self.library, &request)
    }

    pub fn admission_counter(&mut self) -> u64 {
        ok(
            self.server.admission_counter(self.library),
            "reading the counter",
        )
        .counter
        .get()
    }

    pub fn admit(&mut self, key: &DeviceKey) -> SignedIn {
        let counter = self.admission_counter();
        ok(self.admit_with(key, counter), "admitting");
        ok(self.sign_in(key), "signing in after admission")
    }

    pub fn push_as(
        &mut self,
        signed: SignedIn,
        saves: Vec<RecordSave>,
        deletions: Vec<RecordDeletion>,
    ) -> ServerAnswer<Vec<PushResult>> {
        let request = ok(
            PushRequest::new(Generation::SMALLEST, saves, deletions),
            "the push",
        );
        self.server
            .push(signed, &request)
            .map(|reply| reply.results)
    }

    pub fn push(
        &mut self,
        saves: Vec<RecordSave>,
        deletions: Vec<RecordDeletion>,
    ) -> ServerAnswer<Vec<PushResult>> {
        self.push_as(self.founder, saves, deletions)
    }

    pub fn save(&mut self, saved: RecordSave) -> u64 {
        let name = saved.name.clone();
        match ok(self.push(vec![saved], Vec::new()), "the save").as_slice() {
            [
                PushResult::Saved {
                    name: result,
                    version,
                },
            ] if *result == name => version.get(),
            other => panic!("expected {name:?} saved, got {other:?}"),
        }
    }

    pub fn delete(&mut self, name: &RecordName, expected: u64) {
        let results = ok(
            self.push(Vec::new(), vec![deletion(name, Some(expected))]),
            "the deletion",
        );
        assert_eq!(
            results,
            [PushResult::Deleted { name: name.clone() }],
            "the deletion"
        );
    }

    pub fn pull(&mut self, cursor: Cursor) -> ServerAnswer<PullReply> {
        self.server.pull(self.founder, &PullRequest { cursor })
    }

    pub fn page(&mut self, cursor: Cursor) -> PullReply {
        ok(self.pull(cursor), "the pull")
    }

    pub fn socket(&mut self, signed: SignedIn) -> SocketId {
        ok(self.server.open_socket(signed), "opening the socket")
    }

    pub fn events(&mut self, socket: SocketId, count: usize) -> Vec<SocketEvent> {
        let mut events = Vec::new();
        while events.len() < count {
            let arrived = self.server.socket_events(socket, FRAME_WAIT);
            if arrived.is_empty() {
                break;
            }
            events.extend(arrived);
        }
        events
    }

    pub fn quiet(&mut self, socket: SocketId) -> Vec<SocketEvent> {
        self.server.socket_events(socket, QUIET_WAIT)
    }
}

pub fn at(after_start_ms: u64) -> Timestamp {
    Timestamp::new(START_MS + after_start_ms).unwrap_or_else(|| panic!("no time"))
}

pub fn claim(
    server: &mut dyn ContractServer,
    library: LibraryId,
    key: &DeviceKey,
) -> ServerAnswer<LibraryReply> {
    let request = ClaimRequest {
        device: registration(library, key),
        verifier: proof(library, 0).verifier(),
    };
    server.claim(library, &request)
}

pub fn sign_in(
    server: &mut dyn ContractServer,
    library: LibraryId,
    key: &DeviceKey,
) -> ServerAnswer<SignedIn> {
    let device_id = key.device_id();
    let challenge = server.challenge(library, &ChallengeRequest { device_id })?;
    let request = SessionRequest {
        device_id,
        nonce: challenge.nonce,
        signature: key.sign(&auth_message(library, &challenge.nonce)),
    };
    let session = server.session(library, &request)?;
    Ok(SignedIn {
        library,
        token: session.token,
    })
}
