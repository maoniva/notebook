use drawing::DisplayList;
use geometry::Scale;
use host_contract::Frame;
use notebook_test_support::{DrawnShape, drawn_items};

use crate::support::{WINDOW, open_small_library};

fn frame_of(display_list: &DisplayList) -> Frame {
    Frame {
        size: WINDOW,
        scale: Scale(1.0),
        display_list: display_list.clone(),
        paste_control: None,
        over_selection: DisplayList::new(),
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
    assert_eq!(views.len(), 26);
    let [notes_opening, notes_open, notes_closing, info_open] =
        [0, 3, 4, 13].map(|number| text_starts(&views[number]));
    assert_eq!(notes_opening, notebook_view);
    assert_eq!(
        notes_open[8..],
        [
            19.142_578, 18.537_11, 19.142_578, 18.537_11, 19.142_578, 18.537_11, 18.736_328,
            18.537_11, 24.679_688, 165.152_34, 38.736_33
        ]
    );
    assert_eq!(notes_closing[8..], [0.0, 0.0, 0.0, 0.0, 0.0, 76.0479]);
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
        [
            Some(8.345_92),
            Some(4.658_181),
            Some(1.460_796),
            Some(0.418_563_84)
        ]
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
fn the_app_warms_up_with_the_note_order_menu_and_then_a_note_dialog_over_the_open_notes_sidebar_last()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let sidebar_shadow = DrawnShape::Shadow {
        corner_radius: 14.0,
        drop: 6.0,
        blur_deviation: 16.0,
    };
    assert_eq!(views.len(), 26);
    assert_eq!(shadows(&views[3]), [sidebar_shadow.clone(), sidebar_shadow]);
    assert_eq!(
        [20, 21].map(|number| shadows(&views[number])[2..].to_vec()),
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
fn the_app_warms_up_with_the_new_note_control_wholly_shown_and_fading() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    assert_eq!(views.len(), 26);
    assert_eq!(
        shadows(&views[22])[2..],
        [
            DrawnShape::Shadow {
                corner_radius: 18.0,
                drop: 6.0,
                blur_deviation: 16.0
            },
            DrawnShape::Shadow {
                corner_radius: 18.0,
                drop: 6.0,
                blur_deviation: 16.0
            }
        ]
    );
}

fn control_fills(display_list: &DisplayList) -> Vec<(u8, u8, u8)> {
    let mut fills: Vec<(u8, u8, u8)> = drawn_items(&frame_of(display_list))
        .into_iter()
        .filter(|item| {
            matches!(item.shape, DrawnShape::RoundedRect { corner_radius } if (12.0..=13.0).contains(&corner_radius))
        })
        .map(|item| (item.colour.red, item.colour.green, item.colour.blue))
        .collect();
    fills.sort_unstable();
    fills.dedup();
    fills
}

#[test]
fn the_app_warms_up_with_the_toolbar_and_the_new_note_control_hovered_held_and_on() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let views = host.warm_up();

    let held = (223, 222, 219);
    let on = (229, 228, 225);
    let hovered = (241, 240, 237);
    assert_eq!(views.len(), 26);
    assert_eq!(control_fills(&views[22]), []);
    assert_eq!(control_fills(&views[23]), [held, on, hovered]);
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
    let toolbar_labels: Vec<f32> = text_starts(&views[24])
        .into_iter()
        .filter(|start| !behind.contains(start))
        .collect();
    assert_eq!(views.len(), 26);
    assert_eq!(
        toolbar_labels,
        [
            90.230_47, 120.594_73, 146.230_47, 173.792_97, 214.526_37, 112.230_47, 142.594_73,
            168.230_47, 195.792_97
        ]
    );
    assert_eq!(text_count(&views[25]) - text_count(&views[3]), 40);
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
    assert_eq!(*host.force_frame(), before);
}
