use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, FocusCause, FocusRequest,
    FocusSeen, Role, ViewsSeen, WrappedFocusRequest,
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

const fn held_for_text_area() -> WrappedFocusRequest {
    WrappedFocusRequest::for_text_control(TEXT_AREA)
}

#[test]
fn a_raise_asked_with_the_request_for_the_text_area_is_given_once_the_focus_is_seen_there() {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    held.raise_keyboard_on_arrival();

    assert_eq!(
        held.take(),
        Some(FocusRequest::MoveTo {
            control: TEXT_AREA,
            cause: FocusCause::App,
        })
    );
    assert!(held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_request_was_replaced_by_one_for_another_control_raises_nothing_on_a_later_move_to_the_text_area()
 {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    held.raise_keyboard_on_arrival();
    held.ask(FIELD, FocusCause::App, Some(BUTTON));

    assert_eq!(
        held.take(),
        Some(FocusRequest::MoveTo {
            control: FIELD,
            cause: FocusCause::App,
        })
    );
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(FIELD)));
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(BUTTON)));
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_request_was_dropped_by_asking_for_the_focused_control_raises_nothing_later() {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    held.raise_keyboard_on_arrival();
    held.ask(FIELD, FocusCause::Key, Some(FIELD));

    assert_eq!(held.take(), None);
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_whose_taken_request_the_kit_did_not_carry_out_raises_nothing_on_a_later_move_to_the_text_area()
 {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    held.raise_keyboard_on_arrival();
    let _ = held.take();

    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(BUTTON)));
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_asked_while_the_move_to_the_text_area_is_under_way_is_given_once_the_focus_arrives() {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::Pointer, Some(FIELD));
    let _ = held.take();
    held.raise_keyboard_on_arrival();

    assert!(held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_taken_request_keeps_its_raise_while_the_text_area_is_not_described() {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    held.raise_keyboard_on_arrival();
    let _ = held.take();

    assert!(!held.keyboard_rises_as_views_settle(&views_with_focus_on(BUTTON, &[FIELD, BUTTON])));
    assert!(held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_asked_with_no_request_for_the_text_area_is_not_held() {
    let mut held = held_for_text_area();
    held.raise_keyboard_on_arrival();
    held.ask(FIELD, FocusCause::App, Some(BUTTON));
    let _ = held.take();
    held.raise_keyboard_on_arrival();
    held.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    let _ = held.take();

    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_under_way_is_dropped_by_an_ask_for_the_control_the_focus_is_on() {
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(FIELD));
    held.raise_keyboard_on_arrival();
    let _ = held.take();
    held.ask(FIELD, FocusCause::Pointer, Some(FIELD));

    assert_eq!(held.take(), None);
    assert!(!held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}

#[test]
fn a_raise_under_way_while_the_text_area_is_not_described_rises_when_the_focus_is_there_once_it_is()
{
    let mut held = held_for_text_area();
    held.ask(TEXT_AREA, FocusCause::App, Some(BUTTON));
    held.raise_keyboard_on_arrival();
    let _ = held.take();

    assert!(!held.keyboard_rises_as_views_settle(&views_with_focus_on(BUTTON, &[FIELD, BUTTON])));
    assert!(!held.keyboard_rises_as_views_settle(&views_with_focus_on(FIELD, &[FIELD, BUTTON])));
    assert!(held.keyboard_rises_as_views_settle(&all_described_with_focus_on(TEXT_AREA)));
}
