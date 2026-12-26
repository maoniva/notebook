use std::collections::VecDeque;

use super::scroll_input::ScrollInputStep;

const LATEST_INPUT_IN_REFRESHES: f64 = 0.5;
const MOST_REFRESHES_WAITED: u32 = 4;

/// What a trace plays at one refresh of the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RefreshPlay {
    /// The next step of the scroll.
    Step(ScrollInputStep),
    /// Nothing: the refresh called back too late, and the next input waits for another.
    Wait,
    /// Nothing: every step was played.
    Done,
}

/// The steps of a scroll that a trace has still to play, one at each refresh of the display.
///
/// A window on a display other than the main one is called back on the main display's beat, up to a beat after its own
/// refresh. An input given late in a refresh leaves the app too little of it to draw the input's frame, so an input
/// waits for a refresh that calls back within its first half.
#[derive(Clone, Debug)]
pub struct ScrollPlayback {
    steps: VecDeque<ScrollInputStep>,
    refreshes_waited: u32,
}

impl ScrollPlayback {
    /// The playback of `steps` from the first.
    #[must_use]
    pub fn new(steps: Vec<ScrollInputStep>) -> Self {
        Self {
            steps: steps.into(),
            refreshes_waited: 0,
        }
    }

    /// What to play at a refresh that called back `called_back_after_ms` after it, with `interval_ms` between
    /// refreshes. A rest is played however late. After four refreshes in a row called back late, as every one can be
    /// on a second display at the main one's own rate, an input is played late.
    pub fn at_refresh(&mut self, called_back_after_ms: f64, interval_ms: f64) -> RefreshPlay {
        let late = called_back_after_ms > interval_ms * LATEST_INPUT_IN_REFRESHES;
        let may_wait = self.refreshes_waited < MOST_REFRESHES_WAITED;
        if late
            && may_wait
            && self
                .steps
                .front()
                .is_some_and(|step| *step != ScrollInputStep::Rest)
        {
            self.refreshes_waited += 1;
            return RefreshPlay::Wait;
        }
        self.refreshes_waited = 0;
        self.steps
            .pop_front()
            .map_or(RefreshPlay::Done, RefreshPlay::Step)
    }
}
