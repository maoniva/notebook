use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, HostRequest, HostState, MenuAnchor, Menus,
    PlatformMenu, PlatformMenuEntry, PlatformMenuItem, PointerPhase, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult,
};
use interface_kit::{MenuFrom, Role};

use crate::menu::{MenuApp, chosen, closed_from_outside, described, open_on};
use crate::support::mouse_at;
use crate::view_tree::{at, frame_at, state};

const BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0));

fn showing_platform_menus() -> HostState {
    let mut state = state(Size::new(400.0, 300.0), 1.0);
    state.abilities.menus = Menus::Platform;
    state
}

fn below_a_button() -> MenuApp {
    open_on(MenuFrom::Control(BUTTON), showing_platform_menus(), false)
}

fn menu_requests(app: &mut MenuApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.retain(|request| {
        matches!(
            request,
            HostRequest::Service { .. } | HostRequest::CloseMenu(_)
        )
    });
    requests
}

fn menu_asked_for(app: &mut MenuApp) -> (RequestId, PlatformMenu) {
    let mut requests = menu_requests(app);
    assert_eq!(requests.len(), 1, "one menu is asked for: {requests:?}");
    match requests.pop() {
        Some(HostRequest::Service {
            id,
            service: ServiceRequest::ShowMenu(menu),
        }) => (id, menu),
        other => panic!("a menu is asked for, not {other:?}"),
    }
}

fn reply(app: &mut MenuApp, id: RequestId, result: ServiceResult) {
    app.handle_event(at(100, HostEventKind::ServiceReply { id, result }));
}

fn item(label: &str) -> PlatformMenuItem {
    PlatformMenuItem {
        label: label.to_owned(),
        second_line: None,
        checked: false,
        enabled: true,
        destructive: false,
    }
}

#[test]
fn a_menu_is_handed_to_a_host_that_shows_menus_as_the_app_describes_it_and_only_once() {
    let mut app = below_a_button();
    let (_, menu) = menu_asked_for(&mut app);

    assert_eq!(
        menu,
        PlatformMenu {
            label: "Fruit".to_owned(),
            entries: vec![
                PlatformMenuEntry::Item(PlatformMenuItem {
                    checked: true,
                    ..item("Apples")
                }),
                PlatformMenuEntry::Item(item("Apricots")),
                PlatformMenuEntry::Separator,
                PlatformMenuEntry::Item(PlatformMenuItem {
                    enabled: false,
                    ..item("Bananas")
                }),
                PlatformMenuEntry::Submenu {
                    label: "Berries".to_owned(),
                    entries: vec![
                        PlatformMenuEntry::Item(item("Blackberries")),
                        PlatformMenuEntry::Item(item("Blueberries")),
                    ],
                },
                PlatformMenuEntry::Separator,
                PlatformMenuEntry::Item(PlatformMenuItem {
                    destructive: true,
                    ..item("Throw Away")
                }),
            ],
            anchor: MenuAnchor::Control {
                rect: BUTTON,
                gap: 4.0,
            },
        }
    );
    app.handle_event(at(50, HostEventKind::Wake));
    app.draw_frame(frame_at(50));
    assert_eq!(menu_requests(&mut app), []);
}

#[test]
fn a_context_menu_is_handed_over_with_the_point_it_opens_at() {
    let mut app = open_on(
        MenuFrom::Point(Point::new(70.0, 90.0)),
        showing_platform_menus(),
        false,
    );

    assert_eq!(
        menu_asked_for(&mut app).1.anchor,
        MenuAnchor::Point(Point::new(70.0, 90.0))
    );
}

#[test]
fn a_context_menu_over_selected_text_says_so_to_the_platform() {
    let mut app = open_on(
        MenuFrom::PointOverText(Point::new(70.0, 90.0)),
        showing_platform_menus(),
        false,
    );

    assert_eq!(
        menu_asked_for(&mut app).1.anchor,
        MenuAnchor::PointOverText(Point::new(70.0, 90.0))
    );
}

#[test]
fn a_menu_from_text_is_the_kits_below_the_text_on_a_host_that_shows_menus_too() {
    let mut app = open_on(MenuFrom::Text(BUTTON), showing_platform_menus(), false);

    assert_eq!(menu_requests(&mut app), []);
    assert_eq!(app.hit_kind(Point::new(60.0, 30.0)), HitKind::Background);
    assert_eq!(app.hit_kind(Point::new(60.0, 70.0)), HitKind::Control);
}

fn draws_nothing(display_list: &DisplayList) -> bool {
    display_list.items().iter().all(|item| match item {
        DisplayItem::Group(group) => draws_nothing(&group.items),
        _ => false,
    })
}

#[test]
fn a_menu_the_platform_shows_is_not_drawn_or_described_and_lies_under_no_point() {
    let mut app = below_a_button();
    let while_open = app.draw_frame(frame_at(50)).display_list;

    assert!(
        described(&app)
            .iter()
            .all(|control| !matches!(control.role, Role::Menu | Role::MenuItem))
    );
    assert_eq!(app.hit_kind(Point::new(60.0, 70.0)), HitKind::Background);
    assert!(draws_nothing(&while_open));
}

#[test]
fn the_reply_chooses_an_item_by_its_place_a_submenu_s_items_counted_where_it_opens() {
    let mut app = below_a_button();
    let (id, _) = menu_asked_for(&mut app);

    reply(&mut app, id, ServiceResult::MenuClosed { chosen: Some(4) });

    assert_eq!(chosen(&app), "11");
    app.draw_frame(frame_at(100));
    assert_eq!(menu_requests(&mut app), []);
}

#[test]
fn a_menu_closed_with_nothing_chosen_closes_and_so_does_one_the_host_could_not_show() {
    for result in [
        ServiceResult::MenuClosed { chosen: None },
        ServiceResult::Failed(ServiceFailure::Unavailable),
    ] {
        let mut app = below_a_button();
        let (id, _) = menu_asked_for(&mut app);
        let taken_while_open = mouse_at(&mut app, 50, PointerPhase::Down, 300.0, 250.0);

        reply(&mut app, id, result);

        assert_eq!(chosen(&app), "nothing");
        assert_eq!(taken_while_open, EventOutcome::Handled);
        assert_eq!(
            mouse_at(&mut app, 120, PointerPhase::Down, 300.0, 250.0),
            EventOutcome::Ignored
        );
    }
}

#[test]
fn a_menu_whose_opener_closes_it_is_closed_by_the_host_and_its_late_reply_chooses_nothing() {
    let mut app = below_a_button();
    let (id, _) = menu_asked_for(&mut app);

    closed_from_outside(&mut app, 50);
    app.draw_frame(frame_at(50));

    assert_eq!(menu_requests(&mut app), [HostRequest::CloseMenu(id)]);
    reply(&mut app, id, ServiceResult::MenuClosed { chosen: Some(0) });
    assert_eq!(chosen(&app), "nothing");
}
