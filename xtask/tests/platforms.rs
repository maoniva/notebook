use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

const NOT_CHECKED: &str = "  not checked: linking a program, the targets x86_64-apple-darwin and \
aarch64-apple-ios-sim, the programs, the tools and the test-only crates but the platform crates, Objective-C \
method names in defined classes, which system versions have an API, and running (docs/research/apple-check-from-linux.md)\n";

#[test]
fn crates_that_compile_for_every_platform_pass() {
    let outcome = small_workspace("platforms_pass").check(&["platforms"]);

    assert_eq!(outcome.output, "platforms: ok\n".to_owned() + NOT_CHECKED);
    assert!(outcome.succeeded);
}

#[test]
fn a_shared_crate_that_uses_what_the_web_lacks_fails_for_the_web_alone() {
    let outcome = small_workspace("platforms_web_lacks")
        .file(
            "crates/notebook-view/src/lib.rs",
            "//! A view.\n\npub use std::os::unix::ffi::OsStrExt;\n",
        )
        .check(&["platforms"]);

    assert_eq!(
        outcome.output,
        "platforms | notebook-app for wasm32-unknown-unknown | rule 7: notebook-app could not be checked for the \
         web (wasm32-unknown-unknown), because notebook-view, which it depends on, fails\n\
         platforms | notebook-view for wasm32-unknown-unknown | rule 7: notebook-view does not compile for the \
         web (wasm32-unknown-unknown): error[E0433]: cannot find `unix` in `os` at \
         crates/notebook-view/src/lib.rs:3:18\n\
         platforms: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn an_adapter_is_checked_for_apple_and_not_for_the_web_or_android() {
    let outcome = small_workspace("platforms_adapter")
        .file(
            "crates/drawing-skia/src/lib.rs",
            "//! Pixels.\n\npub use std::os::linux::fs::MetadataExt;\n",
        )
        .check(&["platforms"]);

    assert_eq!(
        outcome.output,
        "platforms | drawing-skia for aarch64-apple-darwin | rule 7: drawing-skia does not compile for macOS \
         (aarch64-apple-darwin): error[E0433]: cannot find `linux` in `os` at crates/drawing-skia/src/lib.rs:3:18\n\
         platforms | drawing-skia for aarch64-apple-ios | rule 7: drawing-skia does not compile for iOS \
         (aarch64-apple-ios): error[E0433]: cannot find `linux` in `os` at crates/drawing-skia/src/lib.rs:3:18\n\
         platforms: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_test_only_platform_crate_is_checked_for_apple_like_an_adapter() {
    let outcome = small_workspace("platforms_test_only_platform_crate")
        .layers(&format!(
            "platform-crates = [\"notebook-test-support\"]\n{SMALL_LAYERS}"
        ))
        .file(
            "crates/notebook-test-support/src/lib.rs",
            "//! Support.\n\npub use std::os::linux::fs::MetadataExt;\n",
        )
        .check(&["platforms"]);

    assert!(outcome.output.starts_with(
        "platforms | notebook-test-support for aarch64-apple-darwin | rule 7: notebook-test-support does not \
         compile for macOS (aarch64-apple-darwin)"
    ));
    assert!(
        outcome
            .output
            .contains("platforms | notebook-test-support for aarch64-apple-ios |")
    );
    assert!(!outcome.output.contains("wasm32"));
    assert!(!outcome.succeeded);
}

#[test]
fn a_test_only_crate_that_is_not_a_platform_crate_is_not_checked() {
    let outcome = small_workspace("platforms_test_only")
        .file(
            "crates/notebook-test-support/src/lib.rs",
            "//! Support.\n\npub use std::os::linux::fs::MetadataExt;\n",
        )
        .check(&["platforms"]);

    assert_eq!(outcome.output, "platforms: ok\n".to_owned() + NOT_CHECKED);
}

#[test]
fn a_program_is_not_checked() {
    let outcome = small_workspace("platforms_program")
        .file(
            "crates/notebook-desktop/src/lib.rs",
            "//! The program.\n\npub use std::os::linux::fs::MetadataExt;\n",
        )
        .check(&["platforms"]);

    assert_eq!(outcome.output, "platforms: ok\n".to_owned() + NOT_CHECKED);
}

#[test]
fn a_build_script_that_fails_is_named() {
    let outcome = small_workspace("platforms_build_script")
        .file(
            "libraries/winit/build.rs",
            "fn main() {\n    std::process::exit(1);\n}\n",
        )
        .check(&["platforms"]);

    assert_eq!(
        outcome.output,
        "platforms | drawing-skia for aarch64-apple-darwin | rule 7: drawing-skia could not be checked for \
         macOS (aarch64-apple-darwin), because the build script of winit v0.0.0, which it depends on, fails\n\
         platforms | drawing-skia for aarch64-apple-ios | rule 7: drawing-skia could not be checked for iOS \
         (aarch64-apple-ios), because the build script of winit v0.0.0, which it depends on, fails\n\
         platforms: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
}

#[test]
fn a_build_script_that_fails_is_named_when_cargo_colours_its_output() {
    let outcome = small_workspace("platforms_build_script_coloured")
        .file(
            "libraries/winit/build.rs",
            "fn main() {\n    std::process::exit(1);\n}\n",
        )
        .check_with_environment(&["platforms"], &[("CARGO_TERM_COLOR", "always")]);

    assert_eq!(
        outcome.output,
        "platforms | drawing-skia for aarch64-apple-darwin | rule 7: drawing-skia could not be checked for \
         macOS (aarch64-apple-darwin), because the build script of winit v0.0.0, which it depends on, fails\n\
         platforms | drawing-skia for aarch64-apple-ios | rule 7: drawing-skia could not be checked for iOS \
         (aarch64-apple-ios), because the build script of winit v0.0.0, which it depends on, fails\n\
         platforms: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
}

#[test]
fn a_lint_is_named_as_a_lint_and_not_as_a_failure_to_compile() {
    let outcome = small_workspace("platforms_lint")
        .file(
            "crates/notebook-model/src/lib.rs",
            "//! A model.\n\npub fn one() -> u32 {\n    return 1;\n}\n",
        )
        .check(&["platforms"]);

    assert!(
        outcome.output.contains(
            "platforms | notebook-model for wasm32-unknown-unknown | rule 7: notebook-model fails the lint \
             clippy::needless_return for the web (wasm32-unknown-unknown), which -D warnings makes an error: \
             unneeded `return` statement at crates/notebook-model/src/lib.rs:4:5\n"
        ),
        "{}",
        outcome.output
    );
    assert!(outcome.output.contains(
        "platforms | notebook-view for wasm32-unknown-unknown | rule 7: notebook-view could not be checked for the \
         web (wasm32-unknown-unknown), because notebook-model, which it depends on, fails\n"
    ));
    assert!(!outcome.output.contains("does not compile"));
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_whose_dependency_fails_names_that_dependency_and_not_a_build_script_it_does_not_reach() {
    let outcome = small_workspace("platforms_unrelated_build_script")
        .file(
            "libraries/winit/build.rs",
            "fn main() {\n    std::process::exit(1);\n}\n",
        )
        .file(
            "crates/notebook-view/src/lib.rs",
            "//! A view.\n\npub use std::os::linux::fs::MetadataExt;\n",
        )
        .check(&["platforms"]);

    assert!(
        outcome.output.contains(
            "platforms | notebook-app for aarch64-apple-darwin | rule 7: notebook-app could not be checked for \
             macOS (aarch64-apple-darwin), because notebook-view, which it depends on, fails\n"
        ),
        "{}",
        outcome.output
    );
    assert!(outcome.output.contains(
        "platforms | notebook-view for aarch64-apple-darwin | rule 7: notebook-view does not compile for macOS \
         (aarch64-apple-darwin): error[E0433]: cannot find `linux` in `os` at crates/notebook-view/src/lib.rs:3:18\n"
    ));
    assert!(!outcome.succeeded);
}
