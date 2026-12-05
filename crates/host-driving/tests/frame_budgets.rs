use host_driving::scroll_trace::{
    FrameBudgetReport, MacFrameBudgets, ScrollTrace, ScrollTraceEntry, hold_to_frame_budgets,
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
fn a_trace_reads_back_a_key_typed_and_a_frame_finished_on_the_graphics_card() {
    let text = "\
key-typed 1.000
frame-finished 9.500 drawing 6.250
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
        ]
    );
    assert_eq!(read.to_text(), text);
}

#[test]
fn a_frame_drawn_too_slowly_and_a_refresh_left_without_its_frame_are_over_the_budgets() {
    let typed = trace(&[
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
    .concat());

    let report = hold_to_frame_budgets(&typed, BUDGETS);

    assert_eq!(
        report,
        FrameBudgetReport {
            frames_finished: 3,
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
    let typed = trace(&[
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
    .concat());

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
