use crate::fixture::Fixture;

#[test]
fn a_budget_the_mac_s_scroll_comparison_reads_is_printed_alone() {
    let outcome = Fixture::new("speed_budget_printed")
        .speed_budget(&["mac-scrolling-late-frames-beyond-the-native-view"]);

    assert_eq!(
        outcome.output,
        "mac-scrolling-late-frames-beyond-the-native-view=1\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn the_mac_s_frame_budgets_are_printed_as_a_share_out_of_a_count_and_a_time() {
    let drawing = Fixture::new("speed_budget_frame_drawing").speed_budget(&["mac-frame-drawing"]);
    let refreshes = Fixture::new("speed_budget_refreshes_without_a_frame")
        .speed_budget(&["mac-refreshes-without-a-frame"]);

    assert_eq!(
        (drawing.output.as_str(), refreshes.output.as_str()),
        (
            "mac-frame-drawing=95/100/9\n",
            "mac-refreshes-without-a-frame=19/100\n"
        )
    );
}

#[test]
fn the_mac_s_cold_open_budgets_are_printed_in_milliseconds() {
    let after_install = Fixture::new("speed_budget_mac_after_install")
        .speed_budget(&["mac-cold-open-after-install"]);
    let later =
        Fixture::new("speed_budget_mac_later_launch").speed_budget(&["mac-cold-open-later-launch"]);

    assert_eq!(
        (after_install.output.as_str(), later.output.as_str()),
        (
            "mac-cold-open-after-install=1000\n",
            "mac-cold-open-later-launch=300\n"
        )
    );
}

#[test]
fn the_simulator_s_frame_budgets_are_printed_as_a_share_out_of_a_count_and_a_time() {
    let drawing = Fixture::new("speed_budget_simulator_frame_drawing")
        .speed_budget(&["simulator-frame-drawing"]);
    let refreshes = Fixture::new("speed_budget_simulator_refreshes_without_a_frame")
        .speed_budget(&["simulator-refreshes-without-a-frame"]);

    assert_eq!(
        (drawing.output.as_str(), refreshes.output.as_str()),
        (
            "simulator-frame-drawing=95/100/5.5\n",
            "simulator-refreshes-without-a-frame=1.9/100\n"
        )
    );
}

#[test]
fn a_budget_that_cannot_be_printed_lists_those_that_can() {
    let outcome = Fixture::new("speed_budget_unknown").speed_budget(&["scrolling"]);

    assert_eq!(
        outcome.output,
        "there is no budget to print named scrolling\n\
         \n\
         usage: cargo xtask speed-budget <budget>\n\
         \n\
         budgets:\n  \
         mac-scrolling-late-frames-beyond-the-native-view: 1, held on the Mac app; frames late after input in a \
         scroll, beyond NSTextView's in the same run\n  \
         mac-scrolling-frames-drawing-no-blocks: 0, held on the Mac app; frames that drew no blocks, in any scroll \
         of the large generated library\n  \
         mac-scrolling-bounce-drawn-within: 1, held on the Mac app; how far in points a frame drew the notes from \
         where the scroll view's place past an end put them\n  \
         mac-frame-drawing: 95/100/9, held on the Mac app; each frame's drawing, the main thread and the graphics \
         card together, from the start of drawing it to the graphics card finishing it, in a scroll of the notebook \
         view, a scroll of the note list and typing, each the app driving itself\n  \
         mac-refreshes-without-a-frame: 19/100, held on the Mac app; refreshes that wanted a frame and got none, of \
         those that wanted one, in the same three\n  \
         mac-cold-open-after-install: 1000, held on the Mac app; the median of 5 first launches after an install, \
         with the Metal shader caches emptied, from spawning notebook-desktop to its first frame presented, in \
         milliseconds\n  \
         mac-cold-open-later-launch: 300, held on the Mac app; the median of 10 later launches, from spawning \
         notebook-desktop to its first frame presented, in milliseconds\n  \
         simulator-frame-drawing: 95/100/5.5, held on the iOS simulator; each frame's drawing, the main thread and \
         the graphics card together, from the start of drawing it to the graphics card finishing it, in the pans of \
         the strip, scrolls of the notebook view and the note list and typing of the measuring build driving \
         itself\n  \
         simulator-refreshes-without-a-frame: 1.9/100, held on the iOS simulator; refreshes that wanted a frame and got \
         none, of those that wanted one, in the same sections\n"
    );
    assert!(!outcome.succeeded);
}
