use geometry::{Point, Rect, Size};
use host_contract::{KeyState, ModifierKey, Modifiers};
use interface_kit::{DescribesControls, Role};
use notebook_editor::OpenSidebars;

use crate::support::{character_key, open_small_library_on, open_small_library_with};

const WIDE_WINDOW: Size = Size::new(1200.0, 700.0);
const PHONE_SCREEN: Size = Size::new(390.0, 844.0);

fn described_controls_in_order(descriptions: &interface_kit::ControlDescriptions) -> Vec<String> {
    let mut controls: Vec<String> = Vec::new();
    for description in descriptions.as_slice() {
        let control = description.id.control.to_owned();
        if controls.last() != Some(&control) {
            controls.push(control);
        }
    }
    controls
}

#[test]
fn the_screen_beside_the_sidebars_is_described_in_tree_order_with_each_control_once() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: true,
        })
    });
    host.set_window_focus(true);
    host.refresh();

    let descriptions = host.app().control_descriptions();
    assert_each_control_once(&descriptions);
    assert_eq!(
        described_controls_in_order(&descriptions),
        vec![
            "notebook view",
            "notes sidebar",
            "notes sidebar button",
            "info sidebar",
            "info sidebar button",
            "notes sidebar note order",
            "notes sidebar new note",
            "search field",
            "note list",
            "notebook switcher",
            "note header",
        ]
    );
}

fn assert_each_control_once(descriptions: &interface_kit::ControlDescriptions) {
    let ids: Vec<_> = descriptions
        .as_slice()
        .iter()
        .map(|description| description.id)
        .collect();
    for (place, id) in ids.iter().enumerate() {
        assert!(
            !ids[..place].contains(id),
            "the control `{}` part {} is described twice",
            id.control,
            id.part
        );
    }
}

#[test]
fn the_strip_in_an_unfocused_window_is_described_in_tree_order_with_the_notebook_view_plain() {
    let (mut host, _library_folder) = open_small_library_on(host_test::ios_state(PHONE_SCREEN));
    host.refresh();
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(character_key(
            "1",
            Modifiers::NONE.with(ModifierKey::Command),
            state,
        ));
    }
    host.advance_time(std::time::Duration::from_secs(2));
    host.refresh();

    let descriptions = host.app().control_descriptions();
    assert_each_control_once(&descriptions);
    assert_eq!(
        described_controls_in_order(&descriptions),
        vec![
            "notebook view",
            "notes sidebar",
            "notes sidebar note order",
            "notes sidebar new note",
            "search field",
            "note list",
            "notebook switcher",
        ]
    );
    let notebook_view = descriptions
        .as_slice()
        .iter()
        .find(|description| description.id.control == "notebook view")
        .expect("the notebook view is described");
    assert_eq!(notebook_view.states, interface_kit::ControlStates::NONE);
}

#[test]
fn the_strip_describes_a_sidebar_as_a_group_where_it_shows_and_not_at_all_out_of_sight() {
    let (mut host, _library_folder) = open_small_library_on(host_test::ios_state(PHONE_SCREEN));
    host.refresh();
    let groups =
        |host: &host_test::TestHost<notebook_app::NotebookApp>| -> Vec<(String, String, Rect)> {
            host.app()
                .control_descriptions()
                .as_slice()
                .iter()
                .filter(|description| {
                    description.role == Role::Group && description.label.ends_with("Sidebar")
                })
                .map(|description| {
                    (
                        description.id.control.to_owned(),
                        description.label.clone(),
                        description.rect,
                    )
                })
                .collect()
        };
    assert_eq!(groups(&host), []);

    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(character_key(
            "1",
            Modifiers::NONE.with(ModifierKey::Command),
            state,
        ));
    }
    host.advance_time(std::time::Duration::from_secs(2));
    host.refresh();

    assert_eq!(
        groups(&host),
        [(
            "notes sidebar".to_owned(),
            "Notes Sidebar".to_owned(),
            Rect::new(Point::new(0.0, 0.0), PHONE_SCREEN)
        )]
    );
}
