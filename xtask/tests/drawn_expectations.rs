use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: the records of the paper in place of blocks and the chosen heading's \
                           raised fill, which no expectation reads from the display list yet (docs/not-yet.md)\n";
const CARET_CHECKS: &str = "crates/notebook-test-support/src/script/run/caret_checks.rs";

#[test]
fn an_expectation_that_reads_an_app_record_of_what_it_drew_fails_naming_the_function_and_line() {
    let outcome = small_workspace("drawn_expectation_reads_a_record")
        .file(
            CARET_CHECKS,
            "impl ScriptRun {\n    \
             fn check_caret_drawn(&self, expected: Option<Point>) -> Result<(), String> {\n        \
             let drawn = self.host.app().drawn_caret().map(|rect| rect.origin);\n        \
             if drawn == expected { Ok(()) } else { Err(said(drawn)) }\n    \
             }\n\
             }\n\
             fn first_block_top(app: &NotebookApp) -> Option<u64> {\n    \
             app.drawn_blocks().first().map(|placed| placed.block_top)\n\
             }\n",
        )
        .check(&["drawn-expectations"]);

    assert_eq!(
        outcome.output,
        format!(
            "drawn-expectations | {CARET_CHECKS} check_caret_drawn | rule 13: {CARET_CHECKS}:3 reads \
             NotebookApp::drawn_caret, the app's record of what it drew; an expectation of what a frame drew \
             reads the frame's display list\n\
             drawn-expectations | {CARET_CHECKS} first_block_top | rule 13: {CARET_CHECKS}:8 reads \
             NotebookApp::drawn_blocks, the app's record of what it drew; an expectation of what a frame drew \
             reads the frame's display list\n\
             drawn-expectations: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn the_check_after_every_frame_states_records_names_in_text_and_records_read_outside_the_runner_pass()
 {
    let outcome = small_workspace("drawn_expectation_reads_the_list")
        .file(
            "crates/notebook-test-support/src/script/run/frame_record_checks.rs",
            "fn caret_checked(app: &NotebookApp, frame: &Frame) -> bool {\n    \
             app.drawn_caret().is_none_or(|caret| caret_fills(frame).contains(&caret))\n}\n",
        )
        .file(
            CARET_CHECKS,
            "/// Reads the frame, never `drawn_caret`.\n\
             fn check_caret_drawn(&self) -> Result<(), String> {\n    \
             let offset = self.host.app().drawn_viewport_offset();\n    \
             let opacity = self.host.app().drawn_toolbar_opacity();\n    \
             let said = \"drawn_blocks\";\n    \
             caret_fills(self.host.last_frame()?, offset, opacity, said)\n}\n",
        )
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn drawn_blocks(&self) -> &[PlacedBlock] {\n    &self.placed\n}\n",
        )
        .file(
            "crates/notebook-test-support/tests/runner.rs",
            "fn blocks(app: &NotebookApp) -> usize {\n    app.drawn_blocks().len()\n}\n",
        )
        .check(&["drawn-expectations"]);

    assert_eq!(
        outcome.output,
        format!("drawn-expectations: ok\n{NOT_CHECKED}")
    );
    assert!(outcome.succeeded);
}

#[test]
fn an_exception_names_one_function_and_leaves_the_others_in_its_file_failing() {
    let outcome = small_workspace("drawn_expectation_excepted")
        .file(
            CARET_CHECKS,
            "fn check_block_tops(app: &NotebookApp) -> usize {\n    app.drawn_blocks().len()\n}\n\
             fn check_caret_drawn(app: &NotebookApp) -> bool {\n    app.drawn_caret().is_some()\n}\n",
        )
        .exceptions(&format!(
            "drawn-expectations | {CARET_CHECKS} check_block_tops | a blank block draws no glyphs\n"
        ))
        .check(&["drawn-expectations"]);

    assert_eq!(
        outcome.output,
        format!(
            "drawn-expectations | {CARET_CHECKS} check_caret_drawn | rule 13: {CARET_CHECKS}:5 reads \
             NotebookApp::drawn_caret, the app's record of what it drew; an expectation of what a frame drew \
             reads the frame's display list\n\
             drawn-expectations: 1 failure\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}
