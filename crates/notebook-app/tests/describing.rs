use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::{KeyState, ModifierKey, Modifiers};
use host_test::TestHost;
use interface_kit::{ControlId, DescribesControls, Role};
use notebook_app::NotebookApp;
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
            "notes sidebar button",
            "info sidebar button",
            "notes sidebar",
            "notes sidebar note order",
            "notes sidebar new note",
            "search field",
            "note list",
            "notebook switcher",
            "info sidebar",
            "note header",
            "note header first line",
            "note header second line",
            "note actions button",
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
    press_command_with(&mut host, "1");
    host.advance_time(Duration::from_secs(2));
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

fn press_command_with(host: &mut TestHost<NotebookApp>, digit: &str) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(character_key(
            digit,
            Modifiers::NONE.with(ModifierKey::Command),
            state,
        ));
    }
}

fn press_control_with(host: &mut TestHost<NotebookApp>, digit: &str) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(character_key(
            digit,
            Modifiers::NONE.with(ModifierKey::Control),
            state,
        ));
    }
}

fn note_header_rect(host: &TestHost<NotebookApp>) -> Option<Rect> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id.control == "note header")
        .map(|description| description.rect)
}

fn sidebar_groups(
    host: &TestHost<NotebookApp>,
) -> Vec<(ControlId, Option<ControlId>, String, Rect)> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| {
            description.role == Role::Group && description.label.ends_with("Sidebar")
        })
        .map(|description| {
            (
                description.id,
                description.parent,
                description.label.clone(),
                description.rect,
            )
        })
        .collect()
}

const fn rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 844.0))
}

#[test]
fn the_strip_describes_the_notes_sidebar_as_a_group_where_it_shows_and_not_at_all_out_of_sight() {
    let (mut host, _library_folder) = open_small_library_on(host_test::ios_state(PHONE_SCREEN));
    host.refresh();
    assert_eq!(sidebar_groups(&host), []);

    press_command_with(&mut host, "1");
    host.advance_time(Duration::from_millis(50));
    host.refresh();
    assert_eq!(
        sidebar_groups(&host),
        [(
            ControlId::new("notes sidebar", 0),
            None,
            "Notes Sidebar".to_owned(),
            rect(0.0, 89.0)
        )]
    );

    host.advance_time(Duration::from_secs(2));
    host.refresh();
    assert_eq!(
        sidebar_groups(&host),
        [(
            ControlId::new("notes sidebar", 0),
            None,
            "Notes Sidebar".to_owned(),
            rect(0.0, 390.0)
        )]
    );
}

#[test]
fn the_strip_describes_the_info_sidebar_as_a_group_where_it_shows() {
    let (mut host, _library_folder) = open_small_library_on(host_test::ios_state(PHONE_SCREEN));
    host.refresh();
    press_command_with(&mut host, "2");
    host.advance_time(Duration::from_secs(2));
    host.refresh();
    assert_eq!(
        sidebar_groups(&host),
        [(
            ControlId::new("info sidebar", 0),
            None,
            "Info Sidebar".to_owned(),
            rect(156.0, 234.0)
        )]
    );
}

const fn desktop_rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 700.0))
}

#[test]
fn the_desktop_describes_each_sidebar_and_the_info_sidebar_s_header_where_they_show_as_they_slide_shut()
 {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: true,
        })
    });
    host.refresh();
    assert_eq!(
        sidebar_groups(&host),
        [
            (
                ControlId::new("notes sidebar", 0),
                None,
                "Notes Sidebar".to_owned(),
                desktop_rect(0.0, 250.0)
            ),
            (
                ControlId::new("info sidebar", 0),
                None,
                "Info Sidebar".to_owned(),
                desktop_rect(970.0, 230.0)
            )
        ]
    );
    assert_eq!(
        note_header_rect(&host),
        Some(Rect::new(Point::new(970.0, 54.0), Size::new(230.0, 44.0)))
    );

    press_control_with(&mut host, "1");
    press_control_with(&mut host, "2");
    host.advance_time(Duration::from_millis(100));
    host.refresh();
    assert_eq!(
        sidebar_groups(&host),
        [
            (
                ControlId::new("notes sidebar", 0),
                None,
                "Notes Sidebar".to_owned(),
                desktop_rect(0.0, 89.0)
            ),
            (
                ControlId::new("info sidebar", 0),
                None,
                "Info Sidebar".to_owned(),
                desktop_rect(1118.0, 82.0)
            )
        ]
    );
    assert_eq!(
        note_header_rect(&host),
        Some(Rect::new(Point::new(1118.0, 54.0), Size::new(82.0, 44.0)))
    );

    host.advance_time(Duration::from_secs(1));
    host.refresh();
    assert_eq!(sidebar_groups(&host), []);
}
