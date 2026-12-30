use std::path::{Path, PathBuf};

use notebook_test_support::run_script;

const LIST_PAGE: &str = "controls list
host linux desktop
app area 400 by 300
";

fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("scripts/{name}.script"))
}

fn outcome_of(name: &str, text: &str) -> Result<(), String> {
    let path = script_path(name);
    run_script(&path, text).map_err(|failure| {
        let message = failure.to_string();
        let prefix = format!("{}:", path.display());
        message
            .strip_prefix(&prefix)
            .unwrap_or_else(|| panic!("the failure {message:?} names the file"))
            .to_owned()
    })
}

#[test]
fn the_focus_drawn_holds_when_the_last_frame_rings_the_focused_row() {
    let text = format!(
        "{LIST_PAGE}refresh\npress key down\nrefresh\nexpect focus on list row \"Row 2\" drawn\n"
    );

    assert_eq!(outcome_of("focus-drawn", &text), Ok(()));
}

#[test]
fn the_focus_drawn_fails_when_the_last_frame_rings_another_place() {
    let text = format!(
        "{LIST_PAGE}refresh\npress key down\nrefresh\npress key down\nexpect focus on list row \"Row 3\" drawn\n"
    );

    assert_eq!(
        outcome_of("focus-drawn-elsewhere", &text),
        Err(
            "8: expected the focus ring drawn around list row \"Row 3\" at 8 124, 244 by 52, but the last frame \
             drew it around 6 64, 248 by 56"
                .to_owned()
        )
    );
}

#[test]
fn the_focus_drawn_fails_when_the_last_frame_draws_no_ring() {
    let text =
        format!("{LIST_PAGE}refresh\npress key down\nexpect focus on list row \"Row 2\" drawn\n");

    assert_eq!(
        outcome_of("focus-drawn-none", &text),
        Err(
            "6: expected the focus ring drawn around list row \"Row 2\" at 8 66, 244 by 52, but the last frame drew \
             none"
                .to_owned()
        )
    );
}

const SHEET_PAGE_WITH_ITS_SHEET_OPEN: &str = "controls sheet
host ios
app area 390 by 600

refresh
finger down at 80 80
finger up at 80 80
refresh
press key tab
";

#[test]
fn the_focus_not_drawn_fails_when_the_last_frame_rings_the_control_in_the_sheet() {
    let text = format!(
        "{SHEET_PAGE_WITH_ITS_SHEET_OPEN}refresh\nexpect focus on button \"First\" not drawn\n"
    );

    assert_eq!(
        outcome_of("focus-not-drawn-in-sheet", &text),
        Err(
            "11: expected no focus ring drawn around button \"First\" at 20 8216, 100 by 40, but the last frame drew \
             one"
                .to_owned()
        )
    );
}

#[test]
fn the_focus_drawn_fails_when_the_last_frame_draws_no_ring_in_the_sheet() {
    let text = format!("{SHEET_PAGE_WITH_ITS_SHEET_OPEN}expect focus on button \"First\" drawn\n");

    assert_eq!(
        outcome_of("focus-drawn-none-in-sheet", &text),
        Err(
            "10: expected the focus ring drawn around button \"First\" at 20 8216, 100 by 40, but the last frame drew \
             none"
                .to_owned()
        )
    );
}

#[test]
fn the_focus_drawn_fails_when_the_last_frame_was_drawn_before_the_sheet() {
    let text = format!(
        "{}press key tab\nexpect focus on button \"First\" drawn\n",
        SHEET_PAGE_WITH_ITS_SHEET_OPEN.replace("refresh\npress key tab\n", "")
    );

    assert_eq!(
        outcome_of("focus-drawn-before-the-sheet", &text),
        Err(
            "9: expected to read a focus ring in the sheet, but the last frame drew no sheet"
                .to_owned()
        )
    );
}

#[test]
fn the_focus_drawn_fails_first_on_a_control_without_the_focus() {
    let text = format!(
        "{LIST_PAGE}refresh\npress key down\nrefresh\nexpect focus on list row \"Row 5\" drawn\n"
    );

    assert_eq!(
        outcome_of("focus-drawn-unfocused", &text),
        Err("7: expected the focus on list row \"Row 5\", but it is on list \"Rows\", list row \"Row 2\"".to_owned())
    );
}

#[test]
fn a_word_after_drawn_does_not_read() {
    let text = format!("{LIST_PAGE}refresh\nexpect focus on list row \"Row 1\" drawn twice\n");

    assert_eq!(
        outcome_of("focus-drawn-twice", &text).map_err(|failure| failure.contains("twice")),
        Err(true)
    );
}
