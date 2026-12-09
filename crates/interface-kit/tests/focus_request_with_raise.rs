use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, FocusCause, FocusRequest,
    FocusRequestWithRaise, FocusSeen, Role, ViewsSeen,
};

const TEXT_AREA: ControlId = ControlId::new("text area", 0);
const FIELD: ControlId = ControlId::new("field", 0);
const BUTTON: ControlId = ControlId::new("button", 0);

fn described(control: ControlId) -> ControlDescription {
    ControlDescription {
        id: control,
        parent: None,
        role: Role::Button,
        label: control.control.to_owned(),
        value: None,
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 20.0)),
        states: ControlStates::NONE,
        place_in_set: None,
        problem: None,
    }
}

fn views_with_focus_on(focused: ControlId, controls: &[ControlId]) -> ViewsSeen {
    let mut descriptions = ControlDescriptions::default();
    for &control in controls {
        descriptions.push(described(control));
    }
    ViewsSeen {
        descriptions,
        focus: FocusSeen {
            focused,
            ring_shows: false,
        },
    }
}

fn all_described_with_focus_on(focused: ControlId) -> ViewsSeen {
    views_with_focus_on(focused, &[TEXT_AREA, FIELD, BUTTON])
}

const fn request_for_text_area() -> FocusRequestWithRaise {
    FocusRequestWithRaise::for_text_control(TEXT_AREA)
}

#[test]
fn a_raise_asked_with_the_request_for_the_text_area_is_given_once_the_focus_is_seen_there() {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    request.raise_keyboard_on_arrival();

    assert_eq!(
        request.take(),
        Some(FocusRequest::MoveTo {
            control: TEXT_AREA,
            cause: FocusCause::App,
        })
    );
    assert!(request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_request_was_replaced_by_one_for_another_control_raises_nothing_on_a_later_move_to_the_text_area()
 {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    request.raise_keyboard_on_arrival();
    request.ask(FIELD, FocusCause::App, Some(BUTTON));

    assert_eq!(
        request.take(),
        Some(FocusRequest::MoveTo {
            control: FIELD,
            cause: FocusCause::App,
        })
    );
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(FIELD)));
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(BUTTON)));
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_request_was_dropped_by_asking_for_the_focused_control_raises_nothing_later() {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    request.raise_keyboard_on_arrival();
    request.ask(FIELD, FocusCause::Key, Some(FIELD));

    assert_eq!(request.take(), None);
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_taken_request_the_kit_did_not_carry_out_raises_nothing_on_a_later_move_to_the_text_area()
 {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    request.raise_keyboard_on_arrival();
    let _ = request.take();

    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(BUTTON)));
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_asked_while_the_move_to_the_text_area_is_under_way_is_given_once_the_focus_arrives() {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::Pointer, Some(FIELD));
    let _ = request.take();
    request.raise_keyboard_on_arrival();

    assert!(request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_asked_with_no_request_for_the_text_area_is_not_held() {
    let mut request = request_for_text_area();
    request.raise_keyboard_on_arrival();
    request.ask(FIELD, FocusCause::App, Some(BUTTON));
    let _ = request.take();
    request.raise_keyboard_on_arrival();
    request.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    let _ = request.take();

    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_under_way_is_dropped_by_an_ask_for_the_control_the_focus_is_on() {
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    request.raise_keyboard_on_arrival();
    let _ = request.take();
    request.ask(FIELD, FocusCause::Pointer, Some(FIELD));

    assert_eq!(request.take(), None);
    assert!(!request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_under_way_while_the_text_area_is_not_described_rises_when_the_focus_is_there_once_it_is()
{
    let mut request = request_for_text_area();
    request.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    request.raise_keyboard_on_arrival();
    let _ = request.take();

    assert!(
        !request.keyboard_rises_as_views_settle(&views_with_focus_on(BUTTON, &[FIELD, BUTTON]))
    );
    assert!(!request.keyboard_rises_as_views_settle(&views_with_focus_on(FIELD, &[FIELD, BUTTON])));
    assert!(request.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}
