use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn a_crate_that_depends_on_part_timing_with_its_switch_off_passes() {
    let outcome = small_workspace("part_timing_switch_off")
        .member("part-timing", &[])
        .feature("part-timing", "on")
        .dependency("notebook-app", "part-timing")
        .check(&["part-timing-switch"]);

    assert_eq!(
        outcome.output,
        "part-timing-switch: ok\n  not checked: a feature of a crate other than notebook-desktop, interface-kit, \
         host-shared, host-linux and notebook-app that is off by default and turns part timing on\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_that_turns_part_timing_on_fails() {
    let outcome = small_workspace("part_timing_switch_on")
        .member("part-timing", &[])
        .feature("part-timing", "on")
        .dependency("notebook-desktop", "part-timing/on")
        .check(&["part-timing-switch"]);

    assert_eq!(
        outcome.output,
        PART_TIMING_ON_FAILURE.to_owned() + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_test_that_turns_part_timing_on_fails_too() {
    let outcome = small_workspace("part_timing_switch_on_in_tests")
        .member("part-timing", &[])
        .feature("part-timing", "on")
        .dev_dependency("notebook-app", "part-timing/on")
        .check(&["part-timing-switch"]);

    assert_eq!(
        outcome.output,
        PART_TIMING_ON_FAILURE.to_owned() + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

const PART_TIMING_ON_FAILURE: &str = "part-timing-switch | part-timing/on | rule 29: the workspace's build with each \
     crate's default features turns part timing on; only a feature that is off by default, such as \
     notebook-desktop's part-timing, which the speed measurement's build turns on, or interface-kit's, \
     host-shared's, host-linux's and notebook-app's part-timing, which only verify's runs of their tests turn on, may turn it on\n\
     part-timing-switch: 1 failure\n  not checked: a feature of a crate other than notebook-desktop, interface-kit, \
     host-shared, host-linux and notebook-app that is off by default and turns part timing on\n";
