use text_layout::Fonts;

#[test]
fn the_bundled_fonts_have_a_fixed_layout_fingerprint() {
    assert_eq!(
        Fonts::bundled().layout_fingerprint(),
        [230, 126, 113, 2, 34, 163, 82, 49]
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
