use sync_protocol::{AdmissionCounter, AdmissionProof, LibraryKey};

use crate::{counting_from, hex, vector_key, vector_library};

fn proof(counter: u64) -> AdmissionProof {
    AdmissionProof::derive(
        &vector_key(),
        vector_library(),
        AdmissionCounter::new(counter).unwrap_or_default(),
    )
}

#[test]
fn the_first_two_proofs_and_their_verifiers_match_the_vectors() {
    assert_eq!(
        [
            hex(proof(0).bytes()),
            hex(proof(0).verifier().bytes()),
            hex(proof(1).bytes()),
            hex(proof(1).verifier().bytes())
        ],
        [
            "0782756a194a9b058fe664d084a3d8d4235ba3d52d55c728ad78471b73d4f236",
            "692d089e184ffdbd1dca58047d7a75b2e968eec9821e4cf4cc41aed444f5bb0e",
            "aaaad4a4e568b165b86f31b25f855ac636988b27e527f48c562e856ce584aeb4",
            "d3fd21126e10415274efdff1a7b153ed3ef3bb90ed298d9c07356fc95314b737",
        ]
    );
}

#[test]
fn a_proof_admits_against_its_verifier_and_a_used_one_does_not_admit_against_the_next() {
    let claimed = proof(0).verifier();
    let next = proof(1).verifier();

    assert_eq!(
        [
            claimed.admits(&proof(0)),
            next.admits(&proof(0)),
            next.admits(&proof(1))
        ],
        [true, false, true]
    );
}

#[test]
fn a_proof_from_another_key_is_refused() {
    let wrong = AdmissionProof::derive(
        &LibraryKey::new(counting_from(0x30)),
        vector_library(),
        AdmissionCounter::default(),
    );

    assert!(!proof(0).verifier().admits(&wrong));
}

#[test]
fn a_counter_past_four_bytes_has_no_proof() {
    assert_eq!(
        [
            AdmissionCounter::new(4_294_967_295).map(AdmissionCounter::get),
            AdmissionCounter::new(4_294_967_296).map(AdmissionCounter::get)
        ],
        [Some(4_294_967_295), None]
    );
}
