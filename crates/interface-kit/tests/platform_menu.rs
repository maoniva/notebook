use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, HostRequest, HostState, MenuAnchor, MenuPicture,
    Menus, PlatformMenu, PlatformMenuButton, PlatformMenuEntry, PlatformMenuItem, PointerPhase,
    RequestId, ServiceFailure, ServiceRequest, ServiceResult,
};
use interface_kit::{
    MENU_VERSIONS, MenuButton, MenuFrom, MenuItem, Role, Version, VersionOnEachPlatform,
};

use crate::menu::{
    MenuApp, chosen, closed_from_outside, described, open_holding, open_on, open_wanting,
};
use crate::support::{
    able_ios_host, able_macos_host, draws_nothing, mouse_at, showing_platform_menus,
};
use crate::view_tree::{at, frame_at, state};

const APP_AREA: Size = Size::new(400.0, 300.0);
const BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0));

fn showing_button_rows() -> HostState {
    let mut state = showing_platform_menus(APP_AREA);
    state.abilities.menus = Menus::PlatformWithButtonRows;
    state
}

fn below_a_button() -> MenuApp {
    open_on(
        MenuFrom::Control(BUTTON),
        showing_platform_menus(APP_AREA),
        false,
    )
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
        picture: None,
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
        showing_platform_menus(APP_AREA),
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
        showing_platform_menus(APP_AREA),
        false,
    );

    assert_eq!(
        menu_asked_for(&mut app).1.anchor,
        MenuAnchor::PointOverText(Point::new(70.0, 90.0))
    );
}

#[test]
fn a_context_menu_over_a_word_is_the_platforms_at_the_point_and_the_kits_below_the_word() {
    let over_a_word = MenuFrom::PointOverWord {
        point: Point::new(70.0, 30.0),
        word: BUTTON,
    };

    let mut the_platforms = open_on(over_a_word, showing_platform_menus(APP_AREA), false);
    assert_eq!(
        menu_asked_for(&mut the_platforms).1.anchor,
        MenuAnchor::PointOverText(Point::new(70.0, 30.0))
    );

    let mut the_kits = open_on(over_a_word, state(APP_AREA, 1.0), false);
    assert_eq!(menu_requests(&mut the_kits), []);
    assert_eq!(
        the_kits.hit_kind(Point::new(60.0, 30.0)),
        HitKind::Background
    );
    assert_eq!(the_kits.hit_kind(Point::new(60.0, 70.0)), HitKind::Control);
}

#[test]
fn a_use_that_wants_our_menu_on_ios_draws_it_there_and_leaves_the_mac_the_platforms() {
    let ours_on_ios = VersionOnEachPlatform {
        ios: Version::Drawn,
        ..MENU_VERSIONS
    };
    let opened_on = |host_state| {
        open_wanting(
            ours_on_ios,
            vec![MenuItem::item(1, "Apples")],
            MenuFrom::Control(BUTTON),
            host_state,
            false,
        )
    };

    let mut on_ios = opened_on(able_ios_host());
    assert_eq!(menu_requests(&mut on_ios), []);
    assert_eq!(on_ios.hit_kind(Point::new(60.0, 60.0)), HitKind::Control);

    let mut on_macos = opened_on(able_macos_host());
    assert_eq!(menu_asked_for(&mut on_macos).1.label, "Fruit");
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

fn with_buttons() -> Vec<MenuItem<u32>> {
    vec![
        MenuItem::item(1, "Apples"),
        MenuItem::Section,
        MenuItem::item(2, "Pick Fruit…")
            .with_picture(MenuPicture::Plus)
            .as_button(MenuButton::new("Pick")),
        MenuItem::item(3, "Throw Fruit Away…")
            .with_picture(MenuPicture::TrashCan)
            .as_button(
                MenuButton::new("Throw")
                    .destructive_in_a_row()
                    .left_out_of_a_list(),
            )
            .enabled(false),
        MenuItem::item(4, "Wash Fruit…").as_button(MenuButton::new("Wash")),
        MenuItem::Section,
        MenuItem::item(5, "Pears"),
    ]
}

fn holding_buttons(host_state: HostState) -> MenuApp {
    open_holding(with_buttons(), MenuFrom::Control(BUTTON), host_state, false)
}

#[test]
fn buttons_next_to_each_other_are_one_row_on_a_host_whose_menus_have_rows() {
    let mut app = holding_buttons(showing_button_rows());
    let (id, menu) = menu_asked_for(&mut app);

    assert_eq!(
        menu.entries,
        [
            PlatformMenuEntry::Item(item("Apples")),
            PlatformMenuEntry::Separator,
            PlatformMenuEntry::ButtonRow(vec![
                PlatformMenuButton {
                    item: PlatformMenuItem {
                        picture: Some(MenuPicture::Plus),
                        ..item("Pick Fruit…")
                    },
                    short_label: "Pick".to_owned(),
                },
                PlatformMenuButton {
                    item: PlatformMenuItem {
                        picture: Some(MenuPicture::TrashCan),
                        enabled: false,
                        destructive: true,
                        ..item("Throw Fruit Away…")
                    },
                    short_label: "Throw".to_owned(),
                },
                PlatformMenuButton {
                    item: item("Wash Fruit…"),
                    short_label: "Wash".to_owned(),
                },
            ]),
            PlatformMenuEntry::Separator,
            PlatformMenuEntry::Item(item("Pears")),
        ]
    );
    reply(&mut app, id, ServiceResult::MenuClosed { chosen: Some(3) });
    assert_eq!(chosen(&app), "4");
}

#[test]
fn buttons_are_a_list_with_their_pictures_on_a_platform_whose_menus_have_no_rows() {
    let mut app = holding_buttons(showing_platform_menus(APP_AREA));
    let (id, menu) = menu_asked_for(&mut app);

    assert_eq!(
        menu.entries,
        [
            PlatformMenuEntry::Item(item("Apples")),
            PlatformMenuEntry::Separator,
            PlatformMenuEntry::Item(PlatformMenuItem {
                picture: Some(MenuPicture::Plus),
                ..item("Pick Fruit…")
            }),
            PlatformMenuEntry::Item(item("Wash Fruit…")),
            PlatformMenuEntry::Separator,
            PlatformMenuEntry::Item(item("Pears")),
        ]
    );
    reply(&mut app, id, ServiceResult::MenuClosed { chosen: Some(2) });
    assert_eq!(chosen(&app), "4");
}

#[test]
fn buttons_are_a_list_in_the_menu_the_kit_draws() {
    let app = holding_buttons(state(Size::new(400.0, 300.0), 1.0));

    let labels: Vec<String> = described(&app)
        .into_iter()
        .filter(|control| control.role == Role::MenuItem)
        .map(|control| control.label)
        .collect();

    assert_eq!(labels, ["Apples", "Pick Fruit…", "Wash Fruit…", "Pears"]);
}

#[test]
fn a_destructive_item_is_destructive_in_a_row_too() {
    let throw_away = MenuItem::item(1, "Throw Away")
        .destructive()
        .as_button(MenuButton::new("Throw"));
    let mut app = open_holding(
        vec![throw_away],
        MenuFrom::Control(BUTTON),
        showing_button_rows(),
        false,
    );

    assert_eq!(
        menu_asked_for(&mut app).1.entries,
        [PlatformMenuEntry::ButtonRow(vec![PlatformMenuButton {
            item: PlatformMenuItem {
                destructive: true,
                ..item("Throw Away")
            },
            short_label: "Throw".to_owned(),
        }])]
    );
}
