use host_driving::scroll_trace::{
    AwaitedMenuWindow, MenuInput, MenuMoment, MenuOpening, MenuOpenings, MenuOpeningsReport,
    ScrollInputStep, ScrollTrace, ScrollTraceEntry, named_scroll,
};

const TWO_OPENINGS: &str = "\
refresh 0.000 every 10.000
refresh 10.000 every 10.000
menu 12.000 asked
refresh 50.000 every 10.000
menu 52.000 shown
refresh 60.000 every 10.000
menu 61.000 dismissed
refresh 70.000 every 10.000
refresh 90.000 every 10.000
menu 91.000 gone
refresh 100.000 every 10.000
menu 101.000 asked
refresh 110.000 every 10.000
menu 111.000 shown
refresh 120.000 every 10.000
menu 121.000 dismissed
refresh 130.000 every 10.000
menu 131.000 gone
";

fn trace(text: &str) -> ScrollTrace {
    ScrollTrace::from_text(text).expect("the trace is readable")
}

#[test]
fn a_trace_reads_back_each_moment_of_a_menu() {
    let text = "\
menu 1.000 asked
menu 2.500 shown
menu 3.000 dismissed
menu 4.000 gone
";

    let read = trace(text);

    assert_eq!(
        read.entries,
        [
            (1.0, MenuMoment::Asked),
            (2.5, MenuMoment::Shown),
            (3.0, MenuMoment::Dismissed),
            (4.0, MenuMoment::Gone),
        ]
        .map(|(at_ms, moment)| ScrollTraceEntry::Menu { at_ms, moment })
    );
    assert_eq!(read.to_text(), text);
    assert_eq!(
        ScrollTrace::from_text("menu 1.000 opened").map_err(|error| error.to_string()),
        Err("line 1 of the scroll trace cannot be read: menu 1.000 opened".to_owned())
    );
}

#[test]
fn each_opening_says_how_long_its_menu_took_to_show_and_to_go_and_the_refreshes_missed_meanwhile() {
    let openings = MenuOpenings::of(&trace(TWO_OPENINGS));

    assert_eq!(
        openings,
        MenuOpenings {
            openings: vec![
                MenuOpening {
                    shown_after_ms: Some(40.0),
                    refreshes_missed_opening: 3,
                    gone_after_ms: Some(30.0),
                    refreshes_missed_closing: 1,
                },
                MenuOpening {
                    shown_after_ms: Some(10.0),
                    refreshes_missed_opening: 0,
                    gone_after_ms: Some(10.0),
                    refreshes_missed_closing: 0,
                },
            ],
            refreshes_at_rest: 2,
            refreshes_missed_at_rest: 0,
        }
    );
}

#[test]
fn moments_a_second_thread_recorded_late_are_put_in_their_order() {
    let openings = MenuOpenings::of(&trace(
        "\
menu 12.000 asked
menu 61.000 dismissed
menu 52.000 shown
menu 70.000 gone
",
    ));

    assert_eq!(openings.openings[0].shown_after_ms, Some(40.0));
    assert_eq!(openings.openings[0].gone_after_ms, Some(9.0));
}

#[test]
fn a_menu_that_never_showed_or_never_went_says_so() {
    let openings = MenuOpenings::of(&trace("menu 12.000 asked\nmenu 61.000 dismissed\n"));

    assert_eq!(
        openings.openings,
        [MenuOpening {
            shown_after_ms: None,
            refreshes_missed_opening: 0,
            gone_after_ms: None,
            refreshes_missed_closing: 0,
        }]
    );
}

#[test]
fn a_menu_seen_gone_twice_went_the_first_time() {
    let openings = MenuOpenings::of(&trace(
        "\
menu 12.000 asked
menu 52.000 shown
menu 61.000 dismissed
menu 70.000 gone
menu 90.000 gone
",
    ));

    assert_eq!(openings.openings[0].gone_after_ms, Some(9.0));
}

#[test]
fn a_menu_that_never_showed_is_not_said_to_have_gone() {
    let openings = MenuOpenings::of(&trace(
        "\
menu 12.000 asked
menu 61.000 dismissed
menu 62.000 gone
",
    ));

    assert_eq!(openings.openings[0].gone_after_ms, None);
}

#[test]
fn a_menu_s_window_is_seen_to_go_only_after_it_was_seen_to_show() {
    let mut awaited = AwaitedMenuWindow::default();
    assert!(!awaited.waits());

    awaited.input_given(MenuInput::Asked);
    assert_eq!(awaited.looked(Some(false)), None);
    assert_eq!(awaited.looked(Some(true)), Some(MenuMoment::Shown));
    assert!(!awaited.waits());

    awaited.input_given(MenuInput::Dismissed);
    assert_eq!(awaited.looked(Some(true)), None);
    assert_eq!(awaited.looked(Some(false)), Some(MenuMoment::Gone));
    assert!(!awaited.waits());
}

#[test]
fn a_menu_dismissed_before_its_window_was_seen_is_waited_for_no_longer() {
    let mut awaited = AwaitedMenuWindow::default();
    awaited.input_given(MenuInput::Asked);
    awaited.looked(Some(false));

    awaited.input_given(MenuInput::Dismissed);

    assert!(!awaited.waits());
    assert_eq!(awaited.looked(Some(false)), None);
}

#[test]
fn the_window_of_an_earlier_menu_that_still_shows_is_not_taken_for_the_next() {
    let mut awaited = AwaitedMenuWindow::default();
    awaited.input_given(MenuInput::Asked);
    awaited.looked(Some(true));
    awaited.input_given(MenuInput::Dismissed);
    awaited.looked(Some(true));

    awaited.input_given(MenuInput::Asked);

    assert_eq!(awaited.looked(Some(true)), None);
    assert_eq!(awaited.looked(Some(false)), None);
    assert_eq!(awaited.looked(Some(true)), Some(MenuMoment::Shown));
}

#[test]
fn a_refresh_is_missed_when_the_next_comes_two_thirds_of_one_late() {
    let missed = |second_refresh: &str| {
        MenuOpenings::of(&trace(&format!(
            "refresh 0.000 every 10.000\nrefresh {second_refresh} every 10.000\n"
        )))
        .refreshes_missed_at_rest
    };

    assert_eq!(missed("16.000"), 0);
    assert_eq!(missed("17.000"), 1);
    assert_eq!(missed("26.000"), 1);
    assert_eq!(missed("27.000"), 2);
}

#[test]
fn a_look_that_failed_sees_no_menu_go() {
    let mut awaited = AwaitedMenuWindow::default();
    awaited.input_given(MenuInput::Asked);
    awaited.looked(Some(true));
    awaited.input_given(MenuInput::Dismissed);

    assert_eq!(awaited.looked(None), None);
    assert!(awaited.waits());
}

#[test]
fn the_menu_openings_run_opens_and_dismisses_the_menu_eleven_times() {
    let run = named_scroll("menu-openings").expect("the menu openings are a named run");

    let inputs: Vec<ScrollInputStep> = run
        .into_iter()
        .filter(|step| *step != ScrollInputStep::Rest)
        .collect();
    assert_eq!(inputs.len(), 22);
    assert!(inputs.chunks(2).all(|pair| pair
        == [
            ScrollInputStep::MenuButtonClick,
            ScrollInputStep::MenuDismissal
        ]));
}

const fn opening(
    shown_after_ms: Option<f64>,
    refreshes_missed_opening: usize,
    gone_after_ms: Option<f64>,
    refreshes_missed_closing: usize,
) -> MenuOpening {
    MenuOpening {
        shown_after_ms,
        refreshes_missed_opening,
        gone_after_ms,
        refreshes_missed_closing,
    }
}

#[test]
fn a_report_of_several_traces_keeps_the_first_opening_of_each_apart_from_the_later_ones() {
    let report = MenuOpeningsReport::of(&[
        MenuOpenings {
            openings: vec![
                opening(Some(90.0), 4, Some(20.0), 0),
                opening(Some(10.0), 1, Some(30.0), 1),
                opening(Some(14.0), 0, Some(31.0), 0),
            ],
            refreshes_at_rest: 180,
            refreshes_missed_at_rest: 1,
        },
        MenuOpenings {
            openings: vec![
                opening(Some(70.0), 5, Some(22.0), 2),
                opening(Some(12.0), 2, None, 0),
                opening(None, 0, Some(35.0), 0),
            ],
            refreshes_at_rest: 181,
            refreshes_missed_at_rest: 0,
        },
    ]);

    assert_eq!(
        report.to_string(),
        "\
first openings: 2
  shown after: median 80.0 ms, from 70.0 to 90.0
  refreshes missed opening: 9, at most 5 in one
  gone after: median 21.0 ms, from 20.0 to 22.0
  refreshes missed closing: 2, at most 2 in one
later openings: 4
  shown after: median 12.0 ms, from 10.0 to 14.0, and 1 never
  refreshes missed opening: 3, at most 2 in one
  gone after: median 31.0 ms, from 30.0 to 35.0, and 1 never
  refreshes missed closing: 1, at most 1 in one
at rest before them: 1 of 362 refreshes missed
"
    );
}

#[test]
fn a_report_of_no_openings_gives_no_median() {
    assert_eq!(
        MenuOpeningsReport::of(&[]).to_string(),
        "\
first openings: 0
later openings: 0
at rest before them: 0 of 0 refreshes missed
"
    );
}
