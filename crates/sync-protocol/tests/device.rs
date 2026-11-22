use sync_protocol::{
    CHALLENGE_LIFETIME, ChallengeNonce, DeviceKey, DeviceRegistration, RegistrationProblem,
    SESSION_LIFETIME, SealingRoot, SessionSignature, SignPub, Timestamp, auth_message,
};

use crate::{counting_from, from_hex, hex, vector_key, vector_library};

const SCALAR: &str = "c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721";

const WEB_CRYPTO_SIGNATURE: &str = concat!(
    "50ec60bd8bf6e948b7a9d86f2275499183b21718da1c37ee4fe870b238f8e0e2",
    "037a5fc12d04004ee71a6c066c47e1540b6da0674c65d499d3513e86ddee019d",
);

fn vector_device() -> Option<DeviceKey> {
    DeviceKey::from_scalar(from_hex(SCALAR).try_into().ok()?)
}

fn vector_message() -> Vec<u8> {
    auth_message(vector_library(), &ChallengeNonce::new(counting_from(0)))
}

fn signature(text: &str) -> SessionSignature {
    SessionSignature::new(from_hex(text).try_into().unwrap_or([0; 64]))
}

#[test]
fn the_device_key_gives_the_vectors_spki_and_device_id() {
    let device = vector_device();

    assert_eq!(
        device.map(|device| (hex(device.sign_pub().bytes()), device.device_id().to_text())),
        Some((
            concat!(
                "3059301306072a8648ce3d020106082a8648ce3d030107034200",
                "0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6",
                "7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299",
            )
            .to_owned(),
            "Wnp4zKSg9CDZvGK7Zpw8J1njn3I9OuENy-DwgVoH7NQ".to_owned(),
        ))
    );
}

#[test]
fn a_scalar_outside_the_curve_order_makes_no_device_key() {
    assert!(
        DeviceKey::from_scalar([0; 32]).is_none() && DeviceKey::from_scalar([0xff; 32]).is_none()
    );
}

#[test]
fn the_label_is_the_empty_name_sealed_under_the_device_subkey() {
    let subkey = SealingRoot::derive(&vector_key(), vector_library()).device_subkey();
    let label = vector_device().map(|device| hex(device.label(&subkey, [7; 12]).bytes()));

    assert_eq!(
        label.as_deref(),
        Some("01070707070707070707070707b8eebfc12942157e2d84001a6f2f62f8")
    );
}

#[test]
fn the_signed_message_is_the_context_the_library_id_and_the_nonce() {
    assert_eq!(
        hex(&vector_message()),
        concat!(
            "6e6f7465626f6f6b2f617574682f7631",
            "41414543417751464267634943516f4c4441304f4477",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
    );
}

#[test]
fn a_web_crypto_signature_and_one_the_device_makes_both_verify() {
    let Some(device) = vector_device() else {
        panic!("the vector's scalar makes a key")
    };
    let Some(public_key) = device.sign_pub().public_key() else {
        panic!("the device's key is on the curve")
    };

    assert_eq!(
        [
            public_key.verifies(&vector_message(), &signature(WEB_CRYPTO_SIGNATURE)),
            public_key.verifies(&vector_message(), &device.sign(&vector_message())),
        ],
        [true, true]
    );
}

#[test]
fn a_signature_over_another_librarys_message_is_refused() {
    let Some(device) = vector_device() else {
        panic!("the vector's scalar makes a key")
    };
    let Some(public_key) = device.sign_pub().public_key() else {
        panic!("the device's key is on the curve")
    };
    let other_library = auth_message(
        sync_protocol::LibraryId::new(counting_from(0x20)),
        &ChallengeNonce::new(counting_from(0)),
    );

    assert!(!public_key.verifies(&vector_message(), &device.sign(&other_library)));
}

#[test]
fn a_registration_must_carry_a_p256_key_whose_hash_is_the_device_id() {
    let Some(device) = vector_device() else {
        panic!("the vector's scalar makes a key")
    };
    let Some(other) = DeviceKey::from_scalar(counting_from(1)) else {
        panic!("a small scalar makes a key")
    };
    let subkey = SealingRoot::derive(&vector_key(), vector_library()).device_subkey();
    let registration = |sign_pub| DeviceRegistration {
        device_id: device.device_id(),
        label: device.label(&subkey, [7; 12]),
        sign_pub,
    };

    assert_eq!(
        [
            registration(device.sign_pub()).problem(),
            registration(other.sign_pub()).problem(),
            registration(SignPub::new([0; 91])).problem(),
        ],
        [
            None,
            Some(RegistrationProblem::DeviceIdIsNotTheHash),
            Some(RegistrationProblem::NotP256)
        ]
    );
}

#[test]
fn a_challenge_lives_60_seconds_and_a_session_7_days_to_the_millisecond() {
    let issued = Timestamp::new(1_800_000_000_000).unwrap_or_default();
    let at =
        |milliseconds: u64| Timestamp::new(1_800_000_000_000 + milliseconds).unwrap_or_default();
    let challenge = CHALLENGE_LIFETIME.expiry(issued);
    let session = SESSION_LIFETIME.expiry(issued);

    assert_eq!(
        [
            challenge.has_passed(at(59_999)),
            challenge.has_passed(at(60_000)),
            session.has_passed(at(604_799_999)),
            session.has_passed(at(604_800_000)),
        ],
        [false, true, false, true]
    );
}
