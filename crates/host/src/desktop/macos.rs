use std::time::Duration;

use host_contract::{
    Appearance, HostAbilities, KeyConventions, PointerKind, Preferences, Scrolling,
};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostMomentum,
    key_conventions: KeyConventions::CommandKey,
};

pub const fn preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
    }
}
