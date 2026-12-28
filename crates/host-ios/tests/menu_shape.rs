use geometry::{Point, Rect, Size};
use host_contract::{MenuAnchor, Menus, PlatformMenuEntry, PlatformMenuItem};
use host_ios::{IOS_ABILITIES, MenuButtonPlace, entries_between_lines, menu_button_place};

fn item(label: &str) -> PlatformMenuEntry {
    PlatformMenuEntry::Item(PlatformMenuItem {
        label: label.to_owned(),
        second_line: None,
        checked: false,
        enabled: true,
        destructive: false,
    })
}

#[test]
fn the_ios_host_shows_the_platform_s_menus() {
    assert_eq!(IOS_ABILITIES.menus, Menus::Platform);
}

#[test]
fn the_button_a_menu_opens_from_covers_its_control() {
    let control = Rect::new(Point::new(346.0, 74.0), Size::new(44.0, 44.0));

    assert_eq!(
        menu_button_place(MenuAnchor::Control {
            rect: control,
            gap: 6.0
        }),
        MenuButtonPlace::InAppArea(control)
    );
}

#[test]
fn the_button_of_a_menu_in_the_sheet_covers_its_control_there() {
    assert_eq!(
        menu_button_place(MenuAnchor::Control {
            rect: Rect::new(Point::new(207.0, 8234.0), Size::new(163.0, 36.0)),
            gap: 6.0
        }),
        MenuButtonPlace::InSheet(Rect::new(Point::new(207.0, 42.0), Size::new(163.0, 36.0)))
    );
}

#[test]
fn the_button_a_menu_opens_from_is_2_points_wide_around_a_point() {
    assert_eq!(
        menu_button_place(MenuAnchor::Point(Point::new(150.0, 320.0))),
        MenuButtonPlace::InAppArea(Rect::new(Point::new(149.0, 319.0), Size::new(2.0, 2.0)))
    );
}

#[test]
fn the_entries_of_a_menu_are_parted_at_its_lines() {
    let entries = [
        item("Written"),
        item("Created"),
        PlatformMenuEntry::Separator,
        item("Recently Deleted"),
    ];

    assert_eq!(
        entries_between_lines(&entries),
        [
            &[item("Written"), item("Created")][..],
            &[item("Recently Deleted")][..]
        ]
    );
}

#[test]
fn a_line_with_nothing_on_one_side_of_it_parts_nothing() {
    let entries = [
        PlatformMenuEntry::Separator,
        item("Written"),
        PlatformMenuEntry::Separator,
        PlatformMenuEntry::Separator,
        item("Created"),
        PlatformMenuEntry::Separator,
    ];

    assert_eq!(
        entries_between_lines(&entries),
        [&[item("Written")][..], &[item("Created")][..]]
    );
}
