use std::time::Duration;

use geometry::{Insets, Size};
use host_apple::{StartingState, ViewSize};
use host_contract::{HostTime, SheetArea};
use host_ios::IOS_ABILITIES;
use host_shared::fallback_preferences;

pub const AT_START: HostTime = HostTime(Duration::ZERO);
pub const LATER: HostTime = HostTime(Duration::from_millis(16));

pub const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

pub fn starting_on_a_phone() -> StartingState {
    StartingState {
        view: ViewSize {
            width: 375.0,
            height: 812.0,
            scale: 3.0,
            window_buttons: None,
            covered: Insets::default(),
        },
        abilities: IOS_ABILITIES,
        preferences: fallback_preferences(host_contract::Appearance::Light),
        window_focused: false,
    }
}
