use sync_protocol::{
    AdmissionRequest, ChallengeNonce, ChallengeRequest, ErrorReply, FetchRequest, Generation,
    LIBRARY_DELETED_CLOSE_CODE, OkReply, PullRequest, PushRequest, ServerFailure, ServerFrame,
    SessionRequest, SessionSignature, SessionToken, SignedIn, SocketEvent, UNAUTHORIZED_CLOSE_CODE,
    Yes,
};

use crate::contract::run::{
    FIRST_CURSOR, block, claim, cursor, device, ok, proof, record, registration,
};
use crate::contract::scenario;

const SEVEN_DAYS_MS: u64 = 604_800_000;

fn refused_socket() -> Vec<SocketEvent> {
    vec![
        SocketEvent::Frame(ServerFrame::Unauthorized),
        SocketEvent::Closed {
            code: Some(UNAUTHORIZED_CLOSE_CODE),
        },
    ]
}

scenario!(
    "20: once a library is deleted, its sockets are told and closed, and every route of it answers `notFound`.",
    fn scenario_20_a_deleted_library_answers_not_found_on_every_route_and_its_socket_closes(run, 20) {
        let library = run.library;
        let founder = run.founder;
        let socket = run.socket(founder);
        let greeted = run.events(socket, 1);
        run.save(record(&block(1), "alpha", None));
        let deleted = run.server.delete_library(founder);
        let told = run.events(socket, 2);
        let push_request = ok(
            PushRequest::new(Generation::SMALLEST, vec![record(&block(2), "beta", None)], Vec::new()),
            "the push",
        );
        let fetch_request = ok(FetchRequest::new(Generation::SMALLEST, vec![block(1)]), "the fetch");
        let admission = AdmissionRequest {
            device: registration(library, &device(2)),
            proof: proof(library, 0),
            next_verifier: proof(library, 1).verifier(),
        };
        let session = SessionRequest {
            device_id: device(1).device_id(),
            nonce: ChallengeNonce::new([0; 32]),
            signature: SessionSignature::new([0; 64]),
        };
        let every_route = [
            claim(run.server, library, &device(1)).map(|_| ()),
            run.server.admission_counter(library).map(|_| ()),
            run.server.admit(library, &admission).map(|_| ()),
            run.server
                .challenge(library, &ChallengeRequest { device_id: device(1).device_id() })
                .map(|_| ()),
            run.server.session(library, &session).map(|_| ()),
            run.server.prepare(founder).map(|_| ()),
            run.server.pull(founder, &PullRequest { cursor: FIRST_CURSOR }).map(|_| ()),
            run.server.fetch_records(founder, &fetch_request).map(|_| ()),
            run.server.push(founder, &push_request).map(|_| ()),
            run.server.delete_library(founder).map(|_| ()),
            run.server.open_socket(founder).map(|_| ()),
        ];
        assert_eq!(
            (greeted, deleted, told, every_route.to_vec()),
            (
                vec![SocketEvent::Frame(ServerFrame::Ready { device_id: device(1).device_id() })],
                Ok(OkReply { ok: Yes }),
                vec![
                    SocketEvent::Frame(ServerFrame::LibraryDeleted),
                    SocketEvent::Closed { code: Some(LIBRARY_DELETED_CLOSE_CODE) }
                ],
                vec![Err(ServerFailure::Refused(ErrorReply::NotFound)); 11]
            )
        );
    }
);

scenario!(
    "21: a push tells the sockets of the library's other devices that changes are available, up to its cursor, and not the socket of the device that pushed.",
    fn scenario_21_a_push_by_another_device_sends_changes_available(run, 21) {
        let other = run.admit(&device(2));
        let founder = run.founder;
        let founder_socket = run.socket(founder);
        let other_socket = run.socket(other);
        let greeted = (run.events(founder_socket, 1), run.events(other_socket, 1));
        ok(run.push_as(other, vec![record(&block(1), "alpha", None)], Vec::new()), "the push");
        let after_other = (run.events(founder_socket, 1), run.quiet(other_socket));
        run.save(record(&block(2), "beta", None));
        let after_founder = (run.quiet(founder_socket), run.events(other_socket, 1));
        let ready = |number| vec![SocketEvent::Frame(ServerFrame::Ready { device_id: device(number).device_id() })];
        let changes = |seq| vec![SocketEvent::Frame(ServerFrame::ChangesAvailable { cursor: cursor(seq, 0) })];
        assert_eq!(
            (greeted, after_other, after_founder),
            ((ready(1), ready(2)), (changes(1), Vec::new()), (Vec::new(), changes(2)))
        );
    }
);

scenario!(
    "38: a socket opened with a token that is no session is told `unauthorized` and closed.",
    fn scenario_38_a_socket_with_a_token_that_is_no_session_is_refused(run, 38) {
        let stranger = SignedIn { library: run.library, token: SessionToken::new([0; 32]) };
        let socket = run.socket(stranger);
        assert_eq!(run.events(socket, 2), refused_socket());
    }
);

scenario!(
    "39: once a ready socket's session has expired, the next push by another device closes it with `unauthorized` in place of `changesAvailable`.",
    fn scenario_39_a_ready_socket_whose_session_expired_is_refused_at_the_next_push(run, 39) {
        let founder = run.founder;
        let founder_socket = run.socket(founder);
        let greeted = run.events(founder_socket, 1);
        run.admit(&device(2));
        run.set_clock(SEVEN_DAYS_MS);
        let other = ok(run.sign_in(&device(2)), "signing in again");
        ok(run.push_as(other, vec![record(&block(1), "alpha", None)], Vec::new()), "the push");
        let after_push = run.events(founder_socket, 2);
        assert_eq!(
            (greeted, after_push),
            (
                vec![SocketEvent::Frame(ServerFrame::Ready { device_id: device(1).device_id() })],
                refused_socket()
            )
        );
    }
);
