use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const NOT_CHECKED: &str = "  not checked: calls written inside a macro's arguments, the file system reached through a \
                           method of Path or PathBuf, and the file system or the network reached through another \
                           library (docs/not-yet.md)\n";

const LAYERS_WITH_INTERFACE_THREAD_CRATES: &str = r#"
adapters = ["drawing-skia", "notebook-store-sqlite"]
test-only = ["notebook-test-support"]
tools = ["xtask"]
kit = ["geometry", "drawing", "drawing-skia"]
no-blocking-work = ["drawing", "notebook-view"]
blocking-work = ["notebook-store", "notebook-store-sqlite"]

[layers]
0 = ["geometry", "notebook-model", "notebook-store"]
1 = ["drawing", "notebook-view", "notebook-library"]
2 = ["notebook-app"]
3 = ["notebook-desktop", "xtask"]

[[heavy]]
kind = "graphics"
libraries = ["winit", "skia-*"]
crates = ["drawing-skia"]
"#;

fn workspace_with_interface_thread_crates(name: &str) -> Fixture {
    small_workspace(name)
        .layers(LAYERS_WITH_INTERFACE_THREAD_CRATES)
        .member("notebook-store", &["notebook-model"])
        .member("notebook-store-sqlite", &["notebook-store"])
        .member("notebook-library", &["notebook-store"])
        .dependency("notebook-app", "notebook-library")
        .dependency("notebook-desktop", "notebook-store-sqlite")
}

#[test]
fn crates_on_the_interface_thread_that_reach_no_storage_and_block_nothing_pass() {
    let outcome = workspace_with_interface_thread_crates("blocking_work_kept")
        .file(
            "crates/notebook-view/src/lib.rs",
            "use std::thread;\n\
             pub fn spawn_work() {\n    thread::spawn(|| ());\n}\n",
        )
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn wait() {\n    std::thread::sleep(std::time::Duration::from_millis(1));\n}\n",
        )
        .check(&["blocking-work"]);

    assert_eq!(
        outcome.output,
        "blocking-work: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_on_the_interface_thread_that_depends_on_a_storage_crate_fails_naming_the_rule() {
    let outcome = workspace_with_interface_thread_crates("blocking_work_store")
        .dependency("notebook-view", "notebook-store")
        .check(&["blocking-work"]);

    assert_eq!(
        outcome.output,
        "blocking-work | notebook-view -> notebook-store | rule 28: notebook-view depends on \
         notebook-store, which does blocking work; a crate on the interface thread hands such work to a worker \
         value or to the storage thread\n\
         blocking-work: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_storage_crate_reached_through_another_crate_or_in_tests_fails_too() {
    let outcome = workspace_with_interface_thread_crates("blocking_work_through")
        .dependency("notebook-view", "notebook-library")
        .dev_dependency("drawing", "notebook-store-sqlite")
        .check(&["blocking-work"]);

    assert_eq!(
        outcome.output,
        "blocking-work | drawing -> notebook-store-sqlite | rule 28: drawing depends on \
         notebook-store-sqlite, which does blocking work; a crate on the interface thread hands such work to a \
         worker value or to the storage thread\n\
         blocking-work | drawing -> notebook-store | rule 28: drawing reaches notebook-store through \
         drawing -> notebook-store-sqlite -> notebook-store, which does blocking work; a crate on the interface \
         thread hands such work to a worker value or to the storage thread\n\
         blocking-work | notebook-view -> notebook-store | rule 28: notebook-view reaches notebook-store \
         through notebook-view -> notebook-library -> notebook-store, which does blocking work; a crate on the \
         interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work: 3 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_on_the_interface_thread_that_calls_the_file_system_the_network_or_sleep_fails_naming_each_line()
 {
    let outcome = workspace_with_interface_thread_crates("blocking_work_calls")
        .file(
            "crates/notebook-view/src/lib.rs",
            "use std::{fs, thread};\n\
             use std::net::TcpStream;\n\
             pub fn read() -> String {\n    fs::read_to_string(\"notes\").unwrap()\n}\n\
             pub fn wait() {\n    thread::sleep(std::time::Duration::from_millis(1));\n}\n\
             pub fn connect() -> Option<TcpStream> {\n    None\n}\n",
        )
        .file(
            "crates/drawing/src/lib.rs",
            "pub fn exists() -> bool {\n    std::fs::metadata(\"notes\").is_ok()\n}\n",
        )
        .file(
            "crates/drawing/tests/main.rs",
            "#[test]\nfn reads() {\n    std::fs::read(\"notes\").unwrap();\n}\n",
        )
        .check(&["blocking-work"]);

    assert_eq!(
        outcome.output,
        "blocking-work | crates/drawing/src/lib.rs | rule 28: crates/drawing/src/lib.rs:2 calls the file \
         system; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:1 calls the \
         file system; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:2 calls the \
         network; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:7 calls \
         thread::sleep; a crate on the interface thread hands such work to a worker value or to the storage \
         thread\n\
         blocking-work: 4 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_blocking_call_through_a_renamed_or_glob_import_of_std_fails_too() {
    let outcome = workspace_with_interface_thread_crates("blocking_work_renamed")
        .file(
            "crates/notebook-view/src/lib.rs",
            "use std::thread as t;\n\
             use std as s;\n\
             use std::os::unix::net::UnixStream;\n\
             pub fn wait() {\n    t::sleep(std::time::Duration::from_millis(1));\n}\n\
             pub fn read() -> Vec<u8> {\n    s::fs::read(\"notes\").unwrap()\n}\n\
             use std::thread::{self as pause};\n\
             pub fn link() {\n    std::os::unix::fs::symlink(\"a\", \"b\").unwrap();\n    \
             pause::sleep(std::time::Duration::from_millis(1));\n}\n",
        )
        .file(
            "crates/drawing/src/lib.rs",
            "use std::*;\n\
             use std::thread::*;\n\
             pub fn read() -> Vec<u8> {\n    fs::read(\"notes\").unwrap()\n}\n\
             pub fn wait() {\n    sleep(time::Duration::from_millis(1));\n}\n",
        )
        .check(&["blocking-work"]);

    assert_eq!(
        outcome.output,
        "blocking-work | crates/drawing/src/lib.rs | rule 28: crates/drawing/src/lib.rs:4 calls the file \
         system; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/drawing/src/lib.rs | rule 28: crates/drawing/src/lib.rs:7 calls thread::sleep; \
         a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:3 calls the \
         network; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:5 calls \
         thread::sleep; a crate on the interface thread hands such work to a worker value or to the storage \
         thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:8 calls the \
         file system; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:12 calls the \
         file system; a crate on the interface thread hands such work to a worker value or to the storage thread\n\
         blocking-work | crates/notebook-view/src/lib.rs | rule 28: crates/notebook-view/src/lib.rs:13 calls \
         thread::sleep; a crate on the interface thread hands such work to a worker value or to the storage \
         thread\n\
         blocking-work: 7 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
