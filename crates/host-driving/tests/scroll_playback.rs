use host_driving::scroll_trace::{RefreshPlay, ScrollInputStep, ScrollPlayback};

const CLICK: ScrollInputStep = ScrollInputStep::WheelClick { lines: 1 };
const REFRESH_AT_60_HZ_MS: f64 = 16.667;
const CALLED_BACK_AT_75_HZ_MS: [f64; 4] = [2.7, 12.7, 9.3, 6.0];

fn plays(steps: Vec<ScrollInputStep>, called_back_after_ms: &[f64]) -> Vec<RefreshPlay> {
    let mut playback = ScrollPlayback::new(steps);
    called_back_after_ms
        .iter()
        .map(|&after_ms| playback.at_refresh(after_ms, REFRESH_AT_60_HZ_MS))
        .collect()
}

#[test]
fn an_input_is_played_at_every_refresh_that_calls_back_on_time() {
    assert_eq!(
        plays(vec![CLICK, CLICK, CLICK], &[0.2, 0.3, 0.2, 0.2]),
        [
            RefreshPlay::Step(CLICK),
            RefreshPlay::Step(CLICK),
            RefreshPlay::Step(CLICK),
            RefreshPlay::Done,
        ]
    );
}

#[test]
fn an_input_waits_while_another_display_s_beat_calls_back_in_the_second_half_of_a_refresh() {
    assert_eq!(
        plays(vec![CLICK, CLICK], &CALLED_BACK_AT_75_HZ_MS),
        [
            RefreshPlay::Step(CLICK),
            RefreshPlay::Wait,
            RefreshPlay::Wait,
            RefreshPlay::Step(CLICK),
        ]
    );
}

#[test]
fn a_rest_passes_at_a_refresh_that_calls_back_late() {
    assert_eq!(
        plays(
            vec![ScrollInputStep::Rest, ScrollInputStep::Rest, CLICK],
            &[12.7, 9.3, 6.0]
        ),
        [
            RefreshPlay::Step(ScrollInputStep::Rest),
            RefreshPlay::Step(ScrollInputStep::Rest),
            RefreshPlay::Step(CLICK),
        ]
    );
}

#[test]
fn an_input_is_played_late_after_four_refreshes_in_a_row_called_back_late() {
    assert_eq!(
        plays(
            vec![CLICK, CLICK],
            &[12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 0.2]
        ),
        [
            RefreshPlay::Wait,
            RefreshPlay::Wait,
            RefreshPlay::Wait,
            RefreshPlay::Wait,
            RefreshPlay::Step(CLICK),
            RefreshPlay::Wait,
            RefreshPlay::Step(CLICK),
        ]
    );
}
