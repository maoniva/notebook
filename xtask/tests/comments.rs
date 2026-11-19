use crate::fixture::{ALLOW_HINT, small_workspace};

const KEPT_COMMENTS: &str = r#"//! The geometry of a notebook view.

/// A note's height in pixels.
pub struct NoteHeight {
    /// The height.
    pub pixels: u32,
    hidden: u32,
}

/// What a note view shows.
pub enum NoteViewPart {
    /// The text.
    Text,
    /// A gap.
    Gap { /// Its height.
        pixels: u32 },
}

/// Something with a height.
pub trait Measured {
    /// The height.
    fn height(&self) -> u32;
}

impl NoteHeight {
    /// Makes a height.
    pub fn new() -> Self {
        let text = "// not a comment /* nor this */";
        // SAFETY: the pointer comes from a live reference,
        // which outlives this block.
        unsafe { std::ptr::read(&text) };
        Self { pixels: 0, hidden: 0 }
    }
}
"#;

#[test]
fn docs_on_public_items_and_safety_notes_pass() {
    let outcome = small_workspace("comments_kept")
        .file("crates/notebook-view/src/lib.rs", KEPT_COMMENTS)
        .check(&["comments"]);

    assert_eq!(outcome.output, "comments: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_plain_comment_and_a_block_comment_fail_naming_the_file_and_line() {
    let outcome = small_workspace("comments_plain")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn height() -> u32 {\n    // the height\n    /* in pixels */ 0\n}\n",
        )
        .check(&["comments"]);

    assert_eq!(
        outcome.output,
        "comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:2 is a \
         comment; the only comments are /// docs on public items, //! docs at the top of a crate's root file and \
         // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:3 is a \
         comment; the only comments are /// docs on public items, //! docs at the top of a crate's root file and \
         // SAFETY: notes\n\
         comments: 2 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_doc_on_an_item_that_is_not_public_fails() {
    let outcome = small_workspace("comments_private_doc")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub struct NoteHeight {\n    /// Hidden.\n    pixels: u32,\n}\n\n/// Private.\nfn height() {}\n",
        )
        .check(&["comments"]);

    assert_eq!(
        outcome.output,
        "comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:2 is a \
         /// doc on an item that is not public; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:6 is a \
         /// doc on an item that is not public; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments: 2 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_comment_after_a_gap_below_a_safety_note_fails() {
    let outcome = small_workspace("comments_after_safety")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn read(value: &u32) -> u32 {\n    // SAFETY: the reference is live.\n\n    // and more\n    unsafe { std::ptr::read(value) }\n}\n",
        )
        .check(&["comments"]);

    assert!(outcome.output.starts_with(
        "comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:4 is a \
         comment;"
    ));
    assert!(outcome.output.contains("comments: 1 failure\n"));
}

#[test]
fn a_crate_doc_at_the_top_of_each_kind_of_crate_root_passes() {
    let outcome = small_workspace("comments_crate_docs")
        .file(
            "crates/notebook-view/src/lib.rs",
            "//! The notebook view.\n//!\n//! More.\n\npub fn height() {}\n",
        )
        .file(
            "crates/notebook-view/tests/main.rs",
            "//! Tests.\n\nmod scrolling;\n",
        )
        .file("crates/notebook-view/tests/scrolling.rs", "")
        .file(
            "crates/notebook-desktop/src/main.rs",
            "//! The program.\n\nfn main() {}\n",
        )
        .file(
            "crates/notebook-test-support/src/bin/generate_library.rs",
            "//! A tool.\n\nfn main() {}\n",
        )
        .file(
            "crates/notebook-test-support/build.rs",
            "//! A build script.\n\nfn main() {}\n",
        )
        .check(&["comments"]);

    assert_eq!(outcome.output, "comments: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_doc_anywhere_but_the_top_of_a_crate_root_fails() {
    let outcome = small_workspace("comments_misplaced_crate_docs")
        .file(
            "crates/notebook-view/src/lib.rs",
            "mod height;\n\npub mod placing {\n    //! Placing.\n}\n",
        )
        .file("crates/notebook-view/src/height.rs", "//! Heights.\n")
        .file("crates/notebook-view/tests/support.rs", "//! Support.\n")
        .check(&["comments"]);

    assert_eq!(
        outcome.output,
        "comments | crates/notebook-view/src/height.rs | rule 10: crates/notebook-view/src/height.rs:1 is a \
         //! doc that is not at the top of a crate's root file; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:4 is a \
         //! doc that is not at the top of a crate's root file; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments | crates/notebook-view/tests/support.rs | rule 10: crates/notebook-view/tests/support.rs:1 is a \
         //! doc that is not at the top of a crate's root file; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments: 3 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_doc_on_an_item_public_only_within_its_crate_fails() {
    let outcome = small_workspace("comments_crate_public_doc")
        .file(
            "crates/notebook-view/src/lib.rs",
            "/// Within the crate.\npub(crate) fn height() {}\n\nmod placing {\n    /// Within the parent.\n    pub(super) fn place() {}\n}\n",
        )
        .check(&["comments"]);

    assert_eq!(
        outcome.output,
        "comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:1 is a \
         /// doc on an item that is not public; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:5 is a \
         /// doc on an item that is not public; the only comments are /// docs on public items, \
         //! docs at the top of a crate's root file and // SAFETY: notes\n\
         comments: 2 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
}
