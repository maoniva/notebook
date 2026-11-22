use sync_protocol::{
    AdmissionCounter, AdmissionProof, AdmissionRequest, ClaimRequest, DeviceKey,
    DeviceRegistration, OkReply, SealingRoot, parse_json, to_json,
};

use crate::{from_hex, vector_key, vector_library};

const DEVICE: &str = concat!(
    r#"{"deviceID":"Wnp4zKSg9CDZvGK7Zpw8J1njn3I9OuENy-DwgVoH7NQ","label":"AQcHBwcHBwcHBwcHB7juv8EpQhV-LYQAGm8vYvg","#,
    r#""signPub":"MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEYP7UuiVanTHJYet0xjVtaMBJuJI7Yfps5mliLmDyn7Z5A_4QCLi8maQa6elWKLxk8vGyDC1-n1F3o8KU1EYimQ"}"#
);

fn vector_registration() -> DeviceRegistration {
    let scalar = from_hex("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
    let device = scalar
        .try_into()
        .ok()
        .and_then(DeviceKey::from_scalar)
        .unwrap_or_else(|| panic!("the vector's key"));
    let subkey = SealingRoot::derive(&vector_key(), vector_library()).device_subkey();
    DeviceRegistration {
        device_id: device.device_id(),
        label: device.label(&subkey, [7; 12]),
        sign_pub: device.sign_pub(),
    }
}

fn proof(counter: u64) -> AdmissionProof {
    AdmissionProof::derive(
        &vector_key(),
        vector_library(),
        AdmissionCounter::new(counter).unwrap_or_default(),
    )
}

#[test]
fn a_claim_carries_the_device_and_the_verifier_of_the_first_proof() {
    let claim = ClaimRequest {
        device: vector_registration(),
        verifier: proof(0).verifier(),
    };
    let text = format!(
        r#"{{"device":{DEVICE},"verifier":"aS0InhhP_b0dylgEfXp1sulo7smCHkz0zEGu1ET1uw4"}}"#
    );

    assert_eq!(
        (to_json(&claim), parse_json::<ClaimRequest>(&text).ok()),
        (text.clone(), Some(claim))
    );
}

#[test]
fn an_admission_carries_the_proof_and_the_verifier_of_the_next() {
    let admission = AdmissionRequest {
        device: vector_registration(),
        proof: proof(0),
        next_verifier: proof(1).verifier(),
    };
    let text = format!(
        r#"{{"device":{DEVICE},"proof":"B4J1ahlKmwWP5mTQhKPY1CNbo9UtVccorXhHG3PU8jY","nextVerifier":"0_0hEm4QQVJ079_xp7FT7T7zu5DtKY2cBzVvyVMUtzc"}}"#
    );

    assert_eq!(
        (
            to_json(&admission),
            parse_json::<AdmissionRequest>(&text).ok()
        ),
        (text.clone(), Some(admission))
    );
}

#[test]
fn a_plain_yes_is_only_true() {
    assert_eq!(
        [
            parse_json::<OkReply>(r#"{"ok":true}"#).is_ok(),
            parse_json::<OkReply>(r#"{"ok":false}"#).is_ok()
        ],
        [true, false]
    );
}
