use host_driving::scroll_trace::{
    MacScrollingBudgets, ScrollEventPhase, ScrollInputStep, ScrollTrace, ScrollTraceEntry,
    SelectionDragHold, compare, named_scroll, summarize,
};

const MAC_BUDGETS: MacScrollingBudgets = MacScrollingBudgets {
    late_frames_beyond_the_native_view: 1,
    frames_drawing_no_blocks: 0,
    bounce_drawn_within_points: 1.0,
};

const REFRESHES: &str = "\
refresh 0.000 every 16.667
refresh 16.667 every 16.667
refresh 33.333 every 16.667
refresh 50.000 every 16.667
refresh 66.667 every 16.667
scroller-extent 0.000 extent 1000.00 visible 900.00
";

const DRAG_TOWARDS_THE_END: &str = "\
scroll-event 1.000 gesture began momentum absent delta -20.00
scroll-event 17.667 gesture changed momentum absent delta -20.00
scroll-event 34.333 gesture changed momentum absent delta -20.00
scroll-event 51.000 gesture changed momentum absent delta -20.00
";

fn trace(lines: &[&str]) -> ScrollTrace {
    let text: String = lines.concat();
    ScrollTrace::from_text(&text).expect("the trace is readable")
}

#[test]
fn a_trace_reads_back_what_it_wrote() {
    let text = "\
refresh 0.000 every 16.667
scroll-event 1.000 gesture began momentum absent delta -20.00
knob-dragged 2.000 to 0.2500
scroller-moved 3.000 to 70.00
scroller-extent 3.000 extent 1000.00 visible 900.00
frame-drawn 4.000 took 2.500
frame-contents 4.200 items 6 bounce -12 kept
committed 5.000 at 70.00 knob 0.7000 took 0.500
";

    let trace = ScrollTrace::from_text(text).expect("the trace is readable");

    assert_eq!(
        trace.entries[1],
        ScrollTraceEntry::ScrollEvent {
            at_ms: 1.0,
            gesture: ScrollEventPhase::Began,
            momentum: ScrollEventPhase::Absent,
            delta_y: -20.0,
        }
    );
    assert_eq!(trace.to_text(), text);
}

#[test]
fn a_line_that_is_no_entry_is_named() {
    let unreadable = ScrollTrace::from_text("refresh 0.000 every 16.667\nscrolled a bit\n")
        .expect_err("the second line is no entry");

    assert_eq!(
        unreadable.to_string(),
        "line 2 of the scroll trace cannot be read: scrolled a bit"
    );
}

#[test]
fn names_a_difference_in_offset_a_missing_bounce_and_a_late_frame() {
    let native = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 70.00
committed 3.000 at 70.00 knob 0.7000 took 0.500
scroller-moved 18.167 to 90.00
committed 19.667 at 90.00 knob 0.9000 took 0.500
scroller-moved 34.833 to 100.00
committed 36.333 at 100.00 knob 1.0000 took 0.500
scroller-moved 51.500 to 106.00
committed 53.000 at 106.00 knob 1.0000 took 0.500
",
    ]);
    let app = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 70.00
committed 3.000 at 70.00 knob 0.7000 took 0.500
scroller-moved 18.167 to 90.00
committed 40.000 at 90.00 knob 0.9000 took 0.500
scroller-moved 40.500 to 100.00
committed 42.000 at 100.00 knob 1.0000 took 0.500
",
    ]);

    let comparison = compare(&app, &native, &MAC_BUDGETS);

    assert_eq!(
        comparison.differences,
        vec![
            "the scroll view's offset differs after 1 of 4 inputs, by up to 6.0 points; first after input 4, where \
             the app had moved 30.0 points since the first input and the native view 36.0"
                .to_owned(),
            "no bounce at the end in the app: the native view went 6.0 points past it".to_owned(),
            "1 of 2 frames after input were late for the display's refresh (every 16.7 ms) in the app, missing 1 \
             refreshes, and 0 of 4 in the native view"
                .to_owned(),
        ]
    );
}

#[test]
fn the_same_scroll_shows_no_difference() {
    let native = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "scroller-moved 1.500 to 70.00\ncommitted 3.000 at 70.00 knob 0.7000 took 0.500\n",
    ]);

    let comparison = compare(&native, &native, &MAC_BUDGETS);

    assert_eq!(comparison.differences, Vec::<String>::new());
}

#[test]
fn a_frame_the_app_drew_counts_though_the_scroll_view_is_where_it_was() {
    let app = trace(&[
        REFRESHES,
        "\
scroll-event 1.000 gesture began momentum absent delta -20.00
scroller-moved 1.500 to 20.00
scroller-moved 2.000 to 0.00
frame-drawn 2.500 took 1.000
committed 3.000 at 0.00 knob 0.0000 took 0.500
scroll-event 17.667 gesture changed momentum absent delta -20.00
scroller-moved 18.000 to 20.00
scroller-moved 18.500 to 0.00
frame-drawn 19.000 took 1.000
committed 19.667 at 0.00 knob 0.0000 took 0.500
",
    ]);

    let summary = summarize(&app);

    assert_eq!((summary.frames, summary.late_frames), (2, 0));
}

#[test]
fn a_wheel_scroll_settles_at_the_end_from_the_start_and_clicks_towards_the_start() {
    let wheel = named_scroll("wheel").expect("the wheel is a named scroll");

    assert_eq!(wheel.len(), 663);
    assert_eq!(wheel[0], ScrollInputStep::JumpToStart);
    assert_eq!(wheel[181], ScrollInputStep::JumpToEnd);
    assert_eq!(wheel[362], ScrollInputStep::JumpToEnd);
    assert_eq!(wheel[543], ScrollInputStep::WheelClick { lines: 1 });
    assert_eq!(named_scroll("a-spin"), None);
}

#[test]
fn a_frame_the_app_kept_does_not_show_the_input_it_followed() {
    let app = trace(&[
        REFRESHES,
        "\
knob-dragged 1.000 to 0.5000
scroller-moved 1.500 to 500.00
frame-contents 2.400 items 6 bounce 0 kept
frame-drawn 2.500 took 1.000
committed 3.000 at 500.00 knob 0.5000 took 0.500
frame-contents 19.900 items 7 bounce 0 new
frame-drawn 20.000 took 1.000
committed 20.500 at 500.00 knob 0.5000 took 0.500
",
    ]);

    let summary = summarize(&app);

    assert_eq!(
        (
            summary.frames,
            summary.frames_after_input,
            summary.late_frames,
            summary.kept_frames
        ),
        (1, 1, 1, 1)
    );
}

#[test]
fn a_frame_the_app_drew_with_no_content_and_content_drawn_away_from_the_bounce_are_named() {
    let native = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 100.00
committed 3.000 at 100.00 knob 1.0000 took 0.500
scroller-moved 18.167 to 104.00
committed 19.667 at 104.00 knob 1.0000 took 0.500
",
    ]);
    let app = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 100.00
frame-contents 2.400 items 0 bounce 0 new
frame-drawn 2.500 took 1.000
committed 3.000 at 100.00 knob 1.0000 took 0.500
scroller-moved 18.167 to 104.00
frame-contents 18.900 items 5 bounce 1 new
frame-drawn 19.000 took 1.000
committed 19.667 at 104.00 knob 1.0000 took 0.500
",
    ]);

    let comparison = compare(&app, &native, &MAC_BUDGETS);

    assert_eq!(
        comparison.differences,
        vec![
            "1 of 2 frames the app drew showed none of its content".to_owned(),
            "the app drew its content up to 3.0 points from where the scroll view's bounce put them"
                .to_owned(),
        ]
    );
    let looser = MacScrollingBudgets {
        late_frames_beyond_the_native_view: 1,
        frames_drawing_no_blocks: 1,
        bounce_drawn_within_points: 3.0,
    };
    assert_eq!(
        compare(&app, &native, &looser).differences,
        Vec::<String>::new()
    );
}

#[test]
fn the_mac_budget_allows_one_frame_late_more_than_the_native_view() {
    let native = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 70.00
committed 3.000 at 70.00 knob 0.7000 took 0.500
scroller-moved 18.167 to 90.00
committed 19.667 at 90.00 knob 0.9000 took 0.500
scroller-moved 34.833 to 100.00
committed 36.333 at 100.00 knob 1.0000 took 0.500
",
    ]);
    let one_late = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 70.00
committed 3.000 at 70.00 knob 0.7000 took 0.500
scroller-moved 18.167 to 90.00
committed 40.000 at 90.00 knob 0.9000 took 0.500
scroller-moved 40.500 to 100.00
committed 42.000 at 100.00 knob 1.0000 took 0.500
",
    ]);
    let two_late = trace(&[
        REFRESHES,
        DRAG_TOWARDS_THE_END,
        "\
scroller-moved 1.500 to 70.00
committed 20.000 at 70.00 knob 0.7000 took 0.500
scroller-moved 34.000 to 90.00
committed 52.000 at 90.00 knob 0.9000 took 0.500
",
    ]);

    assert!(compare(&one_late, &native, &MAC_BUDGETS).within_mac_budget);
    assert!(!compare(&two_late, &native, &MAC_BUDGETS).within_mac_budget);
    let two_more_allowed = MacScrollingBudgets {
        late_frames_beyond_the_native_view: 2,
        ..MAC_BUDGETS
    };
    assert!(compare(&two_late, &native, &two_more_allowed).within_mac_budget);
}

const SELECTION_DRAGS: &str = "\
scroller-moved 0.000 to 0.00
selection-dragged 10.000 past 4.00
scroller-moved 110.000 to 10.00
scroller-moved 210.000 to 20.00
selection-dragged 300.000 past 16.00
";

#[test]
fn a_selection_drag_is_summed_up_by_how_far_each_hold_past_the_end_scrolled() {
    let native = trace(&[
        SELECTION_DRAGS,
        "\
scroller-moved 310.000 to 42.00
scroller-moved 410.000 to 64.00
scroller-moved 510.000 to 86.00
",
    ]);

    let summary = summarize(&native);

    assert_eq!(
        summary.selection_drag_holds,
        vec![
            SelectionDragHold {
                past_the_end: 4.0,
                seconds: 0.29,
                moved: 20.0,
            },
            SelectionDragHold {
                past_the_end: 16.0,
                seconds: 0.21,
                moved: 66.0,
            },
        ]
    );
    assert_eq!(summary.selection_drag_holds[1].speed().round(), 314.0);
}

#[test]
fn a_selection_drag_that_scrolls_faster_than_the_native_views_by_more_than_a_tenth_is_named() {
    let native = trace(&[
        SELECTION_DRAGS,
        "\
scroller-moved 410.000 to 64.00
scroller-moved 510.000 to 86.00
",
    ]);
    let app = trace(&[
        SELECTION_DRAGS,
        "\
scroller-moved 510.000 to 100.00
",
    ]);

    let comparison = compare(&app, &native, &MAC_BUDGETS);

    assert_eq!(
        comparison.differences,
        vec![
            "with a selection dragged 16.0 points past the end, the app scrolled 381 points a second and the native \
             view 314"
                .to_owned()
        ]
    );
}

#[test]
fn a_trace_reads_back_a_selection_drag() {
    let text = "selection-dragged 2.000 past -16.00\n";

    let trace = ScrollTrace::from_text(text).expect("the trace is readable");

    assert_eq!(
        trace.entries,
        vec![ScrollTraceEntry::SelectionDragged {
            at_ms: 2.0,
            past_the_end: -16.0,
        }]
    );
}
