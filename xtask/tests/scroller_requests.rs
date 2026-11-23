use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn a_scroller_request_or_move_named_outside_the_kit_fails_naming_the_file_and_line() {
    let outcome = small_workspace("scroller_request_in_app")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn tell(requests: &mut Vec<HostRequest>, scroller: Scroller) {\n    \
             requests.push(HostRequest::SetScroller(scroller));\n}\n\
             pub fn moved(kind: &HostEventKind) -> bool {\n    \
             matches!(kind, HostEventKind::ScrollerMoved { .. })\n}\n",
        )
        .check(&["scroller-requests"]);

    assert_eq!(
        outcome.output,
        "scroller-requests | crates/notebook-app/src/lib.rs | rule 11: crates/notebook-app/src/lib.rs:1 \
         names a host's scroller; only the interface kit talks to the host about scrolling\n\
         scroller-requests | crates/notebook-app/src/lib.rs | rule 11: crates/notebook-app/src/lib.rs:2 \
         names a host's scroller; only the interface kit talks to the host about scrolling\n\
         scroller-requests | crates/notebook-app/src/lib.rs | rule 11: crates/notebook-app/src/lib.rs:5 \
         names a host's scroller; only the interface kit talks to the host about scrolling\n\
         scroller-requests: 3 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn scroller_requests_in_kit_crates_and_the_test_only_crate_and_names_in_comments_or_text_pass() {
    let outcome = small_workspace("scroller_request_in_kit")
        .file(
            "crates/drawing/src/lib.rs",
            "pub fn remove(name: ScrollerName) -> HostRequest {\n    HostRequest::RemoveScroller(name)\n}\n",
        )
        .file(
            "crates/notebook-test-support/src/lib.rs",
            "pub fn told(request: &HostRequest) -> bool {\n    \
             matches!(request, HostRequest::SetScroller(_))\n}\n",
        )
        .file(
            "crates/notebook-app/src/lib.rs",
            "/// Scrolls through the kit, never a `SetScroller` of its own.\n\
             pub const STEP: &str = \"move scroller notebook\";\n\
             pub fn named(name: ScrollerName, moved: ScrollerMove) -> (ScrollerName, ScrollerMove) {\n    \
             (name, moved)\n}\n",
        )
        .check(&["scroller-requests"]);

    assert_eq!(outcome.output, "scroller-requests: ok\n");
    assert!(outcome.succeeded);
}
