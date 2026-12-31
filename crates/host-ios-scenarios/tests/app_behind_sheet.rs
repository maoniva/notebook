use std::time::Duration;

use geometry::{Insets, Point, Rect, Size};
use host_apple::{ScrollerHost, SlotArea, StartingState, Utf16Range, ViewSize};
use host_contract::{
    Appearance, Capitalize, ClipboardContent, ClipboardRepresentation, HostEventKind, HostRequest,
    HostTime, InputContentType, ReturnKey, ServiceFailure, SheetArea, TextCommand, TextDirection,
    TextInputRequest, TextUnit,
};
use host_ios::IOS_ABILITIES;
use host_ios_scenarios::AppBehindSheet;
use host_shared::{PlatformClipboard, fallback_preferences};
use host_test_apps::{DocumentApp, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD, finger_tap};

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const SHEET: SheetArea = SheetArea {
    size: Size::new(402.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

const NOTE_TEXT: InputContentType = InputContentType {
    multiline: true,
    autocorrect: true,
    spellcheck: true,
    capitalize: Capitalize::Sentences,
    return_key: ReturnKey::NewLine,
};
const NOTE_STARTS: TextInputRequest = TextInputRequest::Start {
    content_type: NOTE_TEXT,
    scroller: None,
};

type Host = ScrollerHost<AppBehindSheet<DocumentApp>>;

fn note_behind_the_sheet() -> Host {
    let note = DocumentApp::holding("note", (4, 4)).responding(|kind: &HostEventKind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::TextInput(NOTE_STARTS)],
        _ => Vec::new(),
    });
    let mut host = ScrollerHost::new(
        AppBehindSheet::new(note),
        StartingState {
            view: ViewSize {
                width: 402.0,
                height: 874.0,
                scale: 3.0,
                window_buttons: None,
                covered: Insets::default(),
            },
            abilities: IOS_ABILITIES,
            preferences: fallback_preferences(Appearance::Light),
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            window_focused: false,
        },
        AT_START,
    );
    host.frame(LATER);
    host.take_sheet_change();
    host.set_sheet_under_keyboard(SHEET, 0.0, LATER);
    host.frame(LATER);
    host
}

fn tap(host: &mut Host, position: Point) {
    for finger in finger_tap(position) {
        host.send_pointer(finger, LATER);
    }
    host.frame(LATER);
}

fn type_text(host: &mut Host, typed: &str) {
    host.with_text_input_at(LATER, |document| document.insert_text(typed, None));
}

fn text(host: &mut Host) -> Option<String> {
    host.with_text_input_at(LATER, |document| {
        document.text(Utf16Range {
            start: 0,
            end: document.len(),
        })
    })
}

#[test]
fn text_input_is_the_apps_until_the_pages_field_has_the_focus() {
    let mut host = note_behind_the_sheet();
    assert_eq!(host.take_text_input_requests(), [NOTE_STARTS]);
    assert_eq!(text(&mut host).as_deref(), Some("note"));

    tap(&mut host, POINT_IN_SHEET_FIELD);
    let requests = host.take_text_input_requests();
    type_text(&mut host, "word");

    assert_eq!(requests.last(), Some(&TextInputRequest::RaiseKeyboard));
    assert!(host.text_input_lies_in_sheet());
    assert_eq!(text(&mut host).as_deref(), Some("word"));
}

#[test]
fn a_command_of_the_keyboard_reaches_the_pages_field_and_not_the_app() {
    let mut host = note_behind_the_sheet();
    tap(&mut host, POINT_IN_SHEET_FIELD);
    type_text(&mut host, "word");

    let delete = TextCommand::Delete {
        direction: TextDirection::Backward,
        unit: TextUnit::Character,
    };
    host.send_typed_command(delete, LATER);

    assert_eq!(text(&mut host).as_deref(), Some("wor"));
}

#[test]
fn text_input_is_the_apps_again_after_the_sheet_closed() {
    let mut host = note_behind_the_sheet();
    tap(&mut host, POINT_IN_SHEET_FIELD);
    host.take_text_input_requests();

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert_eq!(
        host.take_text_input_requests(),
        [TextInputRequest::Stop, NOTE_STARTS]
    );
    type_text(&mut host, "s");
    assert_eq!(text(&mut host).as_deref(), Some("notes"));
}

#[test]
fn text_input_is_the_apps_again_after_the_person_dismissed_the_sheet() {
    let mut host = note_behind_the_sheet();
    tap(&mut host, POINT_IN_SHEET_FIELD);
    host.take_text_input_requests();

    host.dismiss_sheet(LATER);
    host.frame(LATER);

    assert_eq!(
        host.take_text_input_requests(),
        [TextInputRequest::Stop, NOTE_STARTS]
    );
    type_text(&mut host, "s");
    assert_eq!(text(&mut host).as_deref(), Some("notes"));
}

#[derive(Debug)]
struct HeldText(&'static str);

impl PlatformClipboard for HeldText {
    fn write(&mut self, _: &ClipboardContent) -> Result<(), ServiceFailure> {
        Ok(())
    }

    fn read(&mut self, _: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        Ok(ClipboardContent {
            representations: vec![ClipboardRepresentation::plain_text(self.0)],
        })
    }
}

#[test]
fn a_paste_goes_into_the_pages_field_and_not_into_the_app() {
    let mut host = note_behind_the_sheet();
    host.use_clipboard(Box::new(HeldText("pasted")));
    tap(&mut host, POINT_IN_SHEET_FIELD);

    host.send_text_command(TextCommand::Paste, LATER);
    host.end_layout_pass(LATER);
    host.frame(LATER);
    assert_eq!(text(&mut host).as_deref(), Some("pasted"));

    host.send_platform_paste_control_press(LATER);
    host.end_layout_pass(LATER);
    host.frame(LATER);
    assert_eq!(text(&mut host).as_deref(), Some("pastedpasted"));

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);
    assert_eq!(text(&mut host).as_deref(), Some("note"));
}

#[test]
fn the_sheet_gives_its_paste_control_a_slot_beside_its_field() {
    let host = note_behind_the_sheet();

    let places: Vec<Rect> = (host.views_in_place(SlotArea::Sheet).iter())
        .map(|laid| laid.place.rect)
        .collect();

    assert_eq!(
        places,
        [Rect::new(Point::new(280.0, 156.0), Size::new(80.0, 36.0))]
    );
    assert_eq!(host.views_in_place(SlotArea::App), []);
}
