use host_contract::{App, PointerKind};
use interface_kit::{
    DescribesControls, FormSegment, SEGMENTED_CONTROL_VERSIONS, Version, VersionOnEachPlatform,
    View, row, segmented_control, segmented_control_wanting,
};
use reactive_values::Reactive;

use crate::support::{able_ios_host, able_linux_host};
use crate::view_tree::{Action, Values, frame_at, labels_shown_on, started_app_on};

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

fn fonts(_: &Values) -> View<Action> {
    row((segmented_control(
        "font control",
        "Font",
        Reactive::new("chosen segment", Some(0)),
        vec![
            FormSegment {
                name: "system segment",
                words: "System",
                action: Action::Widen,
            },
            FormSegment {
                name: "eb garamond segment",
                words: "EB Garamond",
                action: Action::HideInner,
            },
        ],
    ),))
}

#[test]
fn with_a_finger_ours_is_as_wide_as_a_segment_and_its_long_words_need() {
    let mut host = able_ios_host();
    host.abilities.primary_pointer = PointerKind::Finger;
    let mut app = started_app_on(fonts, host);
    app.draw_frame(frame_at(1));

    let widths: Vec<f32> = (app.control_descriptions().as_slice().iter())
        .map(|control| control.rect.size.width)
        .collect();
    assert_eq!(widths, [194.0, 84.0, 110.0]);
}

#[test]
fn a_host_with_no_segmented_control_of_its_own_shows_ours_whichever_is_wanted() {
    let ours = ["Width", "Wide", "Hidden"];

    assert_eq!(labels_shown_on(by_default, able_ios_host()), ours);
    assert_eq!(
        labels_shown_on(wanting_the_platforms_on_linux, able_linux_host()),
        ours
    );
}
