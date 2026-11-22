use sync_protocol::{LibraryId, SealingRoot};

use crate::{counting_from, hex, vector_key, vector_library};

#[test]
fn the_sealing_root_is_bound_to_the_library_id_as_well_as_the_key() {
    let first = SealingRoot::derive(&vector_key(), vector_library());
    let same_key = SealingRoot::derive(&vector_key(), LibraryId::new(counting_from(0x20)));

    assert_eq!(
        [hex(first.bytes()), hex(same_key.bytes())],
        [
            "f5db0e37c59f5065949de6a54352153ce774aa52c886699ca076e73e6e686e07",
            "48f73b76d892c7bb2f55339be70d3b69e20381256d917ab31ad6f41c56bc345e",
        ]
    );
}

#[test]
fn the_payload_and_device_subkeys_match_the_vectors() {
    let root = SealingRoot::derive(&vector_key(), vector_library());

    assert_eq!(
        [
            hex(root.payload_subkey().bytes()),
            hex(root.device_subkey().bytes())
        ],
        [
            "c424686a75604d5fa4f50e50c19759589d3ac5ac8e7ee20511f86475c1c351e7",
            "739dda5340ee2e6116069117df01e31a3225a65976fd2e7bfb34968e75feeab9",
        ]
    );
}

#[test]
fn a_library_id_is_written_as_22_characters_of_base64url() {
    assert_eq!(
        (
            vector_library().to_text(),
            LibraryId::parse("AAECAwQFBgcICQoLDA0ODw"),
            LibraryId::parse("AAECAwQFBgcICQoLDA0ODx")
        ),
        (
            "AAECAwQFBgcICQoLDA0ODw".to_owned(),
            Some(vector_library()),
            None
        )
    );
}
