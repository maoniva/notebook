use host_contract::{App, HostEventKind, Menus};
use interface_kit::{
    PlatformVersion, Role, Version, VersionOnEachPlatform, View, adaptive, column,
};

use crate::support::{
    able_ios_host, able_linux_host, able_macos_host, labels_shown, labels_shown_on,
};
use crate::view_tree::{Action, Values, at, frame_at, started_app_on};

const PLATFORM_ON_IOS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

fn adaptive_button(wanted: VersionOnEachPlatform) -> View<Action> {
    adaptive(
        wanted,
        || column(()).describe(Role::Button, "Ours"),
        Some(PlatformVersion {
            host_can_show: |abilities| abilities.menus.are_the_platforms(),
            view: Box::new(|| column(()).describe(Role::Button, "The platform's")),
        }),
    )
}

fn adaptive_button_by_default(_: &Values) -> View<Action> {
    adaptive_button(PLATFORM_ON_IOS)
}

fn adaptive_button_ours_on_ios(_: &Values) -> View<Action> {
    adaptive_button(VersionOnEachPlatform {
        ios: Version::Drawn,
        ..PLATFORM_ON_IOS
    })
}

fn adaptive_button_the_platforms_on_macos(_: &Values) -> View<Action> {
    adaptive_button(VersionOnEachPlatform {
        macos: Version::Platform,
        ..PLATFORM_ON_IOS
    })
}

#[test]
fn each_platform_shows_the_version_wanted_on_it() {
    assert_eq!(
        labels_shown_on(adaptive_button_by_default, able_ios_host()),
        ["The platform's"]
    );
    assert_eq!(
        labels_shown_on(adaptive_button_by_default, able_macos_host()),
        ["Ours"]
    );
    assert_eq!(
        labels_shown_on(adaptive_button_by_default, able_linux_host()),
        ["Ours"]
    );
}

#[test]
fn a_use_overrides_the_version_of_one_platform_and_leaves_the_others() {
    assert_eq!(
        labels_shown_on(adaptive_button_ours_on_ios, able_ios_host()),
        ["Ours"]
    );
    assert_eq!(
        labels_shown_on(adaptive_button_the_platforms_on_macos, able_macos_host()),
        ["The platform's"]
    );
    assert_eq!(
        labels_shown_on(adaptive_button_the_platforms_on_macos, able_ios_host()),
        ["The platform's"]
    );
}

#[test]
fn a_version_the_host_cannot_show_gives_ours() {
    let mut unable = able_ios_host();
    unable.abilities.menus = Menus::Drawn;

    assert_eq!(
        labels_shown_on(adaptive_button_by_default, unable),
        ["Ours"]
    );
}

#[test]
fn a_host_that_comes_to_show_the_platform_s_version_shows_it_in_place_of_ours() {
    let able = able_ios_host();
    let mut unable = able.clone();
    unable.abilities.menus = Menus::Drawn;
    let mut app = started_app_on(adaptive_button_by_default, unable);
    app.draw_frame(frame_at(1));

    app.handle_event(at(2, HostEventKind::StateChanged(able)));
    app.draw_frame(frame_at(3));

    assert_eq!(labels_shown(&app), ["The platform's"]);
}
