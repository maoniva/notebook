use host_contract::{MenuPicture, PlatformMenuButton, PlatformMenuEntry, PlatformMenuItem};
use host_macos::pictures_in_menu;

fn item(label: &str, picture: Option<MenuPicture>) -> PlatformMenuItem {
    PlatformMenuItem {
        label: label.to_owned(),
        second_line: None,
        picture,
        checked: false,
        enabled: true,
        destructive: false,
    }
}

fn line(label: &str, picture: Option<MenuPicture>) -> PlatformMenuEntry {
    PlatformMenuEntry::Item(item(label, picture))
}

#[test]
fn the_pictures_of_a_menu_are_those_of_its_own_lines_top_to_bottom() {
    let entries = [
        line("Journal", None),
        PlatformMenuEntry::Separator,
        line("New Notebook…", Some(MenuPicture::Plus)),
        PlatformMenuEntry::ButtonRow(vec![PlatformMenuButton {
            item: item("Rename Notebook…", Some(MenuPicture::Pencil)),
            short_label: "Rename".to_owned(),
        }]),
    ];

    assert_eq!(
        pictures_in_menu(&entries),
        [MenuPicture::Plus, MenuPicture::Pencil]
    );
}

#[test]
fn a_menu_has_no_pictures_for_those_in_its_submenu() {
    let entries = [
        line("Journal", None),
        PlatformMenuEntry::Submenu {
            label: "More".to_owned(),
            entries: vec![line("Delete Notebook…", Some(MenuPicture::TrashCan))],
        },
    ];

    assert_eq!(pictures_in_menu(&entries), []);
}
