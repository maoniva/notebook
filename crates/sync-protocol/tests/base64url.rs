use sync_protocol::{decode_base64url, encode_base64url};

const SAMPLES: [(&[u8], &str); 5] = [
    (&[], ""),
    (&[0], "AA"),
    (&[0, 1], "AAE"),
    (&[0, 1, 2], "AAEC"),
    (&[251, 255, 191], "-_-_"),
];

#[test]
fn bytes_encode_to_unpadded_base64url() {
    let encoded: Vec<String> = SAMPLES
        .iter()
        .map(|(bytes, _)| encode_base64url(bytes))
        .collect();

    assert_eq!(encoded, ["", "AA", "AAE", "AAEC", "-_-_"]);
}

#[test]
fn base64url_decodes_back_to_the_same_bytes() {
    let decoded: Vec<Option<Vec<u8>>> = SAMPLES
        .iter()
        .map(|(_, text)| decode_base64url(text))
        .collect();

    assert_eq!(
        decoded,
        [
            Some(vec![]),
            Some(vec![0]),
            Some(vec![0, 1]),
            Some(vec![0, 1, 2]),
            Some(vec![251, 255, 191])
        ]
    );
}

#[test]
fn long_inputs_survive_a_round_trip() {
    let bytes: Vec<u8> = (0..100_003_u32)
        .map(|index| u8::try_from(index * 7 % 256).unwrap_or(0))
        .collect();

    assert_eq!(decode_base64url(&encode_base64url(&bytes)), Some(bytes));
}

#[test]
fn padding_other_alphabets_impossible_lengths_and_non_canonical_tails_are_refused() {
    let decoded: Vec<Option<Vec<u8>>> = ["AA==", "AA+/", "A", "AB", "AAF", "AAÉC"]
        .iter()
        .map(|text| decode_base64url(text))
        .collect();

    assert_eq!(decoded, [None, None, None, None, None, None]);
}
