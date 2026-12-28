use std::time::Duration;

use geometry::{Insets, Point};
use host_apple::{ScrollViewPlace, ScrollerHost, StartingState, Utf16Range, ViewSize};
use host_contract::{
    App, Appearance, Capitalize, CorrectedWords, EventOutcome, HitKind, HostEventKind, HostRequest,
    HostTime, InputChanges, InputContentType, Key, KeyEvent, KeyState, Modifiers, NamedKey,
    PlatformReplacement, Preferences, RequestId, ReturnKey, ScrollAxis, ScrollBar, Scroller,
    ScrollerMotion, ScrollerMove, ScrollerName, ServiceFailure, ServiceRequest, ServiceResult,
    TextCommand, TextDirection, TextInputRequest, TextUnit,
};
use host_ios::IOS_ABILITIES;
use host_shared::{MisspelledWordsFound, PlatformSpellingSuggester, SpellingsSuggested};

use host_test_apps::{DocumentApp, RecordingApp};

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

fn hosting<A: App>(app: A) -> ScrollerHost<A> {
    ScrollerHost::new(
        app,
        StartingState {
            view: ViewSize {
                width: 375.0,
                height: 812.0,
                scale: 3.0,
                window_buttons: None,
                covered: Insets::ZERO,
            },
            abilities: IOS_ABILITIES,
            preferences: Preferences {
                appearance: Appearance::Light,
                double_click_interval: Duration::from_millis(500),
                caret_blink_interval: Some(Duration::from_millis(500)),
                reduce_motion: false,
                body_text_size: 13,
                time_zone: host_contract::TimeZoneOffsets::utc(),
                replaces_misspelled_words: false,
                capitalizes_sentences: false,
            },
            window_focused: false,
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
                vec![HostRequest::TextInput(TextInputRequest::Start {
                    content_type: NOTE_TEXT,
                    scroller: None,
                })]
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
            TextInputRequest::Start {
                content_type: NOTE_TEXT,
                scroller: None,
            },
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
fn the_platform_s_undo_manager_asks_the_document_and_sends_one_command_for_each_call() {
    let mut app = DocumentApp::holding("ab", (2, 2));
    app.has_step_to_undo = true;
    app.has_step_to_redo = true;
    let mut host = hosting(app);

    assert_eq!((host.can_undo(LATER), host.can_redo(LATER)), (true, true));
    host.undo(LATER);
    host.redo(LATER);

    assert_eq!(
        host.app().events[1..],
        [
            HostEventKind::TextCommand(TextCommand::Undo),
            HostEventKind::TextCommand(TextCommand::Redo),
        ]
    );
}

#[test]
fn the_platform_s_undo_manager_sends_nothing_where_the_document_has_no_step() {
    let mut host = hosting(DocumentApp::holding("ab", (2, 2)));

    assert_eq!((host.can_undo(LATER), host.can_redo(LATER)), (false, false));
    assert_eq!(
        (host.undo(LATER), host.redo(LATER)),
        (EventOutcome::Ignored, EventOutcome::Ignored)
    );

    assert_eq!(host.app().events[1..], []);
}

#[test]
fn the_platform_s_undo_manager_sends_nothing_while_nothing_takes_text() {
    let mut host = hosting(RecordingApp::responding(|_| Vec::new()));

    assert_eq!((host.can_undo(LATER), host.can_redo(LATER)), (false, false));
    assert_eq!(
        (host.undo(LATER), host.redo(LATER)),
        (EventOutcome::Ignored, EventOutcome::Ignored)
    );

    assert_eq!(host.app().event_kinds()[1..], []);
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

const NOTEBOOK: ScrollerName = ScrollerName("notebook");

const fn notebook_at(scroller_offset: f64, moved: ScrollerMove) -> HostRequest {
    HostRequest::SetScroller(Scroller {
        name: NOTEBOOK,
        axis: ScrollAxis::Vertical,
        region: geometry::Rect::new(
            geometry::Point::new(0.0, 0.0),
            geometry::Size::new(375.0, 812.0),
        ),
        extent: 4000.0,
        scroller_offset,
        scroll_bar: ScrollBar::Shown,
        moved,
    })
}

#[test]
fn a_scroller_s_offset_for_the_app_is_the_move_the_app_asked_for_before_the_move_is_handed_over() {
    let mut host = hosting(
        DocumentApp::holding("ab", (0, 0)).responding(|kind| match kind {
            HostEventKind::Started(_) => vec![
                notebook_at(0.0, ScrollerMove::Jump),
                HostRequest::TextInput(TextInputRequest::Start {
                    content_type: NOTE_TEXT,
                    scroller: Some(NOTEBOOK),
                }),
            ],
            HostEventKind::Key(_) => vec![notebook_at(300.0, ScrollerMove::Animate)],
            _ => Vec::new(),
        }),
    );
    host.take_scroller_changes();

    host.move_scroller(place(NOTEBOOK, 120.0, ScrollerMotion::Dragging), LATER);
    let after_move = host.app_scroller_offset(NOTEBOOK);
    host.send_key(arrow_left(), LATER);
    let after_request = host.app_scroller_offset(NOTEBOOK);
    host.take_scroller_changes();

    assert_eq!(
        (
            after_move,
            after_request,
            host.app_scroller_offset(NOTEBOOK)
        ),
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

const fn place(
    scroller: ScrollerName,
    scroller_offset: f64,
    motion: ScrollerMotion,
) -> ScrollViewPlace {
    ScrollViewPlace {
        scroller,
        scroller_offset,
        motion,
    }
}

#[derive(Debug)]
struct SuggesterAtOnce;

impl PlatformSpellingSuggester for SuggesterAtOnce {
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound) {
        let start = text.find("teh").expect("the text holds the word");
        found(std::iter::once(start..start + 3).collect());
    }

    fn suggest_spellings(
        &mut self,
        text: String,
        word: std::ops::Range<usize>,
        suggested: SpellingsSuggested,
    ) {
        assert_eq!(&text[word], "teh");
        suggested(vec!["the".to_owned(), "ten".to_owned()]);
    }
}

fn answers_of_a_host_that_finds_and_suggests(services: Vec<ServiceRequest>) -> Vec<ServiceResult> {
    let mut host = hosting(RecordingApp::responding(move |kind| match kind {
        HostEventKind::Started(_) => (1..)
            .zip(services.clone())
            .map(|(id, service)| HostRequest::Service {
                id: RequestId(id),
                service,
            })
            .collect(),
        _ => Vec::new(),
    }));
    host.use_spelling_suggester(Box::new(SuggesterAtOnce));

    host.end_layout_pass(AT_START);
    host.pass_thread_wakes(LATER);

    let mut answered: Vec<(u64, ServiceResult)> = host
        .app()
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            HostEventKind::ServiceReply { id, result } => Some((id.0, result.clone())),
            _ => None,
        })
        .collect();
    answered.sort_by_key(|(id, _)| *id);
    answered.into_iter().map(|(_, result)| result).collect()
}

#[test]
fn a_host_that_finds_and_suggests_answers_both_and_learns_no_word() {
    let answered = answers_of_a_host_that_finds_and_suggests(vec![
        ServiceRequest::FindMisspelledWords {
            text: "é teh".to_owned(),
        },
        ServiceRequest::SuggestSpellings {
            text: "é teh".to_owned(),
            word: 3..6,
        },
        ServiceRequest::LearnSpelling {
            word: "teh".to_owned(),
        },
    ]);

    assert_eq!(
        answered,
        [
            ServiceResult::MisspelledWordsFound(std::iter::once(3..6).collect()),
            ServiceResult::SpellingsSuggested(vec!["the".to_owned(), "ten".to_owned()]),
            ServiceResult::Failed(ServiceFailure::Unavailable),
        ]
    );
}

#[test]
fn a_host_that_finds_and_suggests_gives_a_sentence_its_capital_when_asked_and_replaces_nothing_else()
 {
    let typed = |with_capitals| ServiceRequest::ReplaceTyped {
        text: "Éa. teh ".to_owned(),
        replaceable: 5..9,
        corrected_words: CorrectedWords::all(),
        with_capitals,
    };

    assert_eq!(
        answers_of_a_host_that_finds_and_suggests(vec![typed(true), typed(false)]),
        [
            ServiceResult::TypedReplaced(vec![PlatformReplacement {
                range: 5..8,
                text: "Teh".to_owned(),
            }]),
            ServiceResult::Failed(ServiceFailure::Unavailable),
        ]
    );
}
