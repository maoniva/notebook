use std::time::Duration;

use geometry::Size;
use host_contract::{
    App, HostEventKind, HostRequest, HostState, HostTime, Menus, PointerEvent, PointerPhase,
};
use interface_kit::{FingerRestForMenu, KitApp, KitParts, Length, Style, View, column};
use reactive_values::set_time_limit_clock;

use crate::support::finger_event_of;
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const BUTTON: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(40.0),
    ..Style::COLUMN
};

type MenusOpened = KitApp<u32, (), ()>;

fn showing_platform_menus() -> HostState {
    let mut state = state(Size::new(200.0, 100.0), 1.0);
    state.abilities.menus = Menus::Platform;
    state
}

fn menu_button_held_from_0_ms() -> MenusOpened {
    set_time_limit_clock(stopped_clock);
    let root = |&(): &()| -> View<()> {
        column(vec![
            column(())
                .style(BUTTON)
                .on_press_or_finger_release(())
                .opens_menu_under_a_resting_finger(FingerRestForMenu::OnAStillButton),
        ])
    };
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: 0,
        make_values: |_| (),
        stamp_values: |_, ()| {},
        root,
        apply: |opened, ()| opened + 1,
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(showing_platform_menus())));
    app.draw_frame(frame_at(0));
    app.keep_actions_applied();
    finger(
        &mut app,
        0,
        finger_event_of(1, PointerPhase::Down, 50.0, 20.0),
    );
    app
}

fn finger(app: &mut MenusOpened, millis: u64, event: PointerEvent) {
    app.handle_event(at(millis, HostEventKind::Pointer(event)));
}

fn menus_opened(app: &mut MenusOpened) -> usize {
    app.draw_frame(frame_at(400));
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

    assert_eq!(menus_opened(&mut app), 0);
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

    assert_eq!(menus_opened(&mut app), 0);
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

    assert_eq!(menus_opened(&mut app), 1);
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
