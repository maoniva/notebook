use geometry::Size;
use host_contract::{App, HostEventKind, PointerPhase};
use interface_kit::{KitApp, KitParts, View, column};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepperAction {
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppAction {
    StepFrom(u32),
}

const fn step_from(action: StepperAction, count: u32) -> AppAction {
    match action {
        StepperAction::Next => AppAction::StepFrom(count),
    }
}

fn root(count: &Reactive<u32>) -> View<AppAction> {
    column((column(())
        .named("next")
        .style(sized(40.0, 20.0))
        .on_press(StepperAction::Next)
        .map_actions_with(*count, step_from),))
}

#[test]
fn an_action_is_mapped_with_the_value_as_it_stands_when_the_action_is_applied() {
    set_time_limit_clock(stopped_clock);
    let mut app: KitApp<u32, Reactive<u32>, AppAction> =
        crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
            model: 5,
            make_values: |count| Reactive::new("count", *count),
            stamp_values: |count, value| value.set(*count),
            root,
            apply: |_, AppAction::StepFrom(count)| count + 1,
            other_events: |_, _| None,
            keeps_last_frame: never_kept,
        });
    app.keep_actions_applied();
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(200.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));

    for _ in 0..2 {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            app.handle_event(at(
                10,
                HostEventKind::Pointer(crate::support::mouse(phase, 10.0, 10.0)),
            ));
        }
    }
    app.draw_frame(frame_at(16));

    assert_eq!(
        app.actions_applied(),
        ["app: StepFrom(5)", "app: StepFrom(6)"]
    );
}
