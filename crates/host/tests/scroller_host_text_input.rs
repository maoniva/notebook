use std::time::Duration;

use geometry::{Insets, Point};
use host::apple::{ScrollerHost, StartingState, Utf16Range, ViewSize};
use host::ios::IOS_ABILITIES;
use host_contract::{
    Appearance, Capitalize, EventOutcome, HitKind, HostEventKind, HostRequest, HostTime,
    InputChanges, InputContentType, Key, KeyEvent, KeyState, Modifiers, NamedKey, Preferences,
    ReturnKey, ScrollReason, ScrollerMotion, TextCommand, TextDirection, TextInputRequest,
    TextUnit,
};

use crate::document_app::DocumentApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const NOTE_TEXT: InputContentType = InputContentType {
    multiline: true,
    autocorrect: true,
    spellcheck: true,
    capitalize: Capitalize::Sentences,
    return_key: ReturnKey::NewLine,
};

const DELETE_BACKWARD: TextCommand = TextCommand::Delete {
    direction: TextDirection::Backward,
    unit: TextUnit::Character,
};

const SELECTION_CHANGED: TextInputRequest = TextInputRequest::Changed(InputChanges {
    text: false,
    selection: true,
    geometry: false,
});

const TEXT_CHANGED: TextInputRequest = TextInputRequest::Changed(InputChanges {
    text: true,
    selection: true,
    geometry: false,
});

fn hosting(app: DocumentApp) -> ScrollerHost<DocumentApp> {
    ScrollerHost::new(
        app,
        StartingState {
            view: ViewSize {
                width: 375.0,
                height: 812.0,
                scale: 3.0,
                covered: Insets::ZERO,
            },
            abilities: IOS_ABILITIES,
            preferences: Preferences {
                appearance: Appearance::Light,
                double_click_interval: Duration::from_millis(500),
                caret_blink_interval: Some(Duration::from_millis(500)),
                reduce_motion: false,
                body_text_size: 13,
            },
        },
        AT_START,
    )
}

const fn arrow_left() -> KeyEvent {
    KeyEvent {
        key: Key::Named(NamedKey::ArrowLeft),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

#[test]
fn what_the_app_asks_of_text_input_is_handed_over_in_order_with_changes_in_a_row_as_one() {
    let mut host = hosting(
        DocumentApp::holding("ab", (0, 0)).responding(|kind| match kind {
            HostEventKind::Started(_) => {
                vec![HostRequest::TextInput(TextInputRequest::Start(NOTE_TEXT))]
            }
            HostEventKind::Key(_) => vec![
                HostRequest::TextInput(SELECTION_CHANGED),
                HostRequest::TextInput(TextInputRequest::Changed(InputChanges {
                    text: false,
                    selection: false,
                    geometry: true,
                })),
            ],
            _ => Vec::new(),
        }),
    );

    let outcome = host.send_key(arrow_left(), LATER);

    assert_eq!(outcome, EventOutcome::Handled);
    assert!(host.wants_text_input_followed() && host.wants_layout());
    assert_eq!(
        host.take_text_input_requests(),
        [
            TextInputRequest::Start(NOTE_TEXT),
            TextInputRequest::Changed(InputChanges {
                text: false,
                selection: true,
                geometry: true,
            }),
        ]
    );
    assert!(!host.wants_text_input_followed());
    assert_eq!(host.take_text_input_requests(), []);
}

#[test]
fn a_change_made_by_a_command_the_platform_typed_is_not_handed_back() {
    let mut host = hosting(
        DocumentApp::holding("ab", (2, 2)).responding(|kind| match kind {
            HostEventKind::TextCommand(_) => vec![HostRequest::TextInput(TEXT_CHANGED)],
            _ => Vec::new(),
        }),
    );

    host.send_typed_command(DELETE_BACKWARD, LATER);
    let after_typed = host.take_text_input_requests();
    host.send_text_command(TextCommand::SelectAll, LATER);
    let after_menu = host.take_text_input_requests();

    assert_eq!(after_typed, []);
    assert_eq!(after_menu, [TEXT_CHANGED]);
    assert_eq!(
        host.app().events[1..],
        [
            HostEventKind::TextCommand(DELETE_BACKWARD),
            HostEventKind::TextCommand(TextCommand::SelectAll),
        ]
    );
}

#[test]
fn the_platform_reads_and_changes_the_document_in_utf16_code_units() {
    let mut host = hosting(DocumentApp::holding("a😀b", (0, 0)));

    let length = host.with_text_input_at(AT_START, |document| document.len());
    host.with_text_input_at(AT_START, |document| {
        document.insert_text("é", Some(Utf16Range { start: 1, end: 3 }));
    });

    assert_eq!(length, Some(4));
    assert_eq!(host.app().text, "aéb");
}

#[test]
fn the_app_s_scroller_offset_is_the_move_it_asked_for_before_the_move_is_handed_over() {
    let mut host = hosting(
        DocumentApp::holding("ab", (0, 0)).responding(|kind| match kind {
            HostEventKind::Key(_) => vec![HostRequest::SetScroller {
                extent: 4000.0,
                scroller_offset: 300.0,
                reason: ScrollReason::Reveal,
            }],
            _ => Vec::new(),
        }),
    );

    host.move_scroller(120.0, ScrollerMotion::Dragging, LATER);
    let after_move = host.app_scroller_offset();
    host.send_key(arrow_left(), LATER);
    let after_request = host.app_scroller_offset();
    host.take_scroller_change();

    assert_eq!(
        (after_move, after_request, host.app_scroller_offset()),
        (120.0, 300.0, 300.0)
    );
}

#[test]
fn what_lies_under_a_point_is_the_app_s_answer() {
    let mut app = DocumentApp::holding("ab", (0, 0));
    app.hit_kind = HitKind::Control;
    let host = hosting(app);

    assert_eq!(host.hit_kind(Point::new(10.0, 10.0)), HitKind::Control);
}
