use geometry::Size;
use host_contract::{
    Capitalize, Composition, EventOutcome, HostEventKind, HostRequest, InputChanges,
    InputContentType, InputOffset, InputSelection, Key, KeyEvent, KeyState, Modifiers, NamedKey,
    ReturnKey, TextDirection, TextInputRequest, TextUnit,
};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::{PlainDocument, RecordingApp, active_clause, caret, range};

const WINDOW: Size = Size::new(800.0, 600.0);

const NOTE_TEXT: InputContentType = InputContentType {
    multiline: true,
    autocorrect: true,
    spellcheck: true,
    capitalize: Capitalize::Sentences,
    return_key: ReturnKey::NewLine,
};

fn editing_app(text: &str, selection: InputSelection) -> RecordingApp {
    RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => {
            vec![HostRequest::TextInput(TextInputRequest::Start {
                content_type: NOTE_TEXT,
                scroller: None,
            })]
        }
        HostEventKind::WindowFocus(false) => {
            vec![HostRequest::TextInput(TextInputRequest::EndComposing)]
        }
        _ => Vec::new(),
    })
    .with_document(text, selection)
}

fn typing_key(text: &str) -> KeyEvent {
    KeyEvent {
        key: Key::Character(text.to_owned()),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: Some(text.to_owned()),
    }
}

#[test]
fn a_pressed_key_the_app_ignores_is_typed_over_the_selection() {
    let selection = InputSelection {
        anchor: InputOffset(3),
        head: InputOffset(1),
    };
    let mut host = TestHost::new(editing_app("café", selection), linux_desktop_state(WINDOW));

    let outcome = host.send_key(typing_key("x"));

    assert_eq!(outcome, Some(EventOutcome::Ignored));
    assert_eq!(host.text_input_content_type(), Some(NOTE_TEXT));
    assert_eq!(host.app().document().text, "cxé");
    assert_eq!(host.app().document().selection, caret(2));
}

#[test]
#[should_panic(
    expected = "reported a change made through the text input document back with Changed"
)]
fn an_app_that_reports_a_change_made_through_the_document_back_fails() {
    let app = editing_app("café", caret(0)).reporting_document_changes();
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.send_key(typing_key("x"));
}

#[test]
fn an_app_may_report_a_change_of_its_own_with_changed() {
    let changed = HostRequest::TextInput(TextInputRequest::Changed(InputChanges {
        text: false,
        selection: true,
        geometry: false,
    }));
    let app = RecordingApp::responding(move |kind| match kind {
        HostEventKind::Started(_) => {
            vec![HostRequest::TextInput(TextInputRequest::Start {
                content_type: NOTE_TEXT,
                scroller: None,
            })]
        }
        HostEventKind::WindowFocus(true) => vec![changed.clone()],
        _ => Vec::new(),
    })
    .with_document("café", caret(0));
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.set_window_focus(true);
    host.commit_text("x");

    assert_eq!(host.app().document().text, "xcafé");
}

#[test]
fn a_key_whose_text_is_a_control_character_reaches_the_app_with_no_text_and_types_nothing() {
    let mut host = TestHost::new(editing_app("café", caret(0)), linux_desktop_state(WINDOW));
    let return_key = KeyEvent {
        key: Key::Named(NamedKey::Enter),
        ..typing_key("\r")
    };

    host.send_key(return_key.clone());

    assert_eq!(
        host.app().event_kinds().last(),
        Some(&HostEventKind::Key(KeyEvent {
            text: None,
            ..return_key
        }))
    );
    assert_eq!(host.app().document().text, "café");
}

#[test]
fn a_typing_key_is_dropped_while_text_input_is_stopped() {
    let app = RecordingApp::new().with_document("café", caret(0));
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.send_key(typing_key("x"));

    assert_eq!(host.app().document().text, "café");
}

#[test]
fn composing_then_committing_replaces_the_composing_text() {
    let mut host = TestHost::new(editing_app("ab", caret(1)), linux_desktop_state(WINDOW));

    host.compose("にほ", range(6, 6), vec![active_clause(0, 6)]);
    let composing = host.app().document().composition.clone();
    host.commit_text("日本");

    assert_eq!(
        composing,
        Some(Composition {
            range: range(1, 7),
            text: "にほ".to_owned(),
            selection_in_text: range(6, 6),
            clauses: vec![active_clause(0, 6)],
        })
    );
    assert_eq!(
        *host.app().document(),
        PlainDocument {
            text: "a日本b".to_owned(),
            selection: caret(7),
            composition: None,
            reports_its_changes: false,
            reported: Vec::new(),
        }
    );
}

#[test]
fn the_host_ends_the_composition_itself_when_the_app_asks() {
    let mut host = TestHost::new(editing_app("ab", caret(1)), linux_desktop_state(WINDOW));
    host.compose("x", range(1, 1), Vec::new());

    host.set_window_focus(false);

    assert_eq!(host.app().document().text, "axb");
    assert_eq!(host.app().document().composition, None);
}

#[test]
fn deleting_around_the_caret_removes_bytes_on_both_sides() {
    let mut host = TestHost::new(editing_app("abcdef", caret(3)), linux_desktop_state(WINDOW));

    host.delete_surrounding(2, 1);

    assert_eq!(host.app().document().text, "aef");
    assert_eq!(host.app().document().selection, caret(1));
}

#[test]
fn the_input_system_moves_the_selection() {
    let mut host = TestHost::new(editing_app("abcdef", caret(3)), linux_desktop_state(WINDOW));

    host.set_selection(InputSelection {
        anchor: InputOffset(5),
        head: InputOffset(2),
    });

    let document = host.text_input().unwrap();
    assert_eq!(document.text(), "abcdef");
    assert_eq!(
        document.selection(),
        InputSelection {
            anchor: InputOffset(5),
            head: InputOffset(2),
        }
    );
}

#[test]
#[should_panic(expected = "only while the app has started text input")]
fn the_input_system_changes_nothing_while_text_input_is_stopped() {
    let app = RecordingApp::new().with_document("café", caret(0));
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.commit_text("x");
}

#[test]
#[should_panic(expected = "selection gave InputOffset(4), which is not on a character boundary")]
fn a_document_offset_inside_a_character_fails() {
    let mut app = RecordingApp::new().with_document("café", caret(0));
    app.document.as_mut().unwrap().selection = caret(4);
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    let _ = host.text_input().unwrap().selection();
}

#[test]
#[should_panic(expected = "which is not strictly Forward")]
fn a_unit_boundary_that_does_not_move_fails() {
    let app = RecordingApp::new().with_document("café", caret(0));
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    let _ = host.text_input().unwrap().unit_boundary(
        InputOffset(1),
        TextUnit::Word,
        TextDirection::Forward,
    );
}
