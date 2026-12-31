use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn reading_the_host_s_platform_outside_the_kit_s_picking_function_fails_naming_the_file_and_line() {
    let outcome = small_workspace("host_platform_read")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn on_a_phone(state: &HostState) -> bool {\n    \
             state.abilities.host_platform == HostPlatform::Ios\n}\n\
             pub fn named(abilities: HostAbilities) -> HostPlatform {\n    \
             let HostAbilities { host_platform, .. } = abilities;\n    \
             host_platform\n}\n",
        )
        .file(
            "crates/drawing/src/lib.rs",
            "pub fn on_a_mac(abilities: HostAbilities) -> bool {\n    \
             matches!(abilities, HostAbilities { host_platform: HostPlatform::Macos, .. })\n}\n",
        )
        .check(&["host-platform-readers"]);

    assert_eq!(
        outcome.output,
        "host-platform-readers | crates/drawing/src/lib.rs | rule 32: crates/drawing/src/lib.rs:2 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers | crates/notebook-app/src/lib.rs | rule 32: crates/notebook-app/src/lib.rs:2 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers | crates/notebook-app/src/lib.rs | rule 32: crates/notebook-app/src/lib.rs:5 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers | crates/notebook-app/src/lib.rs | rule 32: crates/notebook-app/src/lib.rs:6 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers: 4 failures\n  not checked: a pattern that names every field of HostAbilities, the platform told from settings_platform or from \
         a whole HostAbilities compared with another or printed, and an adaptive component or a call of VersionChoice::picked_on used to tell it \
         (docs/not-yet.md)\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_host_naming_its_platform_the_contract_and_the_picking_function_pass() {
    let outcome = small_workspace("host_platform_named")
        .file(
            "crates/drawing/src/lib.rs",
            "pub const ABILITIES: HostAbilities = HostAbilities {\n    \
             draws_caret: true,\n    \
             host_platform: host_contract::HostPlatform::Ios,\n    \
             ..OTHER\n};\n\
             pub const LAST: HostAbilities = HostAbilities { host_platform: HostPlatform::Linux };\n",
        )
        .file(
            "crates/host-contract/src/state.rs",
            "pub struct HostAbilities {\n    pub host_platform: HostPlatform,\n    pub draws_caret: bool,\n}\n",
        )
        .file(
            "crates/interface-kit/src/picked_version.rs",
            "pub fn picked_version(abilities: &HostAbilities) -> HostPlatform {\n    abilities.host_platform\n}\n",
        )
        .check(&["host-platform-readers"]);

    assert!(
        outcome.output.starts_with("host-platform-readers: ok\n"),
        "{}",
        outcome.output
    );
    assert!(outcome.succeeded);
}

#[test]
fn another_function_beside_the_picking_one_or_the_declaration_fails() {
    let outcome = small_workspace("host_platform_read_beside")
        .file(
            "crates/host-contract/src/state.rs",
            "pub struct HostAbilities {\n    pub host_platform: HostPlatform,\n}\n\
             impl HostAbilities {\n    pub fn is_ios(&self) -> bool {\n        \
             self.host_platform == HostPlatform::Ios\n    }\n}\n",
        )
        .file(
            "crates/interface-kit/src/picked_version.rs",
            "pub fn picked_version(abilities: &HostAbilities) -> HostPlatform {\n    abilities.host_platform\n}\n\
             pub fn platform(abilities: &HostAbilities) -> HostPlatform {\n    abilities.host_platform\n}\n",
        )
        .check(&["host-platform-readers"]);

    assert_eq!(
        outcome.output,
        "host-platform-readers | crates/host-contract/src/state.rs | rule 32: crates/host-contract/src/state.rs:6 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers | crates/interface-kit/src/picked_version.rs | rule 32: crates/interface-kit/src/picked_version.rs:5 \
         uses the host's platform; only the interface kit's picking function reads it, and a host names it as \
         `host_platform: HostPlatform::Ios` and the like\n\
         host-platform-readers: 2 failures\n  not checked: a pattern that names every field of HostAbilities, the platform told from settings_platform or from \
         a whole HostAbilities compared with another or printed, and an adaptive component or a call of VersionChoice::picked_on used to tell it \
         (docs/not-yet.md)\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
