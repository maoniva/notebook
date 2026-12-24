use text_layout::Fonts;

#[test]
fn the_bundled_fonts_have_a_fixed_layout_fingerprint() {
    assert_eq!(
        Fonts::bundled().layout_fingerprint(),
        [152, 186, 214, 65, 65, 228, 69, 245]
    );
}

#[test]
fn the_layout_fingerprint_names_the_layout_library_in_the_lock_file() {
    let lock_file =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).unwrap();
    let parley_version = lock_file
        .split("[[package]]")
        .find(|package| package.contains("\nname = \"parley\"\n"))
        .and_then(|package| {
            package
                .lines()
                .find_map(|line| line.strip_prefix("version = "))
        })
        .unwrap();
    assert_eq!(
        parley_version, "\"0.13.0\"",
        "parley changed version: change `LAYOUT_LIBRARY` in crates/text-layout/src/fingerprint.rs to match, \
         which changes the layout fingerprint, then update this test and the fingerprint test"
    );
}

#[test]
fn a_value_mixed_into_a_fingerprint_changes_it_by_the_value_and_its_place() {
    let fingerprint = *b"measured";
    let mixed =
        [[1, 2], [2, 1], [1, 3]].map(|values| text_layout::fingerprint_with(fingerprint, &values));

    assert_ne!(mixed[0], fingerprint);
    assert_ne!(mixed[0], mixed[1]);
    assert_ne!(mixed[0], mixed[2]);
    assert_eq!(text_layout::fingerprint_with(fingerprint, &[]), fingerprint);
}
