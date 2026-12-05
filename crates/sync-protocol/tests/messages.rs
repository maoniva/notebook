use sync_protocol::{
    ClientFrame, Cursor, ErrorReply, FetchRequest, Generation, PullReply, PushRequest, PushResult,
    RecordDeletion, RecordKind, RecordName, RecordPayload, RecordSave, RefusalMessage, RetryAfter,
    SealedParent, Sequence, ServerFrame, SessionToken, Version, Writer, parse_json, to_json,
};

const ENCODED: &str = concat!(
    r#"{"generation":3,"saves":[{"name":"block.00000000-0000-0000-0000-000000000001","kind":"block","parent":"AQI","#,
    r#""writer":"device-one","expectedVersion":9,"payload":"aGk"}],"#,
    r#""deletions":[{"name":"note.00000000-0000-0000-0000-000000000002","expectedVersion":null}]}"#
);

fn name(text: &str) -> RecordName {
    RecordName::parse(text).unwrap_or_else(|| panic!("{text} is a record name"))
}

fn generation(number: u64) -> Generation {
    Generation::new(number).unwrap_or(Generation::SMALLEST)
}

fn request() -> PushRequest {
    PushRequest::new(
        generation(3),
        vec![RecordSave {
            name: name("block.00000000-0000-0000-0000-000000000001"),
            kind: RecordKind::parse("block").unwrap_or_else(|| panic!("block is a kind")),
            parent: SealedParent::new(vec![1, 2]),
            writer: Writer::parse("device-one").unwrap_or_else(|| panic!("device-one is a writer")),
            expected_version: Version::new(9),
            payload: RecordPayload::new(b"hi".to_vec())
                .unwrap_or_else(|| panic!("two bytes are a payload")),
        }],
        vec![RecordDeletion {
            name: name("note.00000000-0000-0000-0000-000000000002"),
            expected_version: None,
        }],
    )
    .unwrap_or_else(|problem| panic!("{problem}"))
}

fn refusal<T: serde::de::DeserializeOwned>(text: &str) -> String {
    parse_json::<T>(text)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

#[test]
fn a_push_request_encodes_bytes_as_base64url_fields() {
    assert_eq!(to_json(&request()), ENCODED);
}

#[test]
fn a_push_request_parses_back_to_the_same_values() {
    assert_eq!(parse_json::<PushRequest>(ENCODED).ok(), Some(request()));
}

#[test]
fn a_body_with_a_broken_field_a_missing_one_or_an_unknown_one_is_refused() {
    let refusals = [
        refusal::<PushRequest>(&ENCODED.replace(r#""kind":"block""#, r#""kind":"Block""#)),
        refusal::<PushRequest>(
            &ENCODED.replace(r#""expectedVersion":9"#, r#""expectedVersion":0"#),
        ),
        refusal::<PushRequest>(&ENCODED.replace(r#""generation":3"#, r#""generation":3.5"#)),
        refusal::<PushRequest>(&ENCODED.replace(r#""parent":"AQI","#, "")),
        refusal::<PushRequest>(
            &ENCODED.replace(r#""payload":"aGk""#, r#""payload":"aGk","blob":null"#),
        ),
        refusal::<PushRequest>(&ENCODED.replace(r#""payload":"aGk""#, r#""payload":"aGk=""#)),
        refusal::<PushRequest>(&format!("{}{}", "[".repeat(20), "]".repeat(20))),
    ];
    let starts: Vec<&str> = refusals
        .iter()
        .map(|refusal| refusal.split(" at line").next().unwrap_or_default())
        .collect();

    assert_eq!(
        starts,
        [
            "must be a record kind",
            "must be an integer from 1 to 9007199254740991",
            "invalid type: floating point `3.5`, expected u64",
            "missing field `parent`",
            "unknown field `blob`, expected one of `name`, `kind`, `parent`, `writer`, `expectedVersion`, `payload`",
            "must be base64url of 0 to 1048576 bytes",
            "invalid type: sequence, expected u64",
        ]
    );
}

#[test]
fn a_push_that_names_a_record_twice_or_holds_too_much_is_refused() {
    let save = request().saves()[0].clone();
    let deletion = |text: &str| RecordDeletion {
        name: name(text),
        expected_version: None,
    };
    let twice = PushRequest::new(
        generation(1),
        vec![save.clone()],
        vec![deletion("block.00000000-0000-0000-0000-000000000001")],
    );
    let many: Vec<RecordDeletion> = (0..401)
        .map(|index| deletion(&format!("note.{index}")))
        .collect();
    let large = RecordSave {
        payload: RecordPayload::new(vec![0; 1_048_576]).unwrap_or_else(|| panic!("a full payload")),
        ..save
    };
    let heavy = PushRequest::new(
        generation(1),
        vec![
            large.clone(),
            RecordSave {
                name: name("block.2"),
                ..large.clone()
            },
            RecordSave {
                name: name("block.3"),
                ..large
            },
        ],
        vec![],
    );

    assert_eq!(
        [
            twice.err().map(|problem| problem.to_string()),
            PushRequest::new(generation(1), vec![], many)
                .err()
                .map(|problem| problem.to_string()),
            heavy.err().map(|problem| problem.to_string()),
        ],
        [
            Some("names a record twice".to_owned()),
            Some("has more than 400 records".to_owned()),
            Some("has more than 2097152 payload bytes".to_owned()),
        ]
    );
}

#[test]
fn a_fetch_names_one_to_64_records_each_once() {
    let body = |names: &str| format!(r#"{{"generation":1,"names":[{names}]}}"#);
    let names = |count: usize| {
        (0..count)
            .map(|index| format!(r#""note.{index}""#))
            .collect::<Vec<_>>()
            .join(",")
    };

    assert_eq!(
        [
            refusal::<FetchRequest>(&body(r#""note.a""#)),
            refusal::<FetchRequest>(&body("")),
            refusal::<FetchRequest>(&body(r#""note.a","note.a""#)),
            refusal::<FetchRequest>(&body(&names(64))),
            refusal::<FetchRequest>(&body(&names(65)))
                .split(" at line")
                .next()
                .unwrap_or_default()
                .to_owned(),
        ],
        [
            "",
            "names is empty",
            "names a record twice",
            "",
            "names more than 64 records"
        ]
    );
}

#[test]
fn tagged_unions_refuse_unknown_tags() {
    assert_eq!(
        [
            refusal::<PushResult>(r#"{"status":"lost","name":"x"}"#),
            refusal::<ServerFrame>(r#"{"type":"hello"}"#),
            refusal::<ErrorReply>(r#"{"error":"teapot"}"#),
        ]
        .map(|refusal| refusal
            .split(", expected")
            .next()
            .unwrap_or_default()
            .to_owned()),
        [
            "unknown variant `lost`",
            "unknown variant `hello`",
            "unknown variant `teapot`"
        ]
    );
}

#[test]
fn error_replies_parse_each_kind_with_its_status_and_write_the_same_text() {
    let texts = [
        r#"{"error":"badRequest","message":"no"}"#,
        r#"{"error":"unauthorized"}"#,
        r#"{"error":"notLinked"}"#,
        r#"{"error":"notFound"}"#,
        r#"{"error":"generationMismatch","generation":2}"#,
        r#"{"error":"libraryExists"}"#,
        r#"{"error":"cursorExpired"}"#,
        r#"{"error":"tooLarge"}"#,
        r#"{"error":"retry","retryAfter":3}"#,
        r#"{"error":"internal"}"#,
        r#"{"error":"quotaExceeded"}"#,
    ];
    let replies: Vec<Option<(u16, String)>> = texts
        .iter()
        .map(|text| {
            parse_json::<ErrorReply>(text)
                .ok()
                .map(|reply| (reply.http_status(), to_json(&reply)))
        })
        .collect();

    assert_eq!(
        replies,
        [400, 401, 401, 404, 409, 409, 410, 413, 429, 500, 507]
            .iter()
            .zip(texts)
            .map(|(status, text)| Some((*status, text.to_owned())))
            .collect::<Vec<_>>()
    );
}

#[test]
fn error_replies_parse_to_their_kinds() {
    assert_eq!(
        [
            r#"{"error":"badRequest","message":"no"}"#,
            r#"{"error":"generationMismatch","generation":2}"#,
            r#"{"error":"retry","retryAfter":3}"#,
            r#"{"error":"tooLarge"}"#,
        ]
        .map(|text| parse_json::<ErrorReply>(text).ok()),
        [
            Some(ErrorReply::BadRequest {
                message: RefusalMessage::parse("no").unwrap_or_else(|| panic!("a message"))
            }),
            Some(ErrorReply::GenerationMismatch {
                generation: generation(2)
            }),
            Some(ErrorReply::Retry {
                retry_after: RetryAfter::new(3).unwrap_or(RetryAfter::SMALLEST)
            }),
            Some(ErrorReply::TooLarge),
        ]
    );
}

#[test]
fn a_refusal_of_a_kind_the_protocol_does_not_have_is_refused() {
    assert_eq!(
        [
            refusal::<ErrorReply>(r#"{"error":"blobExists"}"#),
            refusal::<ErrorReply>(r#"{"error":"deviceRevoked"}"#),
        ]
        .map(|refusal| refusal
            .split(", expected")
            .next()
            .unwrap_or_default()
            .to_owned()),
        [
            "unknown variant `blobExists`",
            "unknown variant `deviceRevoked`"
        ]
    );
}

#[test]
fn a_retry_waits_from_a_second_to_a_day() {
    let retry = |seconds: u64| {
        refusal::<ErrorReply>(&format!(r#"{{"error":"retry","retryAfter":{seconds}}}"#))
            .split(" at line")
            .next()
            .unwrap_or_default()
            .to_owned()
    };

    assert_eq!(
        [retry(0), retry(1), retry(86_400), retry(86_401)],
        [
            "must be an integer from 1 to 86400",
            "",
            "",
            "must be an integer from 1 to 86400"
        ]
    );
}

#[test]
fn a_pull_reply_carries_deletions_by_name() {
    let text = concat!(
        r#"{"records":[],"deletions":["block.00000000-0000-0000-0000-000000000001"],"#,
        r#""cursor":{"generation":1,"seq":4,"floor":0},"moreComing":false}"#
    );

    assert_eq!(
        parse_json::<PullReply>(text).ok(),
        Some(PullReply {
            records: vec![],
            deletions: vec![name("block.00000000-0000-0000-0000-000000000001")],
            cursor: Cursor {
                generation: generation(1),
                seq: Sequence::new(4).unwrap_or_default(),
                floor: Sequence::SMALLEST,
            },
            more_coming: false,
        })
    );
}

#[test]
fn a_save_against_a_tombstone_answers_its_version() {
    let text = r#"{"status":"tombstone","name":"note.a","version":2}"#;
    let result = PushResult::Tombstone {
        name: name("note.a"),
        version: Version::new(2).unwrap_or(Version::SMALLEST),
    };

    assert_eq!(
        (parse_json::<PushResult>(text).ok(), to_json(&result)),
        (Some(result), text.to_owned())
    );
}

#[test]
fn the_socket_says_hello_with_the_token_and_hears_each_frame() {
    let token = SessionToken::new([0; 32]);
    let frames: Vec<Option<ServerFrame>> = [
        r#"{"type":"ready","deviceID":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"}"#,
        r#"{"type":"changesAvailable","cursor":{"generation":1,"seq":9,"floor":2}}"#,
        r#"{"type":"libraryDeleted"}"#,
        r#"{"type":"unauthorized"}"#,
        r#"{"type":"revoked"}"#,
    ]
    .iter()
    .map(|text| parse_json(text).ok())
    .collect();
    let kinds: Vec<&str> = frames
        .iter()
        .map(|frame| match frame {
            Some(ServerFrame::Ready { .. }) => "ready",
            Some(ServerFrame::ChangesAvailable { .. }) => "changesAvailable",
            Some(ServerFrame::LibraryDeleted) => "libraryDeleted",
            Some(ServerFrame::Unauthorized) => "unauthorized",
            None => "refused",
        })
        .collect();

    assert_eq!(
        (to_json(&ClientFrame::Hello { token }), kinds),
        (
            r#"{"type":"hello","token":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}"#.to_owned(),
            vec![
                "ready",
                "changesAvailable",
                "libraryDeleted",
                "unauthorized",
                "refused"
            ]
        )
    );
}

#[test]
fn a_refusal_or_frame_with_no_fields_of_its_own_refuses_an_unknown_field() {
    assert_eq!(
        [
            refusal::<ErrorReply>(r#"{"error":"notFound","message":"x"}"#),
            refusal::<ErrorReply>(r#"{"error":"unauthorized","generation":1}"#),
            refusal::<ServerFrame>(r#"{"type":"libraryDeleted","cursor":null}"#),
        ]
        .map(|refusal| refusal
            .split(" at line")
            .next()
            .unwrap_or_default()
            .to_owned()),
        [
            "unknown field `message`, there are no fields",
            "unknown field `generation`, there are no fields",
            "unknown field `cursor`, there are no fields"
        ]
    );
}
