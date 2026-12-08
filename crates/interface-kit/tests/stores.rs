use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostTime, PointerEvent, PointerPhase,
};
use interface_kit::{
    DrawContext, KitApp, KitParts, Leaf, LeafContext, Store, StoreParts, TextLook, View, column,
    component, leaf, shown_when, store, text,
};
use reactive_values::{Reactive, Readable, live_values, scope};

use crate::panic_message;
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppAction {
    FormDone(u32),
    CloseForm,
    OpenForm,
}

#[derive(Clone, Debug, PartialEq)]
struct AppModel {
    done: Vec<u32>,
    form_open: bool,
}

#[derive(Clone, Copy)]
struct AppValues {
    done: Reactive<Vec<u32>>,
    form_open: Reactive<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormAction {
    Add,
    Done,
    Step(StepperAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepperAction {
    Next,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FormModel {
    count: u32,
    step: u32,
}

#[derive(Clone, Copy)]
struct FormValues {
    count: Reactive<u32>,
    step: Reactive<u32>,
}

fn make_form_values(model: &FormModel) -> FormValues {
    FormValues {
        count: Reactive::new("form count", model.count),
        step: Reactive::new("form step", model.step),
    }
}

fn stamp_form_values(model: &FormModel, values: &FormValues) {
    values.count.set(model.count);
    values.step.set(model.step);
}

fn apply_form(mut model: FormModel, action: FormAction) -> (FormModel, Option<AppAction>) {
    match action {
        FormAction::Add => model.count += 1,
        FormAction::Step(StepperAction::Next) => model.step += 1,
        FormAction::Done => return (model.clone(), Some(AppAction::FormDone(model.count))),
    }
    (model, None)
}

const FORM: StoreParts<FormModel, FormValues, FormAction, AppAction> = StoreParts {
    model: FormModel { count: 0, step: 1 },
    make_values: make_form_values,
    stamp_values: stamp_form_values,
    apply: apply_form,
};

fn stepper(_: ()) -> View<StepperAction> {
    column(())
        .named("next")
        .style(sized(40.0, 20.0))
        .on_press(StepperAction::Next)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BumperAction {
    Bump,
}

const fn apply_bumper(bumps: u32, action: BumperAction) -> (u32, Option<FormAction>) {
    match action {
        BumperAction::Bump => (bumps + 1, Some(FormAction::Add)),
    }
}

const BUMPER: StoreParts<u32, Reactive<u32>, BumperAction, FormAction> = StoreParts {
    model: 0,
    make_values: |bumps| Reactive::new("bumps", *bumps),
    stamp_values: |bumps, values| values.set(*bumps),
    apply: apply_bumper,
};

fn bumper(_: ()) -> View<FormAction> {
    let bumper = store("bumper", BUMPER);
    column(())
        .named("bump")
        .style(sized(40.0, 20.0))
        .on_press(BumperAction::Bump)
        .sending_to(bumper)
}

struct HoldingLeaf;

thread_local! {
    static RELEASES_HELD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Leaf<FormAction> for HoldingLeaf {
    fn measure(&self) -> Size {
        Size::new(40.0, 20.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn pointer(
        &self,
        pointer: &PointerEvent,
        _: HostTime,
        context: &mut LeafContext<'_, FormAction>,
    ) -> EventOutcome {
        if pointer.phase == PointerPhase::Up {
            RELEASES_HELD.set(RELEASES_HELD.get() + 1);
            context.send(FormAction::Add);
        }
        EventOutcome::Handled
    }
}

fn form(_: ()) -> View<AppAction> {
    let form: Store<FormModel, FormValues, FormAction, AppAction> = store("form", FORM);
    let values = form.values();
    column((
        column(())
            .named("add")
            .style(sized(40.0, 20.0))
            .on_press(FormAction::Add),
        column(())
            .named("done")
            .style(sized(40.0, 20.0))
            .on_press(FormAction::Done),
        component("stepper", (), stepper).map_actions(FormAction::Step),
        column((
            component("bumper", (), bumper),
            leaf("holder", HoldingLeaf).hit_kind(HitKind::Control),
        )),
        text(
            TextLook::WORDS,
            values.count.map(|count| format!("{count}")),
        )
        .named("count words"),
        text(
            TextLook::WORDS,
            values.step.map(|step| format!("Step {step}")),
        )
        .named("step words"),
    ))
    .sending_to(form)
}

fn root(values: &AppValues) -> View<AppAction> {
    column((
        shown_when(values.form_open, "form", (), form),
        text(
            TextLook::WORDS,
            values.done.map(|done| format!("Done {done:?}")),
        )
        .named("done words"),
    ))
}

fn make_app_values(model: &AppModel) -> AppValues {
    AppValues {
        done: Reactive::new("app done", model.done.clone()),
        form_open: Reactive::new("form open", model.form_open),
    }
}

fn stamp_app_values(model: &AppModel, values: &AppValues) {
    values.done.set(model.done.clone());
    values.form_open.set(model.form_open);
}

fn apply_app(mut model: AppModel, action: AppAction) -> AppModel {
    match action {
        AppAction::FormDone(count) => model.done.push(count),
        AppAction::CloseForm => model.form_open = false,
        AppAction::OpenForm => model.form_open = true,
    }
    model
}

const fn opens_and_closes_by_window_focus(_: &AppModel, event: &HostEvent) -> Option<AppAction> {
    match &event.kind {
        HostEventKind::WindowFocus(false) => Some(AppAction::CloseForm),
        HostEventKind::WindowFocus(true) => Some(AppAction::OpenForm),
        _ => None,
    }
}

fn started() -> KitApp<AppModel, AppValues, AppAction> {
    reactive_values::set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: AppModel {
            done: Vec::new(),
            form_open: true,
        },
        make_values: make_app_values,
        stamp_values: stamp_app_values,
        root,
        apply: apply_app,
        other_events: opens_and_closes_by_window_focus,
        keeps_last_frame: never_kept,
    });
    app.keep_actions_applied();
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(200.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn press(app: &mut KitApp<AppModel, AppValues, AppAction>, millis: u64, x: f32, y: f32) {
    let event = |phase| {
        at(
            millis,
            HostEventKind::Pointer(crate::support::mouse(phase, x, y)),
        )
    };
    app.handle_event(event(PointerPhase::Down));
    app.handle_event(event(PointerPhase::Up));
}

#[test]
fn a_store_action_changes_only_its_own_fields_and_draws_again_only_their_readers() {
    let mut app = started();

    press(&mut app, 10, 10.0, 10.0);
    app.draw_frame(frame_at(16));

    assert_eq!(app.actions_applied(), ["form: Add"]);
    assert_eq!(app.drawn_again(), ["count words"]);
}

#[test]
fn an_action_sent_up_is_applied_after_the_store_own_in_the_same_event() {
    let mut app = started();
    press(&mut app, 10, 10.0, 10.0);
    app.draw_frame(frame_at(16));

    press(&mut app, 20, 10.0, 30.0);
    app.draw_frame(frame_at(32));

    assert_eq!(app.actions_applied(), ["form: Done", "app: FormDone(1)"]);
    assert_eq!(app.drawn_again(), ["done words"]);
}

#[test]
fn a_store_inside_a_store_is_applied_first_and_what_it_sends_up_after_it() {
    let mut app = started();

    press(&mut app, 10, 10.0, 70.0);
    app.draw_frame(frame_at(16));

    assert_eq!(app.actions_applied(), ["bumper: Bump", "form: Add"]);
    assert_eq!(app.drawn_again(), ["count words"]);
}

#[test]
fn a_component_with_an_action_type_of_its_own_sends_through_its_mapping() {
    let mut app = started();

    press(&mut app, 10, 10.0, 50.0);
    app.draw_frame(frame_at(16));

    assert_eq!(app.actions_applied(), ["form: Step(Next)"]);
    assert_eq!(app.drawn_again(), ["step words"]);
}

#[test]
fn a_store_goes_with_its_component_and_a_new_one_starts_from_its_model() {
    let mut app = started();
    press(&mut app, 10, 10.0, 10.0);
    app.draw_frame(frame_at(16));
    assert_eq!(live_values(), 81);

    app.handle_event(at(20, HostEventKind::WindowFocus(false)));
    app.draw_frame(frame_at(32));
    assert_eq!(live_values(), 22);
    app.handle_event(at(40, HostEventKind::WindowFocus(true)));
    app.draw_frame(frame_at(48));

    assert_eq!(live_values(), 81);
    press(&mut app, 50, 10.0, 30.0);
    app.draw_frame(frame_at(64));
    assert_eq!(app.actions_applied(), ["form: Done", "app: FormDone(0)"]);
}

#[test]
fn a_leaf_holding_the_pointer_sends_its_store_an_action_on_the_release() {
    let mut app = started();

    press(&mut app, 10, 10.0, 90.0);
    app.draw_frame(frame_at(16));

    assert_eq!(app.actions_applied(), ["form: Add"]);
}

#[test]
fn an_action_for_a_store_gone_since_its_view_took_the_pointer_falls_away() {
    let mut app = started();
    let pointer = |phase| crate::support::mouse(phase, 10.0, 90.0);
    app.handle_event(at(10, HostEventKind::Pointer(pointer(PointerPhase::Down))));
    app.handle_event(at(20, HostEventKind::WindowFocus(false)));
    app.draw_frame(frame_at(32));

    app.handle_event(at(40, HostEventKind::Pointer(pointer(PointerPhase::Up))));
    app.draw_frame(frame_at(48));

    assert_eq!(RELEASES_HELD.get(), 1);
    assert_eq!(app.actions_applied(), [] as [&str; 0]);
}

#[test]
fn a_store_made_outside_a_set_up_panics_naming_it() {
    let message = panic_message(|| {
        let _ = store("stray form", FORM);
    });

    assert!(
        message.starts_with(
            "the value `stray form` was made at crates/interface-kit/tests/stores.rs:"
        ),
        "{message}"
    );
    assert!(
        message.ends_with(
            "outside a set-up, such as in an event handler or while a derived value runs"
        ),
        "{message}"
    );
}

#[test]
fn a_store_made_in_a_set_up_lives_in_its_scope() {
    let (form, owner) = scope("form scope", || store("scoped form", FORM));
    assert_eq!(form.values().count.get(), 0);
    assert_eq!(live_values(), 3);

    drop(owner);

    assert_eq!(live_values(), 0);
}
