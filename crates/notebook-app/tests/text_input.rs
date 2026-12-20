use host_contract::{
    HostRequest, InputChanges, InputOffset, InputRange, ModifierKey, Modifiers, TextCommand,
    TextDirection, TextInputRequest, TextUnit,
};
use host_test::TestHost;
use notebook_app::NotebookApp;

use crate::support::{
    WIDE_WINDOW, WINDOW, WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, open_small_library, type_key, wheel,
};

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

fn steps_to_undo_and_redo(host: &mut TestHost<NotebookApp>) -> (bool, bool) {
    let document = host.text_input().expect("the app starts text input");
    (document.has_step_to_undo(), document.has_step_to_redo())
}

#[test]
fn the_document_says_whether_there_is_a_step_to_undo_and_to_redo() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    let at_launch = steps_to_undo_and_redo(&mut host);
    type_key(&mut host, "a", Modifiers::NONE);
    let typed = steps_to_undo_and_redo(&mut host);
    host.send_text_command(TextCommand::Undo);
    let undone = steps_to_undo_and_redo(&mut host);
    host.send_text_command(TextCommand::Redo);
    let redone = steps_to_undo_and_redo(&mut host);

    assert_eq!(
        [at_launch, typed, undone, redone],
        [(false, false), (true, false), (false, true), (true, false)]
    );
}

#[test]
fn the_search_field_s_document_has_no_step_to_undo_while_the_notebook_has_one() {
    let (mut host, _library_folder) = open_small_library(WIDE_WINDOW);
    host.set_window_focus(true);
    host.refresh();
    type_key(&mut host, "a", Modifiers::NONE);
    let in_the_notebook_view = steps_to_undo_and_redo(&mut host);

    type_key(&mut host, "f", Modifiers::NONE.with(ModifierKey::Control));
    type_key(&mut host, "b", Modifiers::NONE);

    assert_eq!(
        host.text_input().map(|document| document.text()),
        Some("b".to_owned())
    );
    assert_eq!(
        (in_the_notebook_view, steps_to_undo_and_redo(&mut host)),
        ((true, false), (false, false))
    );
}

fn compose_ni(host: &mut TestHost<NotebookApp>) {
    let caret_after = InputRange {
        start: InputOffset(2),
        end: InputOffset(2),
    };
    host.compose("ni", caret_after, Vec::new());
}

#[test]
fn composing_text_is_a_step_to_undo_before_anything_else_is_typed() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();
    let text_at_launch = host.text_input().map(|document| document.text());

    compose_ni(&mut host);
    let while_composing = steps_to_undo_and_redo(&mut host);
    host.send_text_command(TextCommand::Undo);

    assert_eq!(while_composing, (true, false));
    assert_eq!(
        host.text_input().map(|document| document.text()),
        text_at_launch
    );
}

#[test]
fn composing_text_leaves_no_step_to_redo() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();
    type_key(&mut host, "a", Modifiers::NONE);
    host.send_text_command(TextCommand::Undo);

    compose_ni(&mut host);
    let while_composing = steps_to_undo_and_redo(&mut host);
    let text_while_composing = host.text_input().map(|document| document.text());
    host.send_text_command(TextCommand::Redo);

    assert_eq!(while_composing, (true, false));
    assert_eq!(
        host.text_input().map(|document| document.text()),
        text_while_composing
    );
}
