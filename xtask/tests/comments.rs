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
         comment; the only comments are /// docs on public items and // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:3 is a \
         comment; the only comments are /// docs on public items and // SAFETY: notes\n\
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
         /// doc on an item that is not public; the only comments are /// docs on public items and \
         // SAFETY: notes\n\
         comments | crates/notebook-view/src/lib.rs | rule 10: crates/notebook-view/src/lib.rs:6 is a \
         /// doc on an item that is not public; the only comments are /// docs on public items and \
         // SAFETY: notes\n\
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
