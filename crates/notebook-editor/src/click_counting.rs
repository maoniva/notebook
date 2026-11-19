use std::time::Duration;

use geometry::Point;
use host_contract::HostTime;

/// How far, in pixels across or down, a press may be from the one before and still count as a further click of it.
pub const CLICK_DISTANCE: f32 = 4.0;

/// What a drag that begins with a press selects by: a single click selects by character, a double click by word
/// and a triple click by block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectingBy {
    /// Text positions, from a single click.
    Character,
    /// Whole words, from a double click.
    Word,
    /// Whole blocks, from a triple click.
    Block,
}

/// Counts presses into single, double and triple clicks.
///
/// A press within the double click interval of the press before and within [`CLICK_DISTANCE`] of it is one more
/// click than that press, up to a triple click, which further presses repeat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClickCounting {
    last_press: Option<(HostTime, Point, SelectingBy)>,
}

impl ClickCounting {
    /// Counts a press at `point` at `time`, with `double_click_interval` from the platform, and says what it selects
    /// by.
    pub fn press(
        &mut self,
        point: Point,
        time: HostTime,
        double_click_interval: Duration,
    ) -> SelectingBy {
        let follows_last = self.last_press.filter(|(last_time, last_point, _)| {
            time.0.saturating_sub(last_time.0) <= double_click_interval
                && (point.x - last_point.x).abs() <= CLICK_DISTANCE
                && (point.y - last_point.y).abs() <= CLICK_DISTANCE
        });
        let selecting_by = match follows_last.map(|(_, _, selecting_by)| selecting_by) {
            None => SelectingBy::Character,
            Some(SelectingBy::Character) => SelectingBy::Word,
            Some(SelectingBy::Word | SelectingBy::Block) => SelectingBy::Block,
        };
        self.last_press = Some((time, point, selecting_by));
        selecting_by
    }

    /// Forgets the presses so far, so that the next press is a single click.
    pub const fn forget(&mut self) {
        self.last_press = None;
    }
}
