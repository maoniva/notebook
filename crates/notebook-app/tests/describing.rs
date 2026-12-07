use geometry::Size;
use interface_kit::DescribesControls;
use notebook_editor::OpenSidebars;

use crate::support::open_small_library_with;

const WIDE_WINDOW: Size = Size::new(1200.0, 700.0);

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
fn the_screen_is_described_in_the_order_the_focus_moves_in_with_each_control_once() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: true,
        })
    });
    host.set_window_focus(true);
    host.refresh();

    let descriptions = host.app().control_descriptions();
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
