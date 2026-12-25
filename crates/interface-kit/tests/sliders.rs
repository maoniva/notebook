use geometry::Size;
use host_contract::{
    App, HostEvent, HostEventKind, Key, KeyEvent, KeyState, Modifiers, NamedKey, PointerEvent,
    PointerKind, PointerPhase,
};
use interface_kit::{
    KitApp, KitParts, SliderAmounts, SliderChange, SliderEvents, View, column, slider,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::panic_message;
use crate::support::{drawn, finger_event_of, kit_app_offered_its_thread_s_working_time, pointer};
use crate::view_tree::{at, frame_at, state};

#[derive(Debug)]
struct Model {
    shown: i64,
    changes: Vec<(i64, bool)>,
}

const LINE_HEIGHTS: SliderAmounts = SliderAmounts {
    least: 10_000,
    most: 25_050,
    step: 100,
    default: 15_294,
};

fn hundredths(amount: i64) -> String {
    format!("{}", (amount + 50) / 100)
}

fn apply(mut model: Model, change: SliderChange) -> Model {
    model.shown = change.value;
    model.changes.push((change.value, change.settled));
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<SliderChange> {
    None
}

const fn never_kept(_: &Model) -> bool {
    false
}

fn line_height_slider(shown: &Reactive<i64>) -> View<SliderChange> {
    slider_of(*shown, LINE_HEIGHTS)
}

fn slider_with_a_default_outside_its_amounts(shown: &Reactive<i64>) -> View<SliderChange> {
    slider_of(
        *shown,
        SliderAmounts {
            default: 9_999,
            ..LINE_HEIGHTS
        },
    )
}

fn slider_of(shown: Reactive<i64>, amounts: SliderAmounts) -> View<SliderChange> {
    column((slider(
        "line height",
        "Line height",
        shown,
        amounts,
        SliderEvents {
            words: hundredths,
            changed: |change| change,
        },
    ),))
    .named("root")
}

struct Run {
    app: KitApp<Model, Reactive<i64>, SliderChange>,
}

impl Run {
    fn started_at(shown: i64, width: f32) -> Self {
        Self::started_with(line_height_slider, shown, width)
    }

    fn started_with(
        root: fn(&Reactive<i64>) -> View<SliderChange>,
        shown: i64,
        width: f32,
    ) -> Self {
        set_check_switch(CheckSwitch::On);
        let mut app = kit_app_offered_its_thread_s_working_time(KitParts {
            model: Model {
                shown,
                changes: Vec::new(),
            },
            make_values: |model: &Model| Reactive::new("shown", model.shown),
            stamp_values: |model: &Model, shown: &Reactive<i64>| shown.set(model.shown),
            root,
            apply,
            other_events: no_other_events,
            keeps_last_frame: never_kept,
        });
        app.keep_actions_applied();
        app.handle_event(at(
            0,
            HostEventKind::Started(state(Size::new(width, 100.0), 1.0)),
        ));
        app.draw_frame(frame_at(0));
        Self { app }
    }

    fn pointer(&mut self, pointer: PointerEvent) {
        self.app
            .handle_event(at(10, HostEventKind::Pointer(pointer)));
    }

    fn mouse(&mut self, phase: PointerPhase, x: f32) {
        self.pointer(pointer(PointerKind::Mouse, phase, x, 14.0));
    }

    fn key(&mut self, named: NamedKey) {
        self.app.handle_event(at(
            10,
            HostEventKind::Key(KeyEvent {
                key: Key::Named(named),
                state: KeyState::Pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
                text: None,
            }),
        ));
    }

    fn changes(&mut self) -> Vec<String> {
        self.app.draw_frame(frame_at(20));
        self.app
            .actions_applied()
            .iter()
            .map(|action| {
                action
                    .replace("app: SliderChange { value: ", "")
                    .replace(", settled: true }", " settled")
                    .replace(", settled: false }", "")
            })
            .collect()
    }
}

#[test]
fn one_step_by_key_that_would_pass_a_default_between_two_steps_stops_at_it() {
    let mut run = Run::started_at(15_200, 301.0);
    run.key(NamedKey::Tab);
    run.key(NamedKey::ArrowRight);
    assert_eq!(run.changes(), ["15294 settled"]);
}

#[test]
fn one_step_by_key_goes_on_past_an_amount_whose_words_are_the_same() {
    let mut run = Run::started_at(15_294, 301.0);
    run.key(NamedKey::Tab);
    run.key(NamedKey::ArrowRight);
    run.key(NamedKey::ArrowLeft);
    run.key(NamedKey::ArrowLeft);
    assert_eq!(
        run.changes(),
        ["15400 settled", "15300 settled", "15200 settled"]
    );
}

#[test]
fn a_step_by_key_past_either_end_does_nothing() {
    let mut run = Run::started_at(25_050, 301.0);
    run.key(NamedKey::Tab);
    run.key(NamedKey::ArrowRight);
    run.key(NamedKey::Home);
    run.key(NamedKey::ArrowLeft);
    assert_eq!(run.changes(), ["10000 settled"]);
}

#[test]
fn a_step_by_key_down_from_a_most_between_two_steps_goes_to_the_step_below_it() {
    let mut run = Run::started_at(15_200, 301.0);
    run.key(NamedKey::Tab);
    run.key(NamedKey::End);
    run.key(NamedKey::ArrowLeft);
    run.key(NamedKey::ArrowRight);
    assert_eq!(
        run.changes(),
        ["25050 settled", "25000 settled", "25050 settled"]
    );
}

#[test]
fn the_keys_that_move_a_slider_do_nothing_while_it_is_dragged() {
    let mut run = Run::started_at(15_200, 301.0);
    run.key(NamedKey::Tab);
    run.mouse(PointerPhase::Down, 200.0);
    run.key(NamedKey::ArrowRight);
    run.key(NamedKey::Home);
    run.mouse(PointerPhase::Up, 200.0);
    assert_eq!(run.changes(), ["20000", "20000 settled"]);
}

#[test]
fn a_drag_reaches_the_most_where_it_is_no_whole_number_of_steps_from_the_least() {
    let mut run = Run::started_at(15_200, 301.0);
    run.mouse(PointerPhase::Down, 299.0);
    run.mouse(PointerPhase::Move, 301.0);
    assert_eq!(run.changes(), ["25000", "25050"]);
}

#[test]
fn a_drag_the_platform_cancels_ends_at_its_last_value() {
    let mut run = Run::started_at(15_200, 301.0);
    run.mouse(PointerPhase::Down, 200.0);
    run.mouse(PointerPhase::Cancel, 200.0);
    run.mouse(PointerPhase::Move, 20.0);
    assert_eq!(run.changes(), ["20000", "20000 settled"]);
}

#[test]
fn a_second_finger_on_a_dragged_slider_ends_the_first_finger_s_drag() {
    let mut run = Run::started_at(20_000, 301.0);
    run.pointer(finger_event_of(1, PointerPhase::Down, 100.0, 14.0));
    run.pointer(finger_event_of(1, PointerPhase::Move, 120.0, 14.0));
    run.pointer(finger_event_of(2, PointerPhase::Down, 50.0, 14.0));
    run.pointer(finger_event_of(1, PointerPhase::Move, 200.0, 14.0));
    run.pointer(finger_event_of(1, PointerPhase::Up, 200.0, 14.0));
    assert_eq!(run.changes(), ["21000", "21000 settled"]);
}

#[test]
fn a_name_too_long_for_a_narrow_bar_is_cut_before_the_value() {
    let glyphs = |width: f32| {
        let mut run = Run::started_at(15_200, width);
        let frame = run.app.draw_frame(frame_at(5));
        drawn(&frame)
            .items()
            .iter()
            .filter_map(|item| match item {
                drawing::DisplayItem::GlyphRun(run) => Some(run.glyphs.len()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(glyphs(301.0), [11, 3]);
    assert_eq!(glyphs(80.0), [3, 3]);
}

#[test]
fn a_default_outside_the_amounts_panics() {
    let message = panic_message(|| {
        let _ = Run::started_with(slider_with_a_default_outside_its_amounts, 15_200, 301.0);
    });
    assert_eq!(
        message,
        "a slider's least, default and most are in order and its step is above zero"
    );
}
