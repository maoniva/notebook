use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use geometry::{Insets, Size};
use std::cell::RefCell;
use std::rc::Rc;

use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_contract::{
    Appearance, AppearanceAsked, ClipboardContent, ClipboardRepresentation, HostEventKind,
    HostRequest, HostTime, MenuBar, MenuBarEntry, MenuBarItem, MenuBarItemEnabled, MenuBarMenu,
    PlatformReplacement, PointerShape, Preferences, RequestId, ScreenPosition, ServiceFailure,
    ServiceRequest, ServiceResult, WindowPlace,
};
use host_macos::MACOS_ABILITIES;
use host_shared::{
    MisspelledWordsFound, PlatformClipboard, PlatformHaptics, PlatformMisspelledWordFinder,
    PlatformSpellChecker, SpellingsSuggested, TypedTextReplaced,
};

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const AT_100: HostTime = HostTime(Duration::from_millis(100));
const AT_499: HostTime = HostTime(Duration::from_millis(499));
const AT_500: HostTime = HostTime(Duration::from_millis(500));
const AT_900: HostTime = HostTime(Duration::from_millis(900));

const WINDOW: ViewSize = ViewSize {
    width: 800.0,
    height: 600.0,
    scale: 2.0,
    window_buttons: None,
    covered: Insets {
        top: 32.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    },
};

fn fallback_preferences() -> Preferences {
    Preferences {
        appearance: Appearance::Light,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
        body_text_size: 13,
        time_zone: host_contract::TimeZoneOffsets::utc(),
        replaces_misspelled_words: false,
    }
}

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        StartingState {
            view: WINDOW,
            abilities: MACOS_ABILITIES,
            preferences: fallback_preferences(),
            window_focused: false,
        },
        AT_START,
    )
}

#[derive(Debug, Default)]
struct HeldText(Vec<ClipboardRepresentation>);

impl PlatformClipboard for HeldText {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        self.0.clone_from(&content.representations);
        Ok(())
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let representations = formats
            .iter()
            .filter_map(|format| self.0.iter().find(|held| held.format == *format).cloned())
            .collect();
        Ok(ClipboardContent { representations })
    }
}

#[test]
fn clipboard_requests_are_answered_from_the_platform_s_clipboard_when_the_layout_pass_ends() {
    let written = ClipboardContent {
        representations: vec![ClipboardRepresentation::plain_text("two words")],
    };
    let mut host = asking(move |kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::Service {
                id: RequestId(1),
                service: ServiceRequest::WriteClipboard(written.clone()),
            },
            HostRequest::Service {
                id: RequestId(2),
                service: ServiceRequest::ReadClipboard {
                    formats: vec![
                        "com.example.app.fragment".to_owned(),
                        "text/plain;charset=utf-8".to_owned(),
                    ],
                },
            },
        ],
        _ => Vec::new(),
    });
    host.use_clipboard(Box::new(HeldText::default()));

    host.end_layout_pass(AT_100);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ServiceReply {
                id: RequestId(1),
                result: ServiceResult::ClipboardWritten,
            },
            HostEventKind::ServiceReply {
                id: RequestId(2),
                result: ServiceResult::ClipboardRead(ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text("two words")],
                }),
            },
        ]
    );
}

#[test]
fn a_haptic_is_unavailable_beside_a_clipboard() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Service {
            id: RequestId(3),
            service: ServiceRequest::PlayHaptic(host_contract::Haptic::Armed),
        }],
        _ => Vec::new(),
    });
    host.use_clipboard(Box::new(HeldText::default()));

    host.end_layout_pass(AT_100);

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(3),
            result: ServiceResult::Failed(ServiceFailure::Unavailable),
        }]
    );
}

#[derive(Debug, Default)]
struct PlayedHaptics(Rc<RefCell<Vec<host_contract::Haptic>>>);

impl PlatformHaptics for PlayedHaptics {
    fn play(&mut self, haptic: host_contract::Haptic) {
        self.0.borrow_mut().push(haptic);
    }
}

#[test]
fn a_haptic_is_played_by_the_platform_s_haptics_and_answered_played() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::Service {
                id: RequestId(4),
                service: ServiceRequest::PlayHaptic(host_contract::Haptic::Armed),
            },
            HostRequest::Service {
                id: RequestId(5),
                service: ServiceRequest::PlayHaptic(host_contract::Haptic::Disarmed),
            },
        ],
        _ => Vec::new(),
    });
    let played = PlayedHaptics::default();
    let heard = Rc::clone(&played.0);
    host.use_haptics(Box::new(played));

    host.end_layout_pass(AT_100);

    assert_eq!(
        *heard.borrow(),
        [
            host_contract::Haptic::Armed,
            host_contract::Haptic::Disarmed
        ]
    );
    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ServiceReply {
                id: RequestId(4),
                result: ServiceResult::HapticPlayed,
            },
            HostEventKind::ServiceReply {
                id: RequestId(5),
                result: ServiceResult::HapticPlayed,
            },
        ]
    );
}

#[test]
fn the_app_is_woken_once_when_the_last_time_it_asked_for_has_come() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::WakeAt(AT_900), HostRequest::WakeAt(AT_500)],
        _ => Vec::new(),
    });

    let asked = host.wake_at();
    host.wake_if_due(AT_499);
    let early = host.app().event_kinds().len();
    host.wake_if_due(AT_500);
    host.wake_if_due(AT_900);

    assert_eq!(asked, Some(AT_500));
    assert_eq!(early, 1);
    assert_eq!(host.app().event_kinds()[1..], [HostEventKind::Wake]);
    assert_eq!(host.app().events[1].time, AT_500);
    assert_eq!(host.wake_at(), None);
}

#[test]
fn the_last_appearance_asked_for_is_handed_over_once_and_the_platforms_own_goes_on_being_reported()
{
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::SetAppearance(AppearanceAsked::PlatformsOwn),
            HostRequest::SetAppearance(AppearanceAsked::Always(Appearance::Dark)),
        ],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_appearance(),
        Some(AppearanceAsked::Always(Appearance::Dark))
    );
    assert_eq!(host.take_appearance(), None);
    assert_eq!(host.state().preferences.appearance, Appearance::Light);
}

#[test]
fn the_last_pointer_shape_asked_for_is_handed_over_once() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::PointerShape(PointerShape::Hand),
            HostRequest::PointerShape(PointerShape::Text),
        ],
        _ => Vec::new(),
    });

    assert_eq!(host.take_pointer_shape(), Some(PointerShape::Text));
    assert_eq!(host.take_pointer_shape(), None);
}

#[test]
fn the_window_s_place_is_sent_only_when_it_changed() {
    let mut host = asking(|_| Vec::new());
    let place = WindowPlace {
        size: Size::new(800.0, 600.0),
        position: Some(ScreenPosition { x: 40, y: 860 }),
        maximised: false,
    };
    let moved = WindowPlace {
        position: Some(ScreenPosition { x: 60, y: 860 }),
        ..place
    };

    host.report_window_place(place, AT_100);
    host.report_window_place(place, AT_500);
    host.report_window_place(moved, AT_900);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::WindowPlaced(place),
            HostEventKind::WindowPlaced(moved),
        ]
    );
}

#[test]
fn the_formats_the_app_checks_the_clipboard_for_are_handed_over_once_for_the_platform_s_paste_control()
 {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Service {
            id: RequestId(1),
            service: ServiceRequest::CheckClipboard {
                formats: vec![
                    "org.example.own-format".to_owned(),
                    "text/plain;charset=utf-8".to_owned(),
                ],
            },
        }],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_pasted_formats(),
        Some(vec![
            "org.example.own-format".to_owned(),
            "text/plain;charset=utf-8".to_owned(),
        ])
    );
    assert_eq!(host.take_pasted_formats(), None);
}

#[derive(Clone, Debug, Default)]
struct SharedWithOtherApps(Rc<RefCell<HeldText>>);

impl PlatformClipboard for SharedWithOtherApps {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        self.0.borrow_mut().write(content)
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        self.0.borrow_mut().read(formats)
    }
}

fn item_named(action: &str, enabled: MenuBarItemEnabled) -> MenuBarItem {
    MenuBarItem {
        label: action.to_owned(),
        key: None,
        action: action.to_owned(),
        enabled,
        checked: false,
    }
}

fn item_for(action: &str, enabled: MenuBarItemEnabled) -> MenuBarEntry {
    MenuBarEntry::Item(item_named(action, enabled))
}

fn menu_bar_with_an_edit_menu() -> MenuBar {
    let menus = vec![MenuBarMenu {
        title: "Edit".to_owned(),
        entries: vec![
            item_for("undo", MenuBarItemEnabled::Never),
            MenuBarEntry::Separator,
            item_for(
                "paste",
                MenuBarItemEnabled::WhileClipboardHolds(vec![
                    "text/plain;charset=utf-8".to_owned(),
                ]),
            ),
            item_for("find", MenuBarItemEnabled::Always),
            MenuBarEntry::Submenu(MenuBarMenu {
                title: "Spelling".to_owned(),
                entries: vec![
                    item_for("check spelling", MenuBarItemEnabled::Always),
                    item_for("learn spelling", MenuBarItemEnabled::Never),
                ],
            }),
        ],
    }];
    MenuBar {
        application_menu: vec![item_named("appearance", MenuBarItemEnabled::Always)],
        menus,
    }
}

fn host_with_an_edit_menu_in_the_menu_bar() -> ScrollerHost<RecordingApp> {
    asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::SetMenuBar(menu_bar_with_an_edit_menu())],
        _ => Vec::new(),
    })
}

#[test]
fn a_paste_s_item_is_enabled_once_another_app_fills_an_empty_clipboard_with_no_word_to_the_app() {
    let mut host = host_with_an_edit_menu_in_the_menu_bar();
    let mut another_app = SharedWithOtherApps::default();
    host.use_clipboard(Box::new(another_app.clone()));
    let enabled = |host: &mut ScrollerHost<RecordingApp>| {
        ["appearance", "undo", "paste", "find", "named by no item"]
            .map(|action| host.menu_bar_item_is_enabled(action))
    };

    let while_empty = enabled(&mut host);
    another_app
        .write(&ClipboardContent {
            representations: vec![ClipboardRepresentation::plain_text("two words")],
        })
        .expect("the clipboard takes it");
    let once_filled = enabled(&mut host);

    assert_eq!(while_empty, [true, false, false, true, false]);
    assert_eq!(once_filled, [true, false, true, true, false]);
    assert_eq!(host.app().event_kinds().len(), 1);
}

#[test]
fn the_menu_bar_is_handed_over_once_for_each_time_the_app_sets_it() {
    let mut host = host_with_an_edit_menu_in_the_menu_bar();

    let titles_and_labels = host.take_menu_bar().map(|menu_bar| {
        menu_bar
            .menus
            .iter()
            .map(|menu| {
                let labels: Vec<String> = menu.items().map(|item| item.label.clone()).collect();
                (menu.title.clone(), labels.join(", "))
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(
        titles_and_labels,
        Some(vec![(
            "Edit".to_owned(),
            "undo, paste, find, check spelling, learn spelling".to_owned()
        )])
    );
    assert_eq!(host.take_menu_bar(), None);
}

#[test]
fn an_item_of_a_submenu_is_enabled_as_the_app_says() {
    let mut host = host_with_an_edit_menu_in_the_menu_bar();

    assert!(host.menu_bar_item_is_enabled("check spelling"));
    assert!(!host.menu_bar_item_is_enabled("learn spelling"));
}

#[test]
fn a_paste_s_item_stays_enabled_on_a_host_with_no_clipboard() {
    let mut host = host_with_an_edit_menu_in_the_menu_bar();

    assert!(host.menu_bar_item_is_enabled("paste"));
}

#[derive(Debug, Default)]
struct CheckerOnAThread {
    answering: Rc<RefCell<Vec<std::thread::JoinHandle<()>>>>,
    asked: Rc<RefCell<Vec<String>>>,
}

impl PlatformMisspelledWordFinder for CheckerOnAThread {
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound) {
        let start = text.find("teh").expect("the text holds the word");
        let answering =
            std::thread::spawn(move || found(std::iter::once(start..start + 3).collect()));
        self.answering.borrow_mut().push(answering);
    }
}

impl PlatformSpellChecker for CheckerOnAThread {
    fn suggest_spellings(
        &mut self,
        text: String,
        word: std::ops::Range<usize>,
        suggested: SpellingsSuggested,
    ) {
        self.asked
            .borrow_mut()
            .push(format!("suggest for {}", &text[word]));
        suggested(vec!["the".to_owned(), "ten".to_owned()]);
    }

    fn replace_typed(
        &mut self,
        text: String,
        replaceable: std::ops::Range<usize>,
        with_corrected_words: bool,
        replaced: TypedTextReplaced,
    ) {
        self.asked.borrow_mut().push(format!(
            "replace in {}, corrected words {with_corrected_words}",
            &text[replaceable.clone()]
        ));
        replaced(vec![PlatformReplacement {
            range: replaceable,
            text: "the".to_owned(),
        }]);
    }

    fn learn_spelling(&mut self, word: String) {
        self.asked.borrow_mut().push(format!("learn {word}"));
    }

    fn ignore_spelling(&mut self, word: String) {
        self.asked.borrow_mut().push(format!("ignore {word}"));
    }
}

fn service_results(host: &ScrollerHost<RecordingApp>) -> Vec<ServiceResult> {
    let events = host.app().events.iter();
    events
        .filter_map(|event| match &event.kind {
            HostEventKind::ServiceReply { result, .. } => Some(result.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn suggestions_typed_text_and_words_to_learn_and_ignore_reach_the_checker_in_order_and_are_answered()
 {
    let word = || "teh".to_owned();
    let services = move || {
        [
            ServiceRequest::SuggestSpellings {
                text: "é teh".to_owned(),
                word: 3..6,
            },
            ServiceRequest::ReplaceTyped {
                text: "é teh".to_owned(),
                replaceable: 3..6,
                with_corrected_words: true,
            },
            ServiceRequest::LearnSpelling { word: word() },
            ServiceRequest::IgnoreSpelling { word: word() },
        ]
    };
    let mut host = asking(move |kind| match kind {
        HostEventKind::Started(_) => (1..)
            .zip(services())
            .map(|(id, service)| HostRequest::Service {
                id: RequestId(id),
                service,
            })
            .collect(),
        _ => Vec::new(),
    });
    let checker = CheckerOnAThread::default();
    let asked = Rc::clone(&checker.asked);
    host.use_spell_checker(Box::new(checker));

    host.end_layout_pass(AT_START);
    host.pass_thread_wakes(AT_100);

    assert_eq!(
        asked.take(),
        [
            "suggest for teh",
            "replace in teh, corrected words true",
            "learn teh",
            "ignore teh"
        ]
    );
    assert_eq!(
        service_results(&host),
        [
            ServiceResult::SpellingsSuggested(vec!["the".to_owned(), "ten".to_owned()]),
            ServiceResult::TypedReplaced(vec![PlatformReplacement {
                range: 3..6,
                text: "the".to_owned(),
            }]),
            ServiceResult::SpellingLearned,
            ServiceResult::SpellingIgnored,
        ]
    );
}

#[test]
fn a_checker_s_answer_from_another_thread_signals_the_host_and_reaches_the_app_once_with_no_wake() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Service {
            id: RequestId(4),
            service: ServiceRequest::FindMisspelledWords {
                text: "é teh".to_owned(),
            },
        }],
        _ => Vec::new(),
    });
    let checker = CheckerOnAThread::default();
    let answering = Rc::clone(&checker.answering);
    host.use_spell_checker(Box::new(checker));
    let replies_and_wakes = |host: &ScrollerHost<RecordingApp>| -> Vec<HostEventKind> {
        host.app()
            .events
            .iter()
            .map(|event| event.kind.clone())
            .filter(|kind| {
                matches!(
                    kind,
                    HostEventKind::ServiceReply { .. } | HostEventKind::WokenByThread
                )
            })
            .collect()
    };

    let signals = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&signals);
    host.signal_thread_wakes_with(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });

    host.end_layout_pass(AT_START);
    for thread in answering.take() {
        thread.join().expect("the checker answers");
    }
    assert_eq!(signals.load(Ordering::SeqCst), 1);
    host.pass_thread_wakes(AT_100);
    host.pass_thread_wakes(AT_500);

    assert_eq!(
        replies_and_wakes(&host),
        [HostEventKind::ServiceReply {
            id: RequestId(4),
            result: ServiceResult::MisspelledWordsFound(std::iter::once(3..6).collect()),
        }]
    );
}
