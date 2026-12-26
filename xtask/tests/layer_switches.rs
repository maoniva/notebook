use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

fn workspace_with_a_linux_host(name: &str) -> Fixture {
    small_workspace(name)
        .member("host-linux", &[])
        .feature("host-linux", "layer-switches")
}

#[test]
fn a_program_whose_host_leaves_the_switches_of_frame_layers_off_passes() {
    let outcome = workspace_with_a_linux_host("layer_switches_off")
        .dependency("notebook-desktop", "host-linux")
        .check(&["layer-switches"]);

    assert_eq!(
        outcome.output,
        "layer-switches: ok\n  not checked: a feature that is off by default, other than the crates' own layer-switches, that turns one of them on\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_program_built_with_the_switches_of_frame_layers_on_fails() {
    let outcome = workspace_with_a_linux_host("layer_switches_on")
        .dependency("notebook-desktop", "host-linux/layer-switches")
        .check(&["layer-switches"]);

    assert_eq!(
        outcome.output,
        "layer-switches | host-linux/layer-switches | rule 31: the workspace's build with each crate's default \
         features gives the program the switches of frame layers; only the builds of livetree task layer-scenarios, \
         tools/layer-scenarios-mac.sh, tools/layer-scenarios-simulator.sh and tools/share-iphone.sh --measuring may \
         turn them on\nlayer-switches: 1 failure\n  not checked: a feature that is off by default, other than the crates' own layer-switches, that turns one of them on\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_mac_host_built_with_the_switches_of_frame_layers_on_fails() {
    let outcome = small_workspace("layer_switches_on_the_mac")
        .member("host-macos", &[])
        .feature("host-macos", "layer-switches")
        .dependency("notebook-desktop", "host-macos/layer-switches")
        .check(&["layer-switches"]);

    assert!(
        outcome
            .output
            .starts_with("layer-switches | host-macos/layer-switches | rule 31: "),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_phone_s_host_built_with_the_switches_of_frame_layers_on_fails() {
    let outcome = small_workspace("layer_switches_on_the_phone")
        .member("host-ios", &[])
        .feature("host-ios", "layer-switches")
        .dependency("notebook-desktop", "host-ios/layer-switches")
        .check(&["layer-switches"]);

    assert!(
        outcome
            .output
            .starts_with("layer-switches | host-ios/layer-switches | rule 31: "),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}
