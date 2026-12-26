use host_driving::scroll_trace::{ScrollInputStep, named_scroll};

struct MeasuredScenario {
    before: Vec<ScrollInputStep>,
    measured: Vec<ScrollInputStep>,
}

fn scenario(name: &str) -> MeasuredScenario {
    let steps = named_scroll(name).expect("the scenario is a named run");
    let at = |mark: ScrollInputStep| {
        let places: Vec<usize> = (0..steps.len())
            .filter(|&place| steps[place] == mark)
            .collect();
        assert_eq!(places.len(), 1, "{name} has one {mark:?}");
        places[0]
    };
    let (started, stopped) = (
        at(ScrollInputStep::ScenarioStarted),
        at(ScrollInputStep::ScenarioStopped),
    );
    MeasuredScenario {
        before: steps[..started].to_vec(),
        measured: steps[started..stopped].to_vec(),
    }
}

fn count(steps: &[ScrollInputStep], wanted: ScrollInputStep) -> usize {
    steps.iter().filter(|step| **step == wanted).count()
}

const fn shortcut(text: &'static str) -> ScrollInputStep {
    ScrollInputStep::Key {
        text,
        command: true,
    }
}

#[test]
fn the_notebook_view_s_scenario_scrolls_up_from_the_end_with_the_info_sidebar_open() {
    let scroll = scenario("scenario-notebook-scroll");
    let click = ScrollInputStep::WheelClick { lines: 1 };

    assert_eq!(scroll.before[0], ScrollInputStep::JumpToEnd);
    assert_eq!(count(&scroll.before, shortcut("2")), 1);
    assert_eq!(count(&scroll.before, click), 100);
    assert_eq!(count(&scroll.measured, click), 600);
}

#[test]
fn the_note_list_s_scenario_goes_down_the_list_and_back_once_before_it_is_measured() {
    let scroll = scenario("scenario-note-list-scroll");
    let down = ScrollInputStep::NoteListWheelClick { lines: -1 };
    let up = ScrollInputStep::NoteListWheelClick { lines: 1 };

    assert_eq!(
        (count(&scroll.before, down), count(&scroll.before, up)),
        (120, 120)
    );
    assert_eq!(
        (count(&scroll.measured, down), count(&scroll.measured, up)),
        (240, 240)
    );
}

#[test]
fn the_sidebars_scenario_slides_each_open_and_shut_six_times_while_measured() {
    let sidebars = scenario("scenario-sidebars");

    for sidebar in ["1", "2"] {
        assert_eq!(count(&sidebars.before, shortcut(sidebar)), 2);
        assert_eq!(count(&sidebars.measured, shortcut(sidebar)), 12);
    }
}

#[test]
fn the_toolbar_s_scenario_shows_it_with_a_double_click_and_hides_it_with_a_key_twelve_times() {
    let toolbar = scenario("scenario-toolbar-fade");

    let clicks: Vec<usize> = (0..toolbar.measured.len())
        .filter(|&place| toolbar.measured[place] == ScrollInputStep::Click)
        .collect();

    assert_eq!(clicks.len(), 24);
    assert_eq!(clicks[1] - clicks[0], 1);
    assert_eq!(
        count(&toolbar.measured, ScrollInputStep::SelectionExtendedByAKey),
        12
    );
    assert_eq!(count(&toolbar.before, ScrollInputStep::Click), 2);
}

#[test]
fn the_typing_scenario_types_fifty_keys_and_then_two_hundred_that_are_measured() {
    let typing = scenario("scenario-typing");
    let keys = |steps: &[ScrollInputStep]| {
        steps
            .iter()
            .filter(|step| matches!(step, ScrollInputStep::Key { command: false, .. }))
            .count()
    };

    assert_eq!((keys(&typing.before), keys(&typing.measured)), (50, 200));
}
