use interface_kit::{
    FormSegment, SEGMENTED_CONTROL_VERSIONS, Version, VersionOnEachPlatform, View,
    segmented_control, segmented_control_wanting,
};
use reactive_values::Reactive;

use crate::support::{able_ios_host, able_linux_host};
use crate::view_tree::{Action, Values, labels_shown_on};

fn segments() -> Vec<FormSegment<Action>> {
    vec![
        FormSegment {
            name: "wide segment",
            words: "Wide",
            action: Action::Widen,
        },
        FormSegment {
            name: "hidden segment",
            words: "Hidden",
            action: Action::HideInner,
        },
    ]
}

fn by_default(_: &Values) -> View<Action> {
    segmented_control(
        "width control",
        "Width",
        Reactive::new("chosen segment", Some(0)),
        segments(),
    )
}

fn wanting_the_platforms_on_linux(_: &Values) -> View<Action> {
    segmented_control_wanting(
        VersionOnEachPlatform {
            linux: Version::Platform,
            ..SEGMENTED_CONTROL_VERSIONS
        },
        "width control",
        "Width",
        Reactive::new("chosen segment", Some(0)),
        segments(),
    )
}

#[test]
fn a_segmented_control_has_no_version_of_the_platform_s_so_ours_shows_whichever_is_wanted() {
    let ours = ["Width", "Wide", "Hidden"];

    assert_eq!(labels_shown_on(by_default, able_ios_host()), ours);
    assert_eq!(
        labels_shown_on(wanting_the_platforms_on_linux, able_linux_host()),
        ours
    );
}
