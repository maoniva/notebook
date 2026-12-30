use std::time::Duration;

use geometry::Size;
use host_contract::{
    App, HostEventKind, HostRequest, HostState, HostTime, PointerEvent, PointerPhase,
};
use interface_kit::{
    FingerRestForMenu, KitApp, KitParts, Length, MENU_VERSIONS, Style, Version,
    VersionOnEachPlatform, View, column,
};
use reactive_values::set_time_limit_clock;

use crate::support::{able_ios_host, finger_event_of, showing_platform_menus};
use crate::view_tree::{at, frame_at, never_kept, stopped_clock};

const BUTTON: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(40.0),
    ..Style::COLUMN
};

type MenusOpened = KitApp<(VersionOnEachPlatform, usize), VersionOnEachPlatform, ()>;

fn menu_button_held_from_0_ms() -> MenusOpened {
    menu_button_held_from_0_ms_with_the_finger_at(50.0)
}

fn menu_button_held_from_0_ms_with_the_finger_at(finger_x: f32) -> MenusOpened {
    let host_state = showing_platform_menus(Size::new(200.0, 100.0));
    held_from_0_ms(host_state, MENU_VERSIONS, finger_x)
}

fn held_from_0_ms(
    host_state: HostState,
    versions: VersionOnEachPlatform,
    finger_x: f32,
) -> MenusOpened {
    set_time_limit_clock(stopped_clock);
    let root = |versions: &VersionOnEachPlatform| -> View<()> {
        column(vec![
            column(())
                .style(BUTTON)
                .on_press_or_finger_release(())
                .opens_menu_wanting_under_a_resting_finger(
                    *versions,
                    FingerRestForMenu::OnAStillButton,
                ),
        ])
    };
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: (versions, 0),
        make_values: |(versions, _)| *versions,
        stamp_values: |_, _| {},
        root,
        apply: |(versions, opened), ()| (versions, opened + 1),
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));
    app.keep_actions_applied();
    finger(
        &mut app,
        0,
        finger_event_of(1, PointerPhase::Down, finger_x, 20.0),
    );
    app
}

fn finger(app: &mut MenusOpened, millis: u64, event: PointerEvent) {
    app.handle_event(at(millis, HostEventKind::Pointer(event)));
}

fn menus_opened_until(millis: u64, app: &mut MenusOpened) -> usize {
    app.draw_frame(frame_at(millis));
    app.actions_applied().len()
}

#[test]
fn a_finger_seen_to_move_off_only_after_its_rest_opens_no_menu() {
    let mut app = menu_button_held_from_0_ms();

    finger(
        &mut app,
        200,
        finger_event_of(1, PointerPhase::Move, 80.0, 20.0),
    );
    app.handle_event(at(400, HostEventKind::Wake));

    assert_eq!(menus_opened_until(400, &mut app), 0);
}

#[test]
fn a_finger_seen_only_after_its_rest_to_have_left_the_button_by_a_little_opens_no_menu() {
    let mut app = menu_button_held_from_0_ms_with_the_finger_at(98.0);

    finger(
        &mut app,
        200,
        finger_event_of(1, PointerPhase::Move, 104.0, 20.0),
    );
    app.handle_event(at(400, HostEventKind::Wake));

    assert_eq!(menus_opened_until(400, &mut app), 0);
}

#[test]
fn a_finger_seen_to_be_cancelled_only_after_its_rest_opens_no_menu() {
    let mut app = menu_button_held_from_0_ms();

    finger(
        &mut app,
        200,
        finger_event_of(1, PointerPhase::Cancel, 50.0, 20.0),
    );
    app.handle_event(at(400, HostEventKind::Wake));

    assert_eq!(menus_opened_until(400, &mut app), 0);
}

#[test]
fn a_finger_seen_to_lift_only_after_its_rest_opens_one_menu() {
    let mut app = menu_button_held_from_0_ms();

    finger(
        &mut app,
        200,
        finger_event_of(1, PointerPhase::Up, 50.0, 20.0),
    );
    app.handle_event(at(400, HostEventKind::Wake));

    assert_eq!(menus_opened_until(400, &mut app), 1);
}

#[test]
fn a_wake_that_comes_before_the_rest_is_over_is_followed_by_another_ask() {
    let mut app = menu_button_held_from_0_ms();
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    let rest_over = HostRequest::WakeAt(HostTime(Duration::from_millis(150)));
    assert!(requests.contains(&rest_over), "{requests:?}");

    app.handle_event(at(100, HostEventKind::Wake));
    requests.clear();
    app.drain_requests(&mut requests);

    assert_eq!(requests, vec![rest_over]);
}

#[test]
fn a_finger_resting_on_a_button_whose_menu_is_ours_on_ios_opens_it_as_it_lifts() {
    let ours_on_ios = VersionOnEachPlatform {
        ios: Version::Drawn,
        ..MENU_VERSIONS
    };
    let mut app = held_from_0_ms(able_ios_host(), ours_on_ios, 50.0);

    app.handle_event(at(200, HostEventKind::Wake));
    assert_eq!(menus_opened_until(200, &mut app), 0);

    let lifted = finger_event_of(1, PointerPhase::Up, 50.0, 20.0);
    finger(&mut app, 400, lifted);
    assert_eq!(menus_opened_until(400, &mut app), 1);
}
