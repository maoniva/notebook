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
             drew it around 8 66, 244 by 52"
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
