use geometry::Size;
use host_contract::{App, HostState};
use interface_kit::{
    ControlSegment, DescribesControls, SEGMENTED_CONTROL_VERSIONS, Version, VersionOnEachPlatform,
    View, segmented_control, segmented_control_wanting,
};
use reactive_values::Reactive;

use crate::adaptive_components::able_ios_host;
use crate::support::showing_platform_menus;
use crate::view_tree::{Action, Values, frame_at, started_app_on};

fn segments() -> Vec<ControlSegment<Action>> {
    vec![
        ControlSegment {
            name: "wide segment",
            words: "Wide",
            action: Action::Widen,
        },
        ControlSegment {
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

fn labels_shown(root: fn(&Values) -> View<Action>, host: HostState) -> Vec<String> {
    let mut app = started_app_on(root, host);
    app.draw_frame(frame_at(1));
    app.control_descriptions()
        .as_slice()
        .iter()
        .map(|control| control.label.clone())
        .collect()
}

#[test]
fn a_segmented_control_is_ours_on_a_host_with_none_whichever_version_is_wanted() {
    let ours = ["Width", "Wide", "Hidden"];

    assert_eq!(labels_shown(by_default, able_ios_host()), ours);
    assert_eq!(
        labels_shown(
            wanting_the_platforms_on_linux,
            showing_platform_menus(Size::new(300.0, 100.0))
        ),
        ours
    );
}
