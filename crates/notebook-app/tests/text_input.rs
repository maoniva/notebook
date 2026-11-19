use host_contract::{
    HostRequest, InputChanges, InputOffset, TextDirection, TextInputRequest, TextUnit,
};

use crate::support::{WINDOW, open_small_library, wheel};

#[test]
fn the_document_covers_the_blocks_on_screen_with_the_caret_at_the_end_of_the_newest_note() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    let document = host.text_input().expect("the app starts text input");
    let text = document.text();

    assert!(text.contains('\n'), "{text:?}");
    assert_eq!(document.selection().head, document.text_len());
}

#[test]
fn walking_by_every_unit_from_the_end_reaches_the_start_and_back() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    let document = host.text_input().expect("the app starts text input");
    let end = document.text_len();

    for unit in [
        TextUnit::Character,
        TextUnit::Word,
        TextUnit::Line,
        TextUnit::Sentence,
        TextUnit::Paragraph,
        TextUnit::Document,
    ] {
        let mut offset = end;
        let mut steps_back = 0;
        while let Some(before) = document.unit_boundary(offset, unit, TextDirection::Backward) {
            offset = before;
            steps_back += 1;
        }
        assert_eq!(offset, InputOffset(0), "{unit:?}");
        let mut steps_forward = 0;
        while let Some(after) = document.unit_boundary(offset, unit, TextDirection::Forward) {
            offset = after;
            steps_forward += 1;
        }
        assert_eq!(offset, end, "{unit:?}");
        assert!(steps_back > 0 && steps_forward > 0, "{unit:?}");
    }
}

#[test]
fn a_scroll_that_keeps_the_same_blocks_on_screen_reports_that_the_text_moved_on_screen() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.take_requests();

    host.send_scroll(wheel(-1.0));
    host.refresh();

    let changes: Vec<InputChanges> = host
        .take_requests()
        .into_iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(TextInputRequest::Changed(changes)) => Some(changes),
            _ => None,
        })
        .collect();
    assert_eq!(changes.last().map(|changes| changes.geometry), Some(true));
    host.refresh();
    assert_eq!(host.take_requests(), Vec::new());
}
