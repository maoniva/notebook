use super::scroll_input::{
    NOTE_LIST_CLICKS_EACH_WAY, REFRESHES_EACH_KEY, RESTING_REFRESHES, SETTLING_REFRESHES,
    ScrollInputStep, TYPED_WORDS, list_wheel, rest, shortcut, typed, wheel,
};

const CLICKS_BEFORE_MEASURING: usize = 100;
const CLICKS_MEASURED: usize = 600;
const NOTE_LIST_PASSES: usize = 2;
const SIDEBAR_REFRESHES: usize = 36;
const SIDEBAR_PASSES: usize = 6;
const TOOLBAR_REFRESHES: usize = 42;
const TOOLBAR_PASSES: usize = 12;
const KEYS_BEFORE_MEASURING: usize = 50;
const KEYS_MEASURED: usize = 200;
const REFRESHES_AFTER_THE_LAST_INPUT: usize = 18;

pub(super) fn drawing_scenario(name: &str) -> Option<Vec<ScrollInputStep>> {
    let resting = || rest(RESTING_REFRESHES).collect();
    let steps = match name {
        "scenario-notebook-scroll" => measured(
            std::iter::once(ScrollInputStep::JumpToEnd)
                .chain(rest(SETTLING_REFRESHES))
                .chain([shortcut("2")])
                .chain(rest(RESTING_REFRESHES))
                .collect(),
            wheel(1, CLICKS_BEFORE_MEASURING).collect(),
            wheel(1, CLICKS_MEASURED).collect(),
        ),
        "scenario-note-list-scroll" => {
            measured_in_passes(resting(), &down_the_note_list_and_back(), NOTE_LIST_PASSES)
        }
        "scenario-sidebars" => measured_in_passes(resting(), &both_sidebars_slid(), SIDEBAR_PASSES),
        "scenario-toolbar-fade" => {
            measured_in_passes(resting(), &toolbar_shown_and_hidden(), TOOLBAR_PASSES)
        }
        "scenario-typing" => measured(
            resting(),
            typed(TYPED_WORDS, KEYS_BEFORE_MEASURING, REFRESHES_EACH_KEY).collect(),
            typed(TYPED_WORDS, KEYS_MEASURED, REFRESHES_EACH_KEY).collect(),
        ),
        _ => return None,
    };
    Some(steps)
}

fn measured_in_passes(
    ready: Vec<ScrollInputStep>,
    pass: &[ScrollInputStep],
    passes: usize,
) -> Vec<ScrollInputStep> {
    measured(ready, pass.to_vec(), pass.repeat(passes))
}

fn measured(
    ready: Vec<ScrollInputStep>,
    not_measured: Vec<ScrollInputStep>,
    measured: Vec<ScrollInputStep>,
) -> Vec<ScrollInputStep> {
    ready
        .into_iter()
        .chain(not_measured)
        .chain(rest(REFRESHES_AFTER_THE_LAST_INPUT))
        .chain([ScrollInputStep::ScenarioStarted])
        .chain(measured)
        .chain(rest(REFRESHES_AFTER_THE_LAST_INPUT))
        .chain([ScrollInputStep::ScenarioStopped])
        .collect()
}

fn down_the_note_list_and_back() -> Vec<ScrollInputStep> {
    list_wheel(-1, NOTE_LIST_CLICKS_EACH_WAY)
        .chain(list_wheel(1, NOTE_LIST_CLICKS_EACH_WAY))
        .collect()
}

fn both_sidebars_slid() -> Vec<ScrollInputStep> {
    ["2", "2", "1", "1"]
        .into_iter()
        .flat_map(|key| std::iter::once(shortcut(key)).chain(rest(SIDEBAR_REFRESHES)))
        .collect()
}

fn toolbar_shown_and_hidden() -> Vec<ScrollInputStep> {
    [ScrollInputStep::Click, ScrollInputStep::Click]
        .into_iter()
        .chain(rest(TOOLBAR_REFRESHES))
        .chain([ScrollInputStep::SelectionExtendedByAKey])
        .chain(rest(TOOLBAR_REFRESHES))
        .collect()
}
