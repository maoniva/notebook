use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

const NOT_CHECKED: &str = "  not checked: public methods, fields and variants, which are not exported by name, \
                           what a pub use of a glob or a pub mod exports, a name a glob import or a macro's body \
                           reaches, and the crate named through another name (docs/not-yet.md)\n";

fn layers_with_an_engine_crate() -> String {
    SMALL_LAYERS
        .replace(
            "0 = [\"geometry\", \"notebook-model\"]",
            "0 = [\"geometry\", \"notebook-model\", \"sync-protocol\"]",
        )
        .replace(
            "tools = [\"xtask\"]",
            "tools = [\"xtask\"]\nsync-engine = [\"sync-protocol\"]",
        )
}

#[test]
fn an_export_that_only_its_own_crates_tests_name_fails_and_one_another_crate_names_passes() {
    let outcome = small_workspace("sync_exports")
        .member("sync-protocol", &[])
        .layers(&layers_with_an_engine_crate())
        .file(
            "crates/sync-protocol/src/lib.rs",
            "mod keys;\nmod routes;\n\npub use keys::SealingRoot;\npub use routes::{LIBRARY_ACTIONS, Route};\n",
        )
        .file(
            "crates/sync-protocol/tests/main.rs",
            "use sync_protocol::{LIBRARY_ACTIONS, Route, SealingRoot};\n",
        )
        .file(
            "crates/notebook-desktop/src/lib.rs",
            "use sync_protocol::Route;\n",
        )
        .file(
            "crates/notebook-desktop/tests/main.rs",
            "use sync_protocol::LIBRARY_ACTIONS;\n",
        )
        .exceptions(
            "sync-exports | sync-protocol::SealingRoot | the tests read the design note's derived-key vectors \
             through it\n",
        )
        .check(&["sync-exports"]);

    assert_eq!(
        outcome.output,
        "sync-exports | sync-protocol::LIBRARY_ACTIONS | rule 24: crates/sync-protocol/src/lib.rs exports \
         LIBRARY_ACTIONS, which no other crate names outside its tests; a public item only tests use is a \
         finding, so make it private, remove it, or give the exception's reason\n\
         sync-exports: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_outside_the_sync_engine_is_not_read() {
    let outcome = small_workspace("sync_exports_outside_engine")
        .file(
            "crates/notebook-model/src/lib.rs",
            "mod blocks;\npub use blocks::BlockKind;\n",
        )
        .check(&["sync-exports"]);

    assert_eq!(
        outcome.output,
        "sync-exports: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn an_export_another_crate_names_only_as_its_own_item_of_that_name_fails() {
    let outcome = small_workspace("sync_exports_same_name")
        .member("sync-protocol", &[])
        .layers(&layers_with_an_engine_crate())
        .file(
            "crates/sync-protocol/src/lib.rs",
            "mod numbers;\nmod routes;\nmod keys;\n\npub use numbers::OutOfRange;\npub use routes::Route;\n\
             pub use keys::LibraryKey;\n\npub struct SyncServer;\npub fn auth_message() {}\n",
        )
        .file(
            "crates/notebook-model/src/lib.rs",
            "pub enum IndentError {\n    OutOfRange,\n}\npub struct SyncServer;\n",
        )
        .file(
            "crates/notebook-desktop/src/lib.rs",
            "use sync_protocol::{LibraryKey, routes as _};\n\
             pub fn route() -> Option<sync_protocol::Route> {\n    None\n}\n\
             pub fn sign() {\n    ::sync_protocol::auth_message();\n}\n",
        )
        .check(&["sync-exports"]);

    let failure = |name: &str| {
        format!(
            "sync-exports | sync-protocol::{name} | rule 24: crates/sync-protocol/src/lib.rs exports {name}, which no \
             other crate names outside its tests; a public item only tests use is a finding, so make it private, \
             remove it, or give the exception's reason\n"
        )
    };
    assert_eq!(
        outcome.output,
        failure("OutOfRange")
            + &failure("SyncServer")
            + "sync-exports: 2 failures\n"
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
