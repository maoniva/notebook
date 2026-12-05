use sync_protocol::{
    AdmissionCounter, AdmissionCounterReply, AdmissionRequest, ChallengeRequest, ClaimRequest,
    DeviceRegistration, ErrorReply, Generation, LibraryReply, PrepareReply, RefusalMessage,
    ServerFailure, SessionRequest, SignedIn, auth_message,
};

use crate::contract::run::{Run, at, claim, device, ok, proof, registration, scenario_library};
use crate::contract::scenario;

const SEVEN_DAYS_MS: u64 = 604_800_000;

const fn refused(error: ErrorReply) -> ServerFailure {
    ServerFailure::Refused(error)
}

fn counter(value: u64) -> AdmissionCounterReply {
    AdmissionCounterReply {
        counter: AdmissionCounter::new(value).unwrap_or(AdmissionCounter::LARGEST),
    }
}

fn prepared_device(run: &mut Run<'_>, signed: SignedIn) -> Option<PrepareReply> {
    run.server.prepare(signed).ok()
}

fn signed_in_device(run: &mut Run<'_>, number: u8) -> Option<PrepareReply> {
    let signed = run.sign_in(&device(number)).ok()?;
    prepared_device(run, signed)
}

fn prepare_reply(run: &Run<'_>, number: u8) -> PrepareReply {
    PrepareReply {
        library: run.library,
        generation: Generation::SMALLEST,
        device_id: device(number).device_id(),
    }
}

scenario!(
    "01: prepare names the library, its generation and the device, the same each time.",
    fn scenario_01_prepare_names_the_library_its_generation_and_the_device(run, 1) {
        let first = prepared_device(run, run.founder);
        let second = prepared_device(run, run.founder);
        let expected = Some(prepare_reply(run, 1));
        assert_eq!((first, second), (expected, expected));
    }
);

scenario!(
    "02: a device the library does not know is `notLinked` when it signs in, and is admitted by its proof.",
    fn scenario_02_an_unknown_device_is_not_linked_and_is_admitted_by_its_proof(run, 2) {
        let unknown = run.sign_in(&device(2)).map(|_| ());
        let before = run.admission_counter();
        let admitted = run.admit_with(&device(2), before);
        let signed = signed_in_device(run, 2);
        assert_eq!(
            (unknown, before, admitted, signed),
            (Err(refused(ErrorReply::NotLinked)), 0, Ok(counter(1)), Some(prepare_reply(run, 2)))
        );
    }
);

scenario!(
    "29: two devices admitted at once both get in: the second's proof is refused, and after reading the moved counter it is admitted by the next.",
    fn scenario_29_two_admissions_at_once_both_succeed_one_after_reading_the_counter_again(run, 29) {
        let read_by_second = run.admission_counter();
        let read_by_third = run.admission_counter();
        let second = run.admit_with(&device(2), read_by_second);
        let third_first_try = run.admit_with(&device(3), read_by_third);
        let read_again = run.admission_counter();
        let third = run.admit_with(&device(3), read_again);
        let signed = (signed_in_device(run, 2), signed_in_device(run, 3));
        assert_eq!(
            (read_by_second, read_by_third, second, third_first_try, read_again, third, signed),
            (
                0,
                0,
                Ok(counter(1)),
                Err(refused(ErrorReply::NotFound)),
                1,
                Ok(counter(2)),
                (Some(prepare_reply(run, 2)), Some(prepare_reply(run, 3)))
            )
        );
    }
);

scenario!(
    "30: a claim retried by a device the library has admitted, the one that made it or one admitted by its proof, answers the same, and the claim of a device it has not admitted is `libraryExists`.",
    fn scenario_30_a_claim_retried_by_an_admitted_device_answers_the_same_and_another_device_is_refused(run, 30) {
        let library = run.library;
        run.admit(&device(2));
        let by_founder = claim(run.server, library, &device(1));
        let by_admitted = claim(run.server, library, &device(2));
        let other = claim(run.server, library, &device(3));
        let same = Ok(LibraryReply { library, generation: Generation::SMALLEST });
        assert_eq!(
            (by_founder, by_admitted, other),
            (same.clone(), same, Err(refused(ErrorReply::LibraryExists)))
        );
    }
);

scenario!(
    "31: a challenge is used once and only by the device it was issued to.",
    fn scenario_31_a_challenge_is_used_once_and_bound_to_its_device(run, 31) {
        let library = run.library;
        run.admit(&device(2));
        let founder = device(1);
        let issued = ok(
            run.server.challenge(library, &ChallengeRequest { device_id: founder.device_id() }),
            "the challenge",
        );
        let message = auth_message(library, &issued.nonce);
        let by_other = run.server.session(
            library,
            &SessionRequest {
                device_id: device(2).device_id(),
                nonce: issued.nonce,
                signature: device(2).sign(&message),
            },
        );
        let own_request = SessionRequest {
            device_id: founder.device_id(),
            nonce: issued.nonce,
            signature: founder.sign(&message),
        };
        let after_other = run.server.session(library, &own_request);
        let fresh = ok(
            run.server.challenge(library, &ChallengeRequest { device_id: founder.device_id() }),
            "the second challenge",
        );
        let fresh_request = SessionRequest {
            device_id: founder.device_id(),
            nonce: fresh.nonce,
            signature: founder.sign(&auth_message(library, &fresh.nonce)),
        };
        let first_use = run.server.session(library, &fresh_request).map(|_| ());
        let second_use = run.server.session(library, &fresh_request).map(|_| ());
        let unauthorized = Err(refused(ErrorReply::Unauthorized));
        assert_eq!(
            (by_other.map(|_| ()), after_other.map(|_| ()), first_use, second_use),
            (unauthorized.clone(), unauthorized.clone(), Ok(()), unauthorized)
        );
    }
);

fn mismatched_registration(run: &Run<'_>) -> DeviceRegistration {
    DeviceRegistration {
        device_id: device(4).device_id(),
        ..registration(run.library, &device(5))
    }
}

scenario!(
    "32: a signature over another library's message is `unauthorized`, and a device whose id is not the hash of its key is refused at the claim and at admission.",
    fn scenario_32_a_signature_over_another_library_and_a_device_id_that_is_not_the_hash_are_refused(run, 32) {
        let library = run.library;
        let founder = device(1);
        let issued = ok(
            run.server.challenge(library, &ChallengeRequest { device_id: founder.device_id() }),
            "the challenge",
        );
        let elsewhere = auth_message(scenario_library(232), &issued.nonce);
        let signed_elsewhere = run.server.session(
            library,
            &SessionRequest {
                device_id: founder.device_id(),
                nonce: issued.nonce,
                signature: founder.sign(&elsewhere),
            },
        );
        let other_library = scenario_library(132);
        let claimed = run.server.claim(
            other_library,
            &ClaimRequest {
                device: mismatched_registration(run),
                verifier: proof(other_library, 0).verifier(),
            },
        );
        let admitted = run.server.admit(
            library,
            &AdmissionRequest {
                device: mismatched_registration(run),
                proof: proof(library, 0),
                next_verifier: proof(library, 1).verifier(),
            },
        );
        let not_the_hash = ErrorReply::BadRequest {
            message: RefusalMessage::parse("deviceID is not the SHA-256 of signPub")
                .unwrap_or_else(|| panic!("the message")),
        };
        assert_eq!(
            (signed_elsewhere.map(|_| ()), claimed.map(|_| ()), admitted.map(|_| ()), run.admission_counter()),
            (
                Err(refused(ErrorReply::Unauthorized)),
                Err(refused(not_the_hash.clone())),
                Err(refused(not_the_hash)),
                0
            )
        );
    }
);

scenario!(
    "33: a challenge is good until the millisecond 60 seconds after it was issued, and a session until the millisecond 7 days after it opened.",
    fn scenario_33_a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond(run, 33) {
        let library = run.library;
        let founder = device(1);
        let request = ChallengeRequest { device_id: founder.device_id() };
        let late = ok(run.server.challenge(library, &request), "the first challenge");
        run.set_clock(60_000);
        let too_late = run.server.session(
            library,
            &SessionRequest {
                device_id: founder.device_id(),
                nonce: late.nonce,
                signature: founder.sign(&auth_message(library, &late.nonce)),
            },
        );
        let in_time = ok(run.server.challenge(library, &request), "the second challenge");
        run.set_clock(119_999);
        let session = ok(
            run.server.session(
                library,
                &SessionRequest {
                    device_id: founder.device_id(),
                    nonce: in_time.nonce,
                    signature: founder.sign(&auth_message(library, &in_time.nonce)),
                },
            ),
            "the session",
        );
        let signed = SignedIn { library, token: session.token };
        run.set_clock(119_999 + SEVEN_DAYS_MS - 1);
        let last_moment = prepared_device(run, signed);
        run.set_clock(119_999 + SEVEN_DAYS_MS);
        let expired = run.server.prepare(signed).map(|_| ());
        assert_eq!(
            (
                late.expires_at,
                too_late.map(|_| ()),
                in_time.expires_at,
                session.expires_at,
                last_moment,
                expired
            ),
            (
                at(60_000),
                Err(refused(ErrorReply::Unauthorized)),
                at(120_000),
                at(119_999 + SEVEN_DAYS_MS),
                Some(prepare_reply(run, 1)),
                Err(refused(ErrorReply::Unauthorized))
            )
        );
    }
);

scenario!(
    "34: a proof other than the one the counter names is `notFound`, admits nobody and leaves the counter where it was.",
    fn scenario_34_a_wrong_proof_leaves_the_counter(run, 34) {
        let wrong = run.admit_with(&device(2), 1);
        let after_wrong = run.admission_counter();
        let refused_sign_in = run.sign_in(&device(2)).map(|_| ());
        let right = run.admit_with(&device(2), 0);
        assert_eq!(
            (wrong, after_wrong, refused_sign_in, right),
            (
                Err(refused(ErrorReply::NotFound)),
                0,
                Err(refused(ErrorReply::NotLinked)),
                Ok(counter(1))
            )
        );
    }
);

scenario!(
    "37: a device keeps its eight newest challenges: of nine asked for a millisecond apart, the first no longer opens a session, and the second and the ninth do.",
    fn scenario_37_a_device_keeps_its_eight_newest_challenges(run, 37) {
        let library = run.library;
        let founder = device(1);
        let nonces: Vec<_> = (1..=9)
            .map(|millisecond| {
                run.set_clock(millisecond);
                ok(
                    run.server.challenge(library, &ChallengeRequest { device_id: founder.device_id() }),
                    "the challenge",
                )
                .nonce
            })
            .collect();
        let mut session = |nonce| {
            let request = SessionRequest {
                device_id: founder.device_id(),
                nonce,
                signature: founder.sign(&auth_message(library, &nonce)),
            };
            run.server.session(library, &request).map(|_| ())
        };
        let first = session(nonces[0]);
        let second = session(nonces[1]);
        let ninth = session(nonces[8]);
        assert_eq!((first, second, ninth), (Err(refused(ErrorReply::Unauthorized)), Ok(()), Ok(())));
    }
);
