use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const NOT_CHECKED: &str = "  not checked: a record of what the app drew whose accessor on NotebookApp has no \
                           \"drawn\" in its name, other than block_text_offset\n";
const CARET_CHECKS: &str = "crates/notebook-test-support/src/script/run/caret_checks.rs";
const NOTEBOOK_APP: &str = "crates/notebook-app/src/notebook_app/drawing.rs";
const ACCESSORS: &str = "impl NotebookApp {\n    \
                         pub const fn drawn_caret(&self) -> Option<Rect> {\n        self.caret\n    }\n    \
                         pub fn drawn_blocks(&self) -> &[PlacedBlock] {\n        &self.placed\n    }\n    \
                         pub fn selection_rects_drawn(&self) -> &[Rect] {\n        &self.selection\n    }\n    \
                         pub fn block_text_offset(&self, block: BlockId) -> Option<Point> {\n        None\n    }\n    \
                         pub const fn drawn_bounce(&self) -> i32 {\n        self.bounce\n    }\n    \
                         pub const fn text_size(&self) -> u16 {\n        13\n    }\n    \
                         fn drawn_privately(&self) -> u16 {\n        13\n    }\n\
                         }\n";

fn with_accessors(name: &str) -> Fixture {
    small_workspace(name).file(NOTEBOOK_APP, ACCESSORS)
}

fn read_message(line: usize, accessor: &str) -> String {
    format!(
        "rule 13: {CARET_CHECKS}:{line} reads NotebookApp::{accessor}, the app's record of what it drew; an \
         expectation of what a frame drew reads the frame's display list"
    )
}

#[test]
fn an_expectation_that_reads_an_app_record_of_what_it_drew_fails_naming_the_function_line_and_record()
 {
    let outcome = with_accessors("drawn_expectation_reads_a_record")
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
            "drawn-expectations | {CARET_CHECKS} check_caret_drawn NotebookApp::drawn_caret | {}\n\
             drawn-expectations | {CARET_CHECKS} first_block_top NotebookApp::drawn_blocks | {}\n\
             drawn-expectations: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            read_message(3, "drawn_caret"),
            read_message(8, "drawn_blocks"),
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn every_public_accessor_of_the_app_with_drawn_in_its_name_is_a_record_and_so_is_the_text_offset() {
    let outcome = with_accessors("drawn_expectation_finds_records_by_name")
        .file(
            CARET_CHECKS,
            "fn check_fills_drawn(app: &NotebookApp, block: BlockId) -> usize {\n    \
             let fills = app.selection_rects_drawn().len();\n    \
             let offset = app.block_text_offset(block);\n    \
             let bounce = app.drawn_bounce();\n    \
             let size = app.text_size();\n    \
             let private = drawn_privately();\n    \
             fills\n}\n",
        )
        .check(&["drawn-expectations"]);

    assert_eq!(
        outcome.output,
        format!(
            "drawn-expectations | {CARET_CHECKS} check_fills_drawn NotebookApp::selection_rects_drawn | {}\n\
             drawn-expectations | {CARET_CHECKS} check_fills_drawn NotebookApp::block_text_offset | {}\n\
             drawn-expectations | {CARET_CHECKS} check_fills_drawn NotebookApp::drawn_bounce | {}\n\
             drawn-expectations: 3 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            read_message(2, "selection_rects_drawn"),
            read_message(3, "block_text_offset"),
            read_message(4, "drawn_bounce"),
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn the_check_after_every_frame_states_records_names_in_text_and_records_read_outside_the_runner_pass()
 {
    let outcome = with_accessors("drawn_expectation_reads_the_list")
        .file(
            "crates/notebook-test-support/src/script/run/frame_record_checks.rs",
            "fn caret_checked(app: &NotebookApp, frame: &Frame) -> bool {\n    \
             app.drawn_caret().is_none_or(|caret| caret_fills(frame).contains(&caret))\n}\n",
        )
        .file(
            CARET_CHECKS,
            "/// Reads the frame, never `drawn_caret`.\n\
             fn check_caret_drawn(&self) -> Result<(), String> {\n    \
             let size = self.host.app().text_size();\n    \
             let said = \"drawn_blocks\";\n    \
             caret_fills(self.host.last_frame()?, size, said)\n}\n",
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
fn an_exception_names_one_record_read_in_one_function_and_leaves_the_others_failing() {
    let outcome = with_accessors("drawn_expectation_excepted")
        .file(
            CARET_CHECKS,
            "fn check_block_tops(app: &NotebookApp) -> usize {\n    \
             app.drawn_blocks().len() + app.drawn_bounce()\n}\n\
             fn check_caret_drawn(app: &NotebookApp) -> bool {\n    app.drawn_caret().is_some()\n}\n",
        )
        .exceptions(&format!(
            "drawn-expectations | {CARET_CHECKS} check_block_tops NotebookApp::drawn_blocks | a blank block draws \
             no glyphs\n\
             drawn-expectations | {CARET_CHECKS} check_caret_drawn NotebookApp::drawn_caret | the caret's blink \
             is a state\n"
        ))
        .check(&["drawn-expectations"]);

    assert_eq!(
        outcome.output,
        format!(
            "drawn-expectations | {CARET_CHECKS} check_block_tops NotebookApp::drawn_bounce | {}\n\
             drawn-expectations: 1 failure\n{NOT_CHECKED}{ALLOW_HINT}",
            read_message(2, "drawn_bounce"),
        )
    );
    assert!(!outcome.succeeded);
}
