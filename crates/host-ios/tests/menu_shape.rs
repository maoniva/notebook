use geometry::{Point, Rect, Size};
use host_contract::{
    MenuAnchor, MenuPicture, Menus, PlatformMenuButton, PlatformMenuEntry, PlatformMenuItem,
};
use host_ios::{
    IOS_ABILITIES, MenuButtonPlace, MenuGroup, MenuLine, Placed, menu_button_place, menu_groups,
    spoken_label, symbol_name,
};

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

fn entry(label: &str) -> PlatformMenuEntry {
    PlatformMenuEntry::Item(item(label))
}

fn button(label: &str, short_label: &str) -> PlatformMenuButton {
    PlatformMenuButton {
        item: item(label),
        short_label: short_label.to_owned(),
    }
}

const fn line(place: usize, chosen: &PlatformMenuItem) -> MenuLine<'_> {
    MenuLine::Item(Placed { place, chosen })
}

#[test]
fn the_ios_host_shows_the_platform_s_menus_with_rows_of_buttons() {
    assert_eq!(IOS_ABILITIES.menus, Menus::PlatformWithButtonRows);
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
        entry("Written"),
        entry("Created"),
        PlatformMenuEntry::Separator,
        entry("Recently Deleted"),
    ];

    assert_eq!(
        menu_groups(&entries),
        [
            MenuGroup::Lines(vec![line(0, &item("Written")), line(1, &item("Created"))]),
            MenuGroup::Lines(vec![line(2, &item("Recently Deleted"))]),
        ]
    );
}

#[test]
fn a_line_with_nothing_on_one_side_of_it_parts_nothing() {
    let entries = [
        PlatformMenuEntry::Separator,
        entry("Written"),
        PlatformMenuEntry::Separator,
        PlatformMenuEntry::Separator,
        entry("Created"),
        PlatformMenuEntry::Separator,
    ];

    assert_eq!(
        menu_groups(&entries),
        [
            MenuGroup::Lines(vec![line(0, &item("Written"))]),
            MenuGroup::Lines(vec![line(1, &item("Created"))]),
        ]
    );
}

#[test]
fn a_row_of_buttons_is_at_the_top_and_each_place_is_the_one_the_app_lists() {
    let entries = [
        entry("Journal"),
        PlatformMenuEntry::Submenu {
            label: "Others".to_owned(),
            entries: vec![entry("Work")],
        },
        PlatformMenuEntry::Separator,
        PlatformMenuEntry::ButtonRow(vec![
            button("New Notebook…", "New"),
            button("Rename Notebook…", "Rename"),
        ]),
        entry("Help"),
    ];

    assert_eq!(
        menu_groups(&entries),
        [
            MenuGroup::ButtonRow(vec![
                Placed {
                    place: 2,
                    chosen: &button("New Notebook…", "New")
                },
                Placed {
                    place: 3,
                    chosen: &button("Rename Notebook…", "Rename")
                },
            ]),
            MenuGroup::Lines(vec![
                line(0, &item("Journal")),
                MenuLine::Submenu {
                    label: "Others",
                    groups: vec![MenuGroup::Lines(vec![line(1, &item("Work"))])],
                },
            ]),
            MenuGroup::Lines(vec![line(4, &item("Help"))]),
        ]
    );
}

#[test]
fn a_screen_reader_reads_a_button_s_whole_label_without_its_ellipsis() {
    assert_eq!(
        spoken_label(&button("New Notebook…", "New")),
        "New Notebook"
    );
}

#[test]
fn each_picture_is_a_symbol_of_the_system_s() {
    assert_eq!(
        [
            MenuPicture::Plus,
            MenuPicture::Pencil,
            MenuPicture::TrashCan
        ]
        .map(symbol_name),
        ["plus", "pencil", "trash"]
    );
}
