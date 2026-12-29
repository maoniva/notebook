pub const SCREENS_LOADED_AROUND_VIEWPORT: u64 = 1;
pub const SCREENS_KEPT_AROUND_VIEWPORT: u64 = 3;
pub const BLOCKS_LAID_OUT_IN_A_FRAME: usize = 16;
pub const MOST_SPELLING_REQUESTS_UNANSWERED: usize = 16;
pub const MOST_SPELLINGS_SUGGESTED: usize = 5;
pub const MOST_CHARACTERS_IN_LOOK_UP_LABEL: usize = 24;
pub const SPELLING_PAUSE: std::time::Duration = std::time::Duration::from_millis(300);
pub const MOST_A_TAP_MOVES: f32 = interface_kit::FINGER_DRAG_DISTANCE;
pub const TIME_AWAY_THAT_OPENS_A_NEW_NOTE: std::time::Duration = std::time::Duration::from_mins(5);
pub const LONGEST_WAIT_FOR_THE_KEYBOARD_TO_RISE: std::time::Duration =
    std::time::Duration::from_millis(400);
pub const WAIT_FOR_THE_KEYBOARD_TO_STAND_STILL: std::time::Duration =
    std::time::Duration::from_millis(100);
pub const SCROLL_SPEED_WINDOW: std::time::Duration = std::time::Duration::from_millis(100);
pub const SCROLL_READ_AHEAD_TIME: std::time::Duration = std::time::Duration::from_millis(100);
pub const MOST_SCREENS_READ_AHEAD: u64 = 2;
pub const SCROLL_LINE_IN_TEXT_LINES: u16 = 3;
