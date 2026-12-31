use drawing::DisplayList;
use geometry::{Point, Scale};
use host_contract::{Alerts, DayPickers, Frame, HostAbilities, HostPlatform, Menus, PointerPhase};
use host_test::{TestHost, ios_state, macos_desktop_state};
use interface_kit::DescribesControls;
use notebook_app::NotebookApp;
use notebook_test_support::{DrawnShape, drawn_items};

use crate::support::{
    WIDE_WINDOW, WINDOW, middle_of_control, mouse, new_test_folder, open_library_file,
    open_small_library, open_small_library_on, open_small_library_on_with, sidebars_open,
};

fn frame_of(display_list: &DisplayList) -> Frame {
    Frame {
        size: WINDOW,
        scale: Scale(1.0),
        display_list: display_list.clone(),
        sheet: None,
    }
}

fn narrowest_fill_at_the_left_edge(display_list: &DisplayList) -> Option<f32> {
    drawn_items(&frame_of(display_list))
        .iter()
        .filter(|item| matches!(item.shape, DrawnShape::Fill) && item.bounds.origin.x <= 0.0)
        .map(|item| item.bounds.origin.x + item.bounds.size.width)
        .min_by(f32::total_cmp)
}

fn text_starts(display_list: &DisplayList) -> Vec<f32> {
    drawn_items(&frame_of(display_list))
        .iter()
        .filter(|item| matches!(item.shape, DrawnShape::Text(_)))
        .map(|item| item.bounds.origin.x)
        .collect()
}

#[test]
fn the_app_warms_up_with_each_sidebar_sliding_open_wholly_open_and_sliding_shut_to_a_sliver_and_gone_the_notes_sidebar_first()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let notebook_view = [
        50.563_965, 104.668_46, 195.877_44, 282.7119, 53.311_523, 53.311_523, 52.863_28,
        52.896_484, 53.311_523,
    ];
    assert_eq!(
        text_starts(&host.force_frame().display_list.clone()),
        notebook_view
    );
    assert_eq!(views.len(), 31);
    let [notes_opening, notes_open, notes_closing, info_open] =
        [0, 3, 4, 13].map(|number| text_starts(&views[number]));
    assert_eq!(notes_opening, notebook_view);
    assert_eq!(
        notes_open[8..],
        [
            19.142_578, 18.537_11, 19.142_578, 18.537_11, 19.142_578, 18.537_11, 18.736_328,
            18.537_11, 74.736_33
        ]
    );
    assert_eq!(notes_closing[8..], [0.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(
        (
            narrowest_fill_at_the_left_edge(&views[9]),
            text_starts(&views[9])
        ),
        (
            Some(480.0),
            vec![
                300.563_96, 354.668_46, 445.877_44, 303.311_52, 303.311_52, 302.863_28, 302.896_48,
                303.311_52
            ]
        )
    );
    assert_eq!(
        [5, 6, 7, 8].map(|number| narrowest_fill_at_the_left_edge(&views[number])),
        [Some(8.0), Some(5.0), Some(1.0), Some(480.0)]
    );
    assert_eq!(info_open[..9], notebook_view);
    assert_eq!(info_open[9..], [266.5957, 320.5371, 266.8789, 320.5371]);
}

fn shadows(display_list: &DisplayList) -> Vec<DrawnShape> {
    drawn_items(&frame_of(display_list))
        .into_iter()
        .filter(|item| matches!(item.shape, DrawnShape::Shadow { .. }))
        .map(|item| item.shape)
        .collect()
}

#[test]
fn the_app_warms_up_with_the_note_list_filter_menu_and_then_a_note_dialog_over_the_open_notes_sidebar()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let controls_shadow = DrawnShape::Shadow {
        corner_radius: 18.0,
        drop: 6.0,
        blur_deviation: 16.0,
    };
    assert_eq!(views.len(), 31);
    assert_eq!(shadows(&views[3]), vec![controls_shadow; 3]);
    assert_eq!(
        [20, 21].map(|number| shadows(&views[number])[3..].to_vec()),
        [
            vec![DrawnShape::Shadow {
                corner_radius: 10.0,
                drop: 6.0,
                blur_deviation: 16.0
            }],
            vec![DrawnShape::Shadow {
                corner_radius: 14.0,
                drop: 0.0,
                blur_deviation: 10.0
            }]
        ]
    );
}

#[test]
fn the_app_warms_up_with_the_new_note_control_wholly_shown_and_then_fading() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let new_note_control_shadow = DrawnShape::Shadow {
        corner_radius: 18.0,
        drop: 6.0,
        blur_deviation: 16.0,
    };
    assert_eq!(views.len(), 31);
    assert_eq!(
        [22, 23].map(|number| shadows(&views[number])[3..].to_vec()),
        [
            vec![new_note_control_shadow.clone()],
            vec![new_note_control_shadow]
        ]
    );
}

const SMALLEST_CONTROL_SIDE: f32 = 20.0;

type ControlFill = (f32, f32, (u8, u8, u8));

fn control_fills(display_list: &DisplayList) -> Vec<ControlFill> {
    let mut fills: Vec<ControlFill> = drawn_items(&frame_of(display_list))
        .into_iter()
        .filter(|item| {
            matches!(item.shape, DrawnShape::RoundedRect { .. })
                && item.colour.alpha == u8::MAX
                && item.bounds.size.width >= SMALLEST_CONTROL_SIDE
                && item.bounds.size.height >= SMALLEST_CONTROL_SIDE
        })
        .map(|item| {
            (
                item.bounds.size.width,
                item.bounds.size.height,
                (item.colour.red, item.colour.green, item.colour.blue),
            )
        })
        .collect();
    fills.sort_by(|one, other| one.partial_cmp(other).expect("no fill is NaN"));
    fills.dedup();
    fills
}

fn bar_width_at_the_origin(display_list: &DisplayList) -> Option<f32> {
    drawn_items(&frame_of(display_list))
        .into_iter()
        .filter(|item| {
            matches!(item.shape, DrawnShape::RoundedRect { .. })
                && item.bounds.origin == Point::new(0.0, 0.0)
        })
        .map(|item| item.bounds.size.width)
        .max_by(f32::total_cmp)
}

fn bars_and_control_fills(views: &[DisplayList]) -> Vec<(Option<f32>, Vec<ControlFill>)> {
    views
        .iter()
        .map(|view| (bar_width_at_the_origin(view), control_fills(view)))
        .collect()
}

const HELD: (u8, u8, u8) = (223, 222, 219);
const ON: (u8, u8, u8) = (229, 228, 225);
const SEGMENT_TRACK: (u8, u8, u8) = (241, 240, 237);

#[test]
fn the_app_warms_up_with_each_look_of_the_new_note_control_and_then_of_the_costlier_toolbar_a_step_each()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let track = (90.0, 24.0, SEGMENT_TRACK);
    assert_eq!(views.len(), 31);
    assert_eq!(
        bars_and_control_fills(&views[22..28]),
        [
            (Some(36.0), vec![]),
            (Some(36.0), vec![]),
            (Some(36.0), vec![(26.0, 26.0, HELD)]),
            (Some(326.0), vec![(26.0, 26.0, ON), track]),
            (Some(228.0), vec![(26.0, 26.0, ON)]),
            (
                Some(326.0),
                vec![(26.0, 26.0, HELD), (26.0, 26.0, ON), track]
            ),
        ]
    );
}

#[test]
fn where_the_pointer_is_a_finger_the_app_warms_up_with_the_pulled_new_note_control_and_only_the_looks_a_finger_shows()
 {
    let (mut host, _library_folder) = open_small_library_on(ios_state(WINDOW));
    host.refresh();

    let views = host.warm_up();

    assert_eq!(views.len(), 28);
    assert_eq!(
        bars_and_control_fills(&views[22..26]),
        [
            (Some(36.0), vec![]),
            (Some(36.0), vec![(26.0, 26.0, ON)]),
            (Some(448.0), vec![(38.0, 38.0, ON)]),
            (Some(448.0), vec![(38.0, 38.0, ON), (58.0, 38.0, HELD)]),
        ]
    );
}

fn shadow_widths(display_list: &DisplayList) -> Vec<f32> {
    drawn_items(&frame_of(display_list))
        .into_iter()
        .filter(|item| matches!(item.shape, DrawnShape::Shadow { .. }))
        .map(|item| item.bounds.size.width)
        .collect()
}

#[test]
fn the_app_warms_up_with_the_search_button_half_grown_into_the_field_whatever_the_pointer() {
    for (state, view, widths_of_controls) in [
        (ios_state(WINDOW), 27, [218.0, 46.0, 160.0]),
        (macos_desktop_state(WINDOW), 29, [105.0, 36.0, 61.0]),
    ] {
        let (mut host, _library_folder) = open_small_library_on(state);
        host.refresh();

        let views = host.warm_up();

        let widths = shadow_widths(&views[view]);
        assert_eq!(widths[widths.len() - 3..], widths_of_controls);
    }
}

#[test]
fn warming_up_leaves_the_app_as_it_was() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    let before = host.force_frame().clone();
    let _requests_at_launch = host.take_requests();
    let notes_sidebar_before = host.app().notes_sidebar_place();

    let _views = host.warm_up();

    assert_eq!(host.take_requests(), Vec::new());
    assert_eq!(host.app().notes_sidebar_place(), notes_sidebar_before);
    assert_eq!(drawn_items(host.force_frame()), drawn_items(&before));
}

#[test]
fn each_view_of_the_warm_up_leaves_the_controls_described_as_before_it() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();
    let before = host.app().control_descriptions();
    let mut views_that_changed_them = Vec::new();

    let mut number = 0;
    let _views = host.warm_up_seeing_the_app_after_each_view(|app| {
        if app.control_descriptions() != before {
            views_that_changed_them.push(number);
        }
        number += 1;
    });

    assert_eq!((number, views_that_changed_them), (31, Vec::new()));
}

fn text_count(display_list: &DisplayList) -> usize {
    drawn_items(&frame_of(display_list))
        .iter()
        .filter(|item| matches!(item.shape, DrawnShape::Text(_)))
        .count()
}

#[test]
fn the_app_warms_up_with_the_toolbars_row_scrolled_by_a_control_and_by_part_of_one_and_then_the_written_days_calendar_last()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let behind = text_starts(&views[3]);
    let toolbar_labels: Vec<f32> = text_starts(&views[28])
        .into_iter()
        .filter(|start| !behind.contains(start))
        .collect();
    assert_eq!(views.len(), 31);
    assert_eq!(
        toolbar_labels,
        [
            90.230_47, 120.594_73, 146.230_47, 173.792_97, 214.526_37, 112.230_47, 142.594_73,
            168.230_47, 195.792_97
        ]
    );
    assert_eq!(text_count(&views[30]) - text_count(&views[13]), 41);
}

#[test]
fn a_library_not_read_warms_up_with_the_written_days_calendar_over_a_sample_notes_header() {
    let test_folder = new_test_folder();
    let mut host = open_library_file(test_folder.path(), WINDOW, |app| app);

    let views = host.warm_up();

    assert_eq!(views.len(), 31);
    assert_eq!(text_count(&views[30]) - text_count(&views[13]), 44);
}

#[test]
fn an_open_menu_of_the_platform_s_stays_through_a_warm_up_which_waits_until_it_closed() {
    let mut state = macos_desktop_state(WIDE_WINDOW);
    state.abilities.menus = Menus::Platform;
    for button in ["notebook switcher", "notes sidebar note list filter"] {
        let (mut host, _library_folder) = open_small_library_on_with(state.clone(), |app| {
            app.with_sidebars_at_first_launch(sidebars_open(true, false))
        });
        host.refresh();
        let middle = middle_of_control(&host, button);
        host.send_pointer(mouse(PointerPhase::Down, middle.x, middle.y));
        host.send_pointer(mouse(PointerPhase::Up, middle.x, middle.y));
        host.refresh();
        host.take_requests();
        assert!(host.platform_menu().is_some(), "{button} opens its menu");

        assert_eq!(host.warm_up(), []);
        assert_eq!(host.take_requests(), []);
        host.close_platform_menu();
        assert_eq!(host.warm_up().len(), 31);
    }
}

#[test]
fn a_warm_up_asks_for_no_alert_of_the_platform_s_and_waits_until_an_open_one_closed() {
    let mut state = macos_desktop_state(WIDE_WINDOW);
    state.abilities.menus = Menus::Platform;
    state.abilities.alerts = Alerts::Platform;
    let (mut host, _library_folder) = open_small_library_on_with(state, |app| {
        app.with_sidebars_at_first_launch(sidebars_open(true, false))
    });
    host.refresh();
    assert_eq!(host.warm_up().len(), 31);
    assert!(host.platform_alert().is_none());

    let middle = middle_of_control(&host, "notebook switcher");
    host.send_pointer(mouse(PointerPhase::Down, middle.x, middle.y));
    host.send_pointer(mouse(PointerPhase::Up, middle.x, middle.y));
    let new_notebook = place_of_menu_item(&host, "New Notebook…");
    host.choose_platform_menu_item(new_notebook);
    host.refresh();
    assert!(host.platform_alert().is_some());

    assert_eq!(host.warm_up(), []);
    assert!(host.platform_alert().is_some());
    host.press_platform_alert_button(0);
    assert_eq!(host.warm_up().len(), 31);
}

#[test]
fn a_warm_up_waits_until_an_open_day_picker_of_the_platform_s_closed() {
    let mut state = macos_desktop_state(WIDE_WINDOW);
    state.abilities = HostAbilities {
        menus: Menus::Platform,
        day_pickers: DayPickers::Platform,
        host_platform: HostPlatform::Ios,
        ..state.abilities
    };
    let (mut host, _library_folder) = open_small_library_on_with(state, |app| {
        app.with_sidebars_at_first_launch(sidebars_open(false, true))
    });
    host.refresh();
    let middle = middle_of_control(&host, "note actions button");
    host.send_pointer(mouse(PointerPhase::Down, middle.x, middle.y));
    host.send_pointer(mouse(PointerPhase::Up, middle.x, middle.y));
    let set_written_date = place_of_menu_item(&host, "Set Written Date");
    host.choose_platform_menu_item(set_written_date);
    host.refresh();
    assert!(host.platform_day_picker().is_some());

    assert_eq!(host.warm_up(), []);
    assert!(host.platform_day_picker().is_some());
    host.give_up_platform_day_picker();
    assert_eq!(host.warm_up().len(), 31);
}

fn place_of_menu_item(host: &TestHost<NotebookApp>, label: &str) -> usize {
    let menu = host.platform_menu().expect("a menu is open");
    menu.items()
        .iter()
        .position(|item| item.label == label)
        .expect("the menu has the item")
}
