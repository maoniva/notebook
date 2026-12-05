use host_driving::scroll_trace::{
    FrameBudgetReport, MacFrameBudgets, ScrollInputStep, ScrollTrace, ScrollTraceEntry,
    hold_to_frame_budgets, named_scroll, step_played_at_s,
};

const BUDGETS: MacFrameBudgets = MacFrameBudgets {
    drawing_share: 0.95,
    drawing_within_ms: 8.3,
    refreshes_without_a_frame_share: 0.01,
};

const REFRESHES: &str = "\
refresh 0.000 every 16.667
refresh 16.667 every 16.667
refresh 33.333 every 16.667
refresh 50.000 every 16.667
refresh 66.667 every 16.667
refresh 83.333 every 16.667
";

fn trace(text: &str) -> ScrollTrace {
    ScrollTrace::from_text(text).expect("the trace is readable")
}

#[test]
fn a_trace_reads_back_a_key_typed_a_frame_finished_on_the_graphics_card_and_frames_lost() {
    let text = "\
key-typed 1.000
frame-finished 9.500 drawing 6.250
frames-lost 20.000 count 2
";

    let read = trace(text);

    assert_eq!(
        read.entries,
        [
            ScrollTraceEntry::KeyTyped { at_ms: 1.0 },
            ScrollTraceEntry::FrameFinished {
                at_ms: 9.5,
                drawing_ms: 6.25
            },
            ScrollTraceEntry::FramesLost {
                at_ms: 20.0,
                count: 2
            },
        ]
    );
    assert_eq!(read.to_text(), text);
}

#[test]
fn a_frame_drawn_too_slowly_and_a_refresh_left_without_its_frame_are_over_the_budgets() {
    let typed = trace(
        &[
            REFRESHES,
            "\
key-typed 1.000
frame-drawn 2.500 took 1.500
committed 3.000 at 0.00 knob 0.0000 took 2.000
frame-finished 4.000 drawing 2.000
key-typed 17.667
frame-drawn 19.500 took 1.800
committed 20.000 at 0.00 knob 0.0000 took 2.300
frame-finished 21.000 drawing 3.000
key-typed 34.333
frame-drawn 51.500 took 17.100
committed 52.000 at 0.00 knob 0.0000 took 17.600
frame-finished 47.000 drawing 12.000
",
        ]
        .concat(),
    );

    let report = hold_to_frame_budgets(&typed, BUDGETS);

    assert_eq!(
        report,
        FrameBudgetReport {
            frames_finished: 3,
            frames_lost: 0,
            drawing_ms_at_share: 12.0,
            slowest_drawing_ms: 12.0,
            refreshes_wanting_a_frame: 4,
            refreshes_without_a_frame: 1,
            drawing_within_budget: false,
            refreshes_within_budget: false,
        }
    );
}

#[test]
fn frames_drawn_in_time_for_each_refresh_are_within_the_budgets() {
    let typed = trace(
        &[
            REFRESHES,
            "\
key-typed 1.000
frame-drawn 2.500 took 1.500
committed 3.000 at 0.00 knob 0.0000 took 2.000
frame-finished 4.000 drawing 2.000
key-typed 17.667
frame-drawn 19.500 took 1.800
committed 20.000 at 0.00 knob 0.0000 took 2.300
frame-finished 25.000 drawing 7.000
",
        ]
        .concat(),
    );

    let report = hold_to_frame_budgets(&typed, BUDGETS);

    assert_eq!(
        (
            report.drawing_ms_at_share,
            report.refreshes_wanting_a_frame,
            report.refreshes_without_a_frame,
            report.drawing_within_budget,
            report.refreshes_within_budget,
        ),
        (7.0, 2, 0, true, true)
    );
}

fn count(steps: &[ScrollInputStep], wanted: ScrollInputStep) -> usize {
    steps.iter().filter(|step| **step == wanted).count()
}

#[test]
fn the_typing_run_types_two_hundred_keys_one_every_third_refresh() {
    let typing = named_scroll("typing").expect("typing is a named run");

    let keys: Vec<usize> = typing
        .iter()
        .enumerate()
        .filter(|(_, step)| matches!(step, ScrollInputStep::Key { command: false, .. }))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(keys.len(), 200);
    assert_eq!(keys[1] - keys[0], 3);
    assert_eq!(
        typing[keys[0]],
        ScrollInputStep::Key {
            text: "t",
            command: false
        }
    );
}

#[test]
fn the_note_list_run_turns_the_wheel_over_the_list_the_library_opened_with_down_and_back() {
    let note_list =
        named_scroll("note-list-scroll").expect("the note list's scroll is a named run");

    assert!(
        !note_list
            .iter()
            .any(|step| matches!(step, ScrollInputStep::Key { .. }))
    );
    assert_eq!(
        count(
            &note_list,
            ScrollInputStep::NoteListWheelClick { lines: -1 }
        ),
        120
    );
    assert_eq!(
        count(&note_list, ScrollInputStep::NoteListWheelClick { lines: 1 }),
        120
    );
}

#[test]
fn the_notebook_view_run_turns_the_wheel_at_each_refresh_from_the_end_towards_the_start() {
    let notebook_view =
        named_scroll("notebook-view-scroll").expect("the notebook view's scroll is a named run");

    assert_eq!(
        count(&notebook_view, ScrollInputStep::WheelClick { lines: 1 }),
        300
    );
    let first_click = notebook_view
        .iter()
        .position(|step| *step == ScrollInputStep::WheelClick { lines: 1 })
        .expect("the wheel turns");
    assert_eq!(
        notebook_view[first_click + 1],
        ScrollInputStep::WheelClick { lines: 1 }
    );
    assert_eq!(notebook_view[0], ScrollInputStep::JumpToEnd);
}

#[test]
fn the_first_use_run_scrolls_types_and_opens_and_closes_each_sidebar_from_where_the_library_opened()
{
    let first_use = named_scroll("first-use").expect("the first use is a named run");

    assert!(!first_use.contains(&ScrollInputStep::JumpToStart));
    assert!(!first_use.contains(&ScrollInputStep::JumpToEnd));
    assert_eq!(
        count(&first_use, ScrollInputStep::WheelClick { lines: -1 }),
        120
    );
    for sidebar in ["1", "2"] {
        assert_eq!(
            count(
                &first_use,
                ScrollInputStep::Key {
                    text: sidebar,
                    command: true
                }
            ),
            2
        );
    }
    assert_eq!(
        first_use
            .iter()
            .filter(|step| matches!(step, ScrollInputStep::Key { command: false, .. }))
            .count(),
        19
    );
}

#[test]
fn a_frame_the_graphics_card_never_reported_counts_as_slower_than_any_drawn() {
    let typed = trace(
        &[
            REFRESHES,
            "\
key-typed 1.000
frame-drawn 2.500 took 1.500
committed 3.000 at 0.00 knob 0.0000 took 2.000
frame-finished 4.000 drawing 2.000
key-typed 17.667
frame-drawn 19.500 took 1.800
committed 20.000 at 0.00 knob 0.0000 took 2.300
frames-lost 25.000 count 1
",
        ]
        .concat(),
    );

    let report = hold_to_frame_budgets(&typed, BUDGETS);

    assert_eq!(
        (
            report.frames_finished,
            report.frames_lost,
            report.drawing_within_budget,
        ),
        (1, 1, false)
    );
}

#[test]
fn a_step_is_played_a_millisecond_after_the_next_refresh_however_late_its_refresh_reached_the_trace()
 {
    let next_refresh_s = 10.016_667;

    let played_at_s = [0.2, 2.0, 5.3, 8.6, 12.0, 13.3].map(|late_ms| {
        let now_s = next_refresh_s - 0.016_667 + late_ms / 1000.0;
        step_played_at_s(next_refresh_s, now_s)
    });

    for played in played_at_s {
        assert!((played - 10.017_667).abs() < 1e-9, "{played_at_s:?}");
    }
}

#[test]
fn a_step_whose_time_has_passed_is_played_at_once() {
    let played_at_s = step_played_at_s(10.0, 10.004);

    assert!((played_at_s - 10.004).abs() < 1e-9, "{played_at_s}");
}
