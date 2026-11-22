use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

const NOT_CHECKED: &str = "  not checked: platform checks made at run time other than std::env::consts (docs/not-yet.md)\n";

#[test]
fn a_platform_check_outside_host_fails_naming_the_file_and_line() {
    let outcome = small_workspace("platform_check_outside_host")
        .file(
            "crates/notebook-view/src/lib.rs",
            "#[cfg(test)]\npub fn a() {}\n\n#[cfg(any(target_os = \"macos\", feature = \"x\"))]\npub fn b() {}\n",
        )
        .check(&["platform-checks"]);

    assert_eq!(
        outcome.output,
        "platform-checks | crates/notebook-view/src/lib.rs | rule 5: \
         crates/notebook-view/src/lib.rs:4 checks the platform; outside the platform crates, code asks \
         about a host ability\n\
         platform-checks: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn cfg_macros_attributes_and_the_platform_constants_each_fail() {
    let outcome = small_workspace("platform_check_forms")
        .file(
            "crates/notebook-app/src/lib.rs",
            "#![cfg_attr(windows, doc = \"x\")]\n\
             pub fn name() -> &'static str {\n\
             \x20   if cfg!(unix) { std::env::consts::OS } else { \"target_os\" }\n\
             }\n",
        )
        .check(&["platform-checks"]);

    let lines: Vec<&str> = outcome.output.lines().take(4).collect();
    assert_eq!(
        lines,
        [
            "platform-checks | crates/notebook-app/src/lib.rs | rule 5: \
             crates/notebook-app/src/lib.rs:1 checks the platform; outside the platform crates, code asks \
             about a host ability",
            "platform-checks | crates/notebook-app/src/lib.rs | rule 5: \
             crates/notebook-app/src/lib.rs:3 checks the platform; outside the platform crates, code asks \
             about a host ability",
            "platform-checks | crates/notebook-app/src/lib.rs | rule 5: \
             crates/notebook-app/src/lib.rs:3 checks the platform; outside the platform crates, code asks \
             about a host ability",
            "platform-checks: 3 failures",
        ]
    );
}

#[test]
fn a_dependency_for_one_platform_outside_host_fails() {
    let outcome = small_workspace("platform_dependency")
        .file(
            "crates/drawing-vello/Cargo.toml",
            "[package]\nname = \"drawing-vello\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
             [target.'cfg(target_os = \"linux\")'.dependencies]\n",
        )
        .check(&["platform-checks"]);

    assert_eq!(
        outcome.output,
        "platform-checks | crates/drawing-vello/Cargo.toml | rule 5: crates/drawing-vello/Cargo.toml:6 \
         checks the platform; outside the platform crates, code asks about a host ability\n\
         platform-checks: 1 failure\n"
            .to_owned()
            + NOT_CHECKED + ALLOW_HINT
    );
}

#[test]
fn platform_checks_in_a_platform_crate_pass() {
    let outcome = small_workspace("platform_check_in_host")
        .layers(&format!("platform-crates = [\"host\"]\n{SMALL_LAYERS}"))
        .member("host", &[])
        .file(
            "crates/host/src/lib.rs",
            "#[cfg(target_os = \"linux\")]\npub mod desktop {}\n",
        )
        .file(
            "crates/host/Cargo.toml",
            "[package]\nname = \"host\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
             [target.'cfg(target_vendor = \"apple\")'.dependencies]\n",
        )
        .check(&["platform-checks"]);

    assert_eq!(
        outcome.output,
        "platform-checks: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn cfg_select_fails_on_its_predicates_and_not_on_the_code_of_its_arms() {
    let outcome = small_workspace("platform_cfg_select")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn a() {\n    cfg_select! {\n        unix => { let windows = 1; }\n        _ => {}\n    }\n}\n\
             pub fn b() {\n    cfg_select! {\n        feature = \"x\" => { let windows = 1; }\n        _ => {}\n    }\n}\n",
        )
        .check(&["platform-checks"]);

    assert!(outcome.output.starts_with(
        "platform-checks | crates/notebook-app/src/lib.rs | rule 5: crates/notebook-app/src/lib.rs:2 \
         checks the platform"
    ));
    assert!(outcome.output.contains("platform-checks: 1 failure\n"));
}
