use host_contract::{
    HostRequest, InputChanges, InputOffset, TextDirection, TextInputRequest, TextUnit,
};

use geometry::Size;

use crate::support::{WINDOW, open_small_library, wheel};

const WINDOW_SHOWING_THE_LAST_TWO_BLOCKS: Size = Size::new(480.0, 496.0);

#[test]
fn the_document_covers_the_blocks_on_screen_with_the_caret_at_the_end_of_the_newest_note() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();

    let document = host.text_input().expect("the app starts text input");
    let text = document.text();

    assert_eq!(
        (
            text.lines().count(),
            document.text_len(),
            document.selection().head
        ),
        (2, InputOffset(609), InputOffset(609))
    );
}

#[test]
fn walking_by_every_unit_from_the_end_reaches_the_start_and_back() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    let document = host.text_input().expect("the app starts text input");
    let end = document.text_len();
    assert_eq!(end, InputOffset(609));
    let mut steps = Vec::new();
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
        steps.push((steps_back, steps_forward));
    }
    assert_eq!(
        steps,
        [(586, 586), (94, 96), (14, 14), (3, 3), (3, 3), (1, 1)]
    );
}

#[test]
fn a_scroll_that_keeps_the_same_blocks_on_screen_reports_that_the_text_moved_on_screen() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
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
    assert_eq!(
        changes,
        [InputChanges {
            text: false,
            selection: false,
            geometry: true,
        }]
    );
    host.refresh();
    assert_eq!(host.take_requests(), Vec::new());
}
