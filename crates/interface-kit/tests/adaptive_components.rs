use geometry::Size;
use host_contract::{App, HostAbilities, HostEventKind, HostPlatform, HostState, Menus};
use interface_kit::{
    DescribesControls, KitApp, PlatformVersion, Role, Version, VersionOnEachPlatform, View,
    adaptive, column,
};

use crate::support::showing_platform_menus;
use crate::view_tree::{Action, Model, Values, at, frame_at, started_app_on};

const PLATFORM_ON_IOS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

fn fruit(wanted: VersionOnEachPlatform) -> View<Action> {
    adaptive(
        wanted,
        || column(()).describe(Role::Button, "Ours"),
        Some(PlatformVersion {
            host_can_show: |abilities| abilities.menus.are_the_platforms(),
            view: Box::new(|| column(()).describe(Role::Button, "The platform's")),
        }),
    )
}

fn fruit_by_default(_: &Values) -> View<Action> {
    fruit(PLATFORM_ON_IOS)
}

fn fruit_ours_on_ios(_: &Values) -> View<Action> {
    fruit(VersionOnEachPlatform {
        ios: Version::Drawn,
        ..PLATFORM_ON_IOS
    })
}

fn fruit_the_platforms_on_macos(_: &Values) -> View<Action> {
    fruit(VersionOnEachPlatform {
        macos: Version::Platform,
        ..PLATFORM_ON_IOS
    })
}

fn able_linux_host() -> HostState {
    showing_platform_menus(Size::new(300.0, 100.0))
}

pub fn able_ios_host() -> HostState {
    let mut state = able_linux_host();
    state.abilities = HostAbilities {
        host_platform: HostPlatform::Ios,
        ..state.abilities
    };
    state
}

fn able_macos_host() -> HostState {
    let mut state = able_linux_host();
    state.abilities = HostAbilities {
        host_platform: HostPlatform::Macos,
        ..state.abilities
    };
    state
}

fn versions_shown(app: &KitApp<Model, Values, Action>) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .map(|control| control.label.clone())
        .collect()
}

fn versions_shown_on(root: fn(&Values) -> View<Action>, host: HostState) -> Vec<String> {
    let mut app = started_app_on(root, host);
    app.draw_frame(frame_at(1));
    versions_shown(&app)
}

#[test]
fn each_platform_shows_the_version_wanted_on_it() {
    assert_eq!(
        versions_shown_on(fruit_by_default, able_ios_host()),
        ["The platform's"]
    );
    assert_eq!(
        versions_shown_on(fruit_by_default, able_macos_host()),
        ["Ours"]
    );
    assert_eq!(
        versions_shown_on(fruit_by_default, able_linux_host()),
        ["Ours"]
    );
}

#[test]
fn a_use_overrides_the_version_of_one_platform_and_leaves_the_others() {
    assert_eq!(
        versions_shown_on(fruit_ours_on_ios, able_ios_host()),
        ["Ours"]
    );
    assert_eq!(
        versions_shown_on(fruit_the_platforms_on_macos, able_macos_host()),
        ["The platform's"]
    );
    assert_eq!(
        versions_shown_on(fruit_the_platforms_on_macos, able_ios_host()),
        ["The platform's"]
    );
}

#[test]
fn a_version_the_host_cannot_show_gives_ours() {
    let mut unable = able_ios_host();
    unable.abilities.menus = Menus::Drawn;

    assert_eq!(versions_shown_on(fruit_by_default, unable), ["Ours"]);
}

#[test]
fn a_host_that_comes_to_show_the_platform_s_version_shows_it_in_place_of_ours() {
    let able = able_ios_host();
    let mut unable = able.clone();
    unable.abilities.menus = Menus::Drawn;
    let mut app = started_app_on(fruit_by_default, unable);
    app.draw_frame(frame_at(1));

    app.handle_event(at(2, HostEventKind::StateChanged(able)));
    app.draw_frame(frame_at(3));

    assert_eq!(versions_shown(&app), ["The platform's"]);
}
