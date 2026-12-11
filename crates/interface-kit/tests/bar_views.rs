use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, HostEventKind, NamedKey, PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{
    BarButtonContent, ControlState, DescribesControls, KitApp, Letters, Picture, PictureStep, Role,
    Theme, View, bar, bar_button, bar_divider, column, with_kit_fonts,
};
use text_layout::TextStyle;

use crate::drawn_words::{check_words, drawn_in_words, drawn_inside_the_bar};
use crate::support::{drawn, finger_event_of, key, outlines_of_focus_rings};
use crate::view_tree::{
    Action, Model, Values, at, drawn_presses, frame_at, pointer_at, presses, started_app,
};

pub fn lettered(label: &str) -> BarButtonContent {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: label,
            style: TextStyle::PLAIN,
        };
        BarButtonContent::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

pub fn worded(word: &str) -> BarButtonContent {
    with_kit_fonts(|fonts| BarButtonContent::worded(fonts, word, &Theme::LIGHT))
}

pub fn four_buttons_with_a_divider_among_them() -> Vec<View<Action>> {
    vec![
        bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
            .on_release(Action::PressedOuter),
        bar_button("i button", Theme::LIGHT, lettered("I"), true, true)
            .on_release(Action::PressedInner),
        bar_divider(Theme::LIGHT),
        bar_button("u button", Theme::LIGHT, lettered("U"), false, true).on_release(Action::Widen),
        bar_button("clear button", Theme::LIGHT, worded("Clear"), false, true)
            .on_release(Action::HideInner),
    ]
}

fn bar_of_four_buttons_and_a_divider(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        four_buttons_with_a_divider_among_them(),
    )
}

#[test]
fn a_bar_draws_its_soft_shadow_glass_and_edge_then_its_buttons_and_dividers_clipped_to_it() {
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
    let frame = app.draw_frame(frame_at(0));

    check_words(
        &drawn_in_words(&drawn(&frame)),
        &[
            "shadow 100,50 156x36 radius 18 drop 6 blur 16 #00000021",
            "rounded 100,50 156x36 radius 18 #fffefceb",
            "stroke 118,50.5 238,50.5 255.5,68 255.5,68 238,85.5 118,85.5 100.5,68 100.5,68 118,50.5 width 1 #37342c1f",
            "clip 100,50 156x36 radius 18",
            "  1 glyphs 113,73 #37342cff",
            "  rounded 133,55 26x26 radius 13 #e5e4e1ff",
            "  1 glyphs 144,73 #37342cff",
            "  rect 164,60 1x16 #37342c26",
            "  1 glyphs 178,73 #37342cff",
            "  5 glyphs 208,73 #37342cff",
        ],
    );
}

#[test]
fn a_hovered_button_fills_and_a_held_one_fills_darker_even_one_shown_on() {
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Move, 115.0, 60.0);
    check_words(
        &drawn_inside_the_bar(&app.draw_frame(frame_at(20)))[..2],
        &[
            "rounded 105,55 26x26 radius 13 #f1f0edff",
            "1 glyphs 113,73 #37342cff",
        ],
    );

    pointer_at(&mut app, 30, PointerPhase::Down, 115.0, 60.0);
    check_words(
        &drawn_inside_the_bar(&app.draw_frame(frame_at(40)))[..2],
        &[
            "rounded 105,55 26x26 radius 13 #dfdedbff",
            "1 glyphs 113,73 #37342cff",
        ],
    );

    pointer_at(&mut app, 50, PointerPhase::Up, 115.0, 60.0);
    pointer_at(&mut app, 60, PointerPhase::Down, 146.0, 60.0);
    check_words(
        &drawn_inside_the_bar(&app.draw_frame(frame_at(70)))[..3],
        &[
            "1 glyphs 113,73 #37342cff",
            "rounded 133,55 26x26 radius 13 #dfdedbff",
            "1 glyphs 144,73 #37342cff",
        ],
    );
}

const DOTS_AND_A_LINE: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(0.0, 12.0),
        PictureStep::LineTo(24.0, 12.0),
        PictureStep::Dot(12.0, 6.0, 2.0),
    ],
};

fn bar_of_a_picture(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_button(
            "dots button",
            Theme::LIGHT,
            BarButtonContent::pictured("Dots", DOTS_AND_A_LINE),
            false,
            true,
        )],
    )
}

#[test]
fn a_picture_is_scaled_from_its_grid_into_the_middle_of_its_button_and_drawn_in_the_ink() {
    let mut app = started_app(bar_of_a_picture, Size::new(400.0, 200.0), 1.0);

    check_words(
        &drawn_inside_the_bar(&app.draw_frame(frame_at(0))),
        &[
            "stroke 112,68 124,68 width 0.88 #37342cff",
            "rounded 117,64 2x2 radius 1 #37342cff",
        ],
    );
}

fn bar_and_presses(values: &Values) -> View<Action> {
    column((bar_of_four_buttons_and_a_divider(values), presses(values)))
}

pub type TestApp = KitApp<Model, Values, Action>;

pub fn presses_drawn(app: &mut TestApp, millis: u64) -> Vec<Action> {
    drawn_presses(&app.draw_frame(frame_at(millis)))
}

#[test]
fn a_button_sends_its_action_when_let_go_over_it_and_not_when_pressed() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let down = pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    assert_eq!(down, EventOutcome::Handled);
    assert_eq!(presses_drawn(&mut app, 15), Vec::new());
    pointer_at(&mut app, 20, PointerPhase::Up, 116.0, 61.0);
    assert_eq!(presses_drawn(&mut app, 25), vec![Action::PressedOuter]);
}

#[test]
fn a_press_let_go_away_from_its_button_sends_nothing_and_shows_it_held_only_while_over_it() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Move, 115.0, 150.0);
    let frame = app.draw_frame(frame_at(30));
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(fills_in(&frame, Theme::LIGHT.hovered_fill), Vec::new());
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 150.0);

    assert_eq!(presses_drawn(&mut app, 50), Vec::new());
}

#[test]
fn a_press_between_buttons_is_taken_and_sends_nothing() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let down = pointer_at(&mut app, 10, PointerPhase::Down, 104.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 104.0, 60.0);

    assert_eq!(down, EventOutcome::Handled);
    assert_eq!(presses_drawn(&mut app, 30), Vec::new());
}

#[test]
fn each_button_is_described_by_its_role_and_label_and_on_while_shown_on() {
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));

    let described: Vec<(Role, String, bool)> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .map(|control| {
            (
                control.role,
                control.label.clone(),
                control.states.contains(ControlState::On),
            )
        })
        .collect();

    assert_eq!(
        described,
        vec![
            (Role::Button, "B".to_owned(), false),
            (Role::Button, "I".to_owned(), true),
            (Role::Button, "U".to_owned(), false),
            (Role::Button, "Clear".to_owned(), false),
        ]
    );
}

pub fn fills_in(frame: &Frame, colour: Colour) -> Vec<Rect> {
    fn gather(items: &DisplayList, colour: Colour, rects: &mut Vec<Rect>) {
        for item in items.items() {
            match item {
                DisplayItem::FillRoundedRect {
                    rect,
                    colour: filled,
                    ..
                } if *filled == colour => {
                    rects.push(*rect);
                }
                DisplayItem::Clip { items, .. } => gather(items, colour, rects),
                _ => {}
            }
        }
    }
    let mut rects = Vec::new();
    gather(&drawn(frame), colour, &mut rects);
    rects
}

const BOLD: Rect = Rect::new(Point::new(105.0, 55.0), Size::new(26.0, 26.0));
const ITALIC: Rect = Rect::new(Point::new(133.0, 55.0), Size::new(26.0, 26.0));

pub fn finger(app: &mut TestApp, millis: u64, event: PointerEvent) {
    app.handle_event(at(millis, HostEventKind::Pointer(event)));
}

#[test]
fn a_second_finger_s_press_lets_go_of_the_first_s_which_then_sends_nothing() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    finger(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 118.0, 68.0),
    );
    finger(
        &mut app,
        20,
        finger_event_of(2, PointerPhase::Down, 146.0, 68.0),
    );
    let both_down = app.draw_frame(frame_at(25));
    finger(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 118.0, 68.0),
    );
    finger(
        &mut app,
        40,
        finger_event_of(2, PointerPhase::Up, 146.0, 68.0),
    );
    let frame = app.draw_frame(frame_at(50));

    assert_eq!(fills_in(&both_down, Theme::LIGHT.held_fill), vec![ITALIC]);
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(drawn_presses(&frame), vec![Action::PressedInner]);
}

#[test]
fn a_cancelled_press_sends_nothing_and_lets_go() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Cancel, 115.0, 60.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(drawn_presses(&frame), Vec::new());
}

#[test]
fn a_press_whose_mouse_leaves_the_window_shows_its_button_unheld_and_still_sends_when_let_go_over_it()
 {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Leave, 115.0, 60.0);
    let left = app.draw_frame(frame_at(30));
    pointer_at(&mut app, 40, PointerPhase::Enter, 115.0, 60.0);
    let back = app.draw_frame(frame_at(50));
    pointer_at(&mut app, 60, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(fills_in(&left, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(fills_in(&back, Theme::LIGHT.held_fill), vec![BOLD]);
    assert_eq!(presses_drawn(&mut app, 70), vec![Action::PressedOuter]);
}

#[test]
fn another_button_s_click_during_a_press_leaves_the_press_held() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let secondary = |phase| PointerEvent {
        button: Some(PointerButton::Secondary),
        ..crate::support::mouse(phase, 115.0, 60.0)
    };

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    app.handle_event(at(
        20,
        HostEventKind::Pointer(secondary(PointerPhase::Down)),
    ));
    app.handle_event(at(30, HostEventKind::Pointer(secondary(PointerPhase::Up))));
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(presses_drawn(&mut app, 50), vec![Action::PressedOuter]);
}

#[test]
fn a_finger_s_held_press_leaves_the_mouse_hovering_another_button() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    finger(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 146.0, 68.0),
    );
    pointer_at(&mut app, 20, PointerPhase::Move, 118.0, 68.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(fills_in(&frame, Theme::LIGHT.hovered_fill), vec![BOLD]);
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), vec![ITALIC]);
}

#[test]
fn tab_gives_a_button_the_focus_and_return_sends_its_action() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    key(&mut app, 10, NamedKey::Tab);
    app.draw_frame(frame_at(15));
    let focused: Vec<String> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .collect();
    key(&mut app, 20, NamedKey::Enter);

    assert_eq!(focused, vec!["B".to_owned()]);
    assert_eq!(presses_drawn(&mut app, 30), vec![Action::PressedOuter]);
}

fn bar_whose_clear_button_disables_its_u_button(values: &Values) -> View<Action> {
    column((
        bar(
            Theme::LIGHT,
            Point::new(100.0, 50.0),
            u8::MAX,
            vec![
                bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
                    .on_release(Action::PressedOuter),
                bar_button("i button", Theme::LIGHT, lettered("I"), true, true)
                    .on_release(Action::PressedInner),
                bar_divider(Theme::LIGHT),
                bar_button(
                    "u button",
                    Theme::LIGHT,
                    lettered("U"),
                    false,
                    values.inner_shown,
                )
                .on_release(Action::Widen),
                bar_button("clear button", Theme::LIGHT, worded("Clear"), false, true)
                    .on_release(Action::HideInner),
            ],
        ),
        presses(values),
    ))
}

fn press_clear(app: &mut TestApp, millis: u64) {
    pointer_at(app, millis, PointerPhase::Down, 210.0, 68.0);
    pointer_at(app, millis, PointerPhase::Up, 210.0, 68.0);
}

fn app_with_its_u_button_disabled() -> TestApp {
    let mut app = started_app(
        bar_whose_clear_button_disables_its_u_button,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));
    press_clear(&mut app, 5);
    assert_eq!(presses_drawn(&mut app, 6), vec![Action::HideInner]);
    app
}

#[test]
fn a_disabled_button_draws_its_label_faded_and_takes_no_hover() {
    let mut app = app_with_its_u_button_disabled();

    pointer_at(&mut app, 10, PointerPhase::Move, 183.0, 68.0);
    let frame = app.draw_frame(frame_at(20));

    check_words(
        &drawn_inside_the_bar(&frame),
        &[
            "1 glyphs 113,73 #37342cff",
            "rounded 133,55 26x26 radius 13 #e5e4e1ff",
            "1 glyphs 144,73 #37342cff",
            "rect 164,60 1x16 #37342c26",
            "1 glyphs 178,73 #b9b7b3ff",
            "5 glyphs 208,73 #37342cff",
        ],
    );
}

#[test]
fn a_disabled_button_takes_a_press_without_sending_it() {
    let mut app = app_with_its_u_button_disabled();

    let mouse_down = pointer_at(&mut app, 10, PointerPhase::Down, 183.0, 68.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 183.0, 68.0);
    let finger_down = app.handle_event(at(
        30,
        HostEventKind::Pointer(finger_event_of(1, PointerPhase::Down, 183.0, 68.0)),
    ));
    let held = app.draw_frame(frame_at(35));
    finger(
        &mut app,
        40,
        finger_event_of(1, PointerPhase::Up, 183.0, 68.0),
    );

    assert_eq!(mouse_down, EventOutcome::Handled);
    assert_eq!(finger_down, EventOutcome::Handled);
    assert_eq!(fills_in(&held, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(presses_drawn(&mut app, 50), vec![Action::HideInner]);
}

#[test]
fn a_finger_s_press_nearest_a_disabled_button_is_taken_and_sends_nothing() {
    for (x, y) in [(168.0, 68.0), (183.0, 85.0), (196.5, 68.0)] {
        let (down, pressed) = pressed_by_a_finger_in(app_with_its_u_button_disabled(), x, y);

        assert_eq!(down, EventOutcome::Handled);
        assert_eq!(pressed, vec![Action::HideInner]);
    }
}

#[test]
fn a_disabled_button_is_described_disabled_and_tab_passes_it() {
    let mut app = app_with_its_u_button_disabled();

    let disabled: Vec<String> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Disabled))
        .map(|control| control.label.clone())
        .collect();
    for millis in [10, 11, 12] {
        key(&mut app, millis, NamedKey::Tab);
    }

    assert_eq!(disabled, vec!["U".to_owned()]);
    assert_eq!(focused_labels(&app), vec!["Clear".to_owned()]);
}

fn focused_labels(app: &TestApp) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .collect()
}

#[test]
fn disabling_the_button_a_press_holds_lets_go_of_it_and_sends_nothing() {
    let mut app = started_app(
        bar_whose_clear_button_disables_its_u_button,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));
    for millis in [1, 2, 3, 4] {
        key(&mut app, millis, NamedKey::Tab);
    }
    assert_eq!(focused_labels(&app), vec!["Clear".to_owned()]);

    pointer_at(&mut app, 10, PointerPhase::Down, 183.0, 68.0);
    let pressed = app.draw_frame(frame_at(15));
    key(&mut app, 20, NamedKey::Enter);
    let disabled = app.draw_frame(frame_at(25));
    let moved = pointer_at(&mut app, 30, PointerPhase::Move, 184.0, 68.0);
    let still_disabled = app.draw_frame(frame_at(35));
    pointer_at(&mut app, 40, PointerPhase::Up, 184.0, 68.0);

    assert_eq!(fills_in(&pressed, Theme::LIGHT.held_fill), vec![UNDERLINE]);
    assert_eq!(fills_in(&disabled, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(moved, EventOutcome::Handled);
    assert_eq!(
        fills_in(&still_disabled, Theme::LIGHT.held_fill),
        Vec::new()
    );
    assert_eq!(presses_drawn(&mut app, 50), vec![Action::HideInner]);
}

const UNDERLINE: Rect = Rect::new(Point::new(170.0, 55.0), Size::new(26.0, 26.0));

fn pressed_by_a_finger_at(x: f32, y: f32) -> (EventOutcome, Vec<Action>) {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    pressed_by_a_finger_in(app, x, y)
}

fn pressed_by_a_finger_in(mut app: TestApp, x: f32, y: f32) -> (EventOutcome, Vec<Action>) {
    let down = app.handle_event(at(
        10,
        HostEventKind::Pointer(finger_event_of(1, PointerPhase::Down, x, y)),
    ));
    finger(&mut app, 20, finger_event_of(1, PointerPhase::Up, x, y));
    (down, presses_drawn(&mut app, 30))
}

#[test]
fn a_finger_s_press_anywhere_on_the_bar_goes_to_the_nearest_button() {
    let bold = (EventOutcome::Handled, vec![Action::PressedOuter]);
    let italic = (EventOutcome::Handled, vec![Action::PressedInner]);
    let underline = (EventOutcome::Handled, vec![Action::Widen]);
    let clear = (EventOutcome::Handled, vec![Action::HideInner]);

    assert_eq!(pressed_by_a_finger_at(101.0, 51.0), bold);
    assert_eq!(pressed_by_a_finger_at(131.5, 85.0), bold);
    assert_eq!(pressed_by_a_finger_at(132.5, 85.0), italic);
    assert_eq!(pressed_by_a_finger_at(164.0, 68.0), italic);
    assert_eq!(pressed_by_a_finger_at(165.0, 68.0), underline);
    assert_eq!(pressed_by_a_finger_at(196.5, 85.0), underline);
    assert_eq!(pressed_by_a_finger_at(197.5, 85.0), clear);
    assert_eq!(pressed_by_a_finger_at(255.0, 51.0), clear);
    assert_eq!(
        pressed_by_a_finger_at(115.0, 87.0),
        (EventOutcome::Ignored, Vec::new())
    );
}

#[test]
fn a_finger_s_press_shows_its_button_held_while_it_is_the_nearest_to_the_finger_on_the_bar() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut held_after = |millis, phase, x, y| {
        finger(&mut app, millis, finger_event_of(1, phase, x, y));
        let frame = app.draw_frame(frame_at(millis));
        (
            fills_in(&frame, Theme::LIGHT.held_fill),
            drawn_presses(&frame),
        )
    };

    assert_eq!(
        held_after(10, PointerPhase::Down, 102.0, 52.0),
        (vec![BOLD], Vec::new())
    );
    assert_eq!(
        held_after(20, PointerPhase::Move, 133.0, 60.0),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        held_after(30, PointerPhase::Move, 115.0, 90.0),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        held_after(40, PointerPhase::Move, 131.5, 60.0),
        (vec![BOLD], Vec::new())
    );
    assert_eq!(
        held_after(50, PointerPhase::Up, 131.5, 60.0),
        (Vec::new(), vec![Action::PressedOuter])
    );
}

#[test]
fn a_button_with_the_focus_shows_the_kit_s_ring_around_it_and_no_ring_inside_it() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    key(&mut app, 10, NamedKey::Tab);
    let frame = app.draw_frame(frame_at(15));

    assert_eq!(
        outlines_of_focus_rings(&frame),
        vec![Rect::new(Point::new(104.0, 54.0), Size::new(28.0, 28.0))]
    );
}

fn faded_bar(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        128,
        four_buttons_with_a_divider_among_them(),
    )
}

#[test]
fn a_faded_bar_is_the_whole_bar_laid_over_what_is_behind_at_part_of_its_opacity() {
    let size = Size::new(400.0, 200.0);
    let mut faded = started_app(faded_bar, size, 1.0);
    let mut whole = started_app(bar_of_four_buttons_and_a_divider, size, 1.0);

    let items = drawn(&faded.draw_frame(frame_at(0)));

    let [DisplayItem::Group(group)] = items.items() else {
        panic!("expected the bar in one faded group, not {items:?}");
    };
    assert_eq!(group.opacity, 128);
    assert_eq!(group.items, drawn(&whole.draw_frame(frame_at(0))));
}

fn bar_its_button_fades(values: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        values
            .inner_shown
            .map(|shown| if *shown { u8::MAX } else { 64 }),
        vec![
            bar_button("fade button", Theme::LIGHT, lettered("F"), false, true)
                .on_release(Action::HideInner),
        ],
    )
}

fn opacities_of_faded_groups(frame: &Frame) -> Vec<u8> {
    drawn(frame)
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Group(group) => Some(group.opacity),
            _ => None,
        })
        .collect()
}

fn bar_faded_away(values: &Values) -> View<Action> {
    column((
        bar(
            Theme::LIGHT,
            Point::new(100.0, 50.0),
            0,
            vec![
                bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
                    .on_release(Action::PressedOuter),
            ],
        ),
        presses(values),
    ))
}

#[test]
fn a_button_of_a_bar_faded_to_nothing_still_sends_its_press() {
    let mut app = started_app(bar_faded_away, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(presses_drawn(&mut app, 30), vec![Action::PressedOuter]);
}

#[test]
fn a_button_of_a_bar_faded_to_nothing_is_still_described() {
    let mut app = started_app(bar_faded_away, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let described: Vec<(Role, String, Rect)> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .map(|control| (control.role, control.label.clone(), control.rect))
        .collect();

    assert_eq!(described, vec![(Role::Button, "B".to_owned(), BOLD)]);
}

#[test]
fn a_bar_s_fade_draws_no_view_again() {
    let mut app = started_app(bar_its_button_fades, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    key(&mut app, 10, NamedKey::Tab);
    let whole = app.draw_frame(frame_at(15));

    key(&mut app, 20, NamedKey::Enter);
    let faded = app.draw_frame(frame_at(25));

    assert_eq!(opacities_of_faded_groups(&whole), Vec::<u8>::new());
    assert_eq!(opacities_of_faded_groups(&faded), vec![64]);
    assert_eq!(drawn(&faded).items().len(), 1);
    assert_eq!(app.drawn_again(), &[] as &[String]);
}
