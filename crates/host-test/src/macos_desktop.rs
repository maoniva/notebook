use std::time::Duration;

use geometry::{Insets, Scale, Size};
use host_contract::{
    AppArea, Appearance, HostAbilities, HostState, KeyConventions, PointerKind, Preferences,
    Scrolling,
};

/// What the macOS desktop host reports for a window whose inside is `size`, at a scale of 1, with nothing covered,
/// in its light appearance and with the fallback preferences it reports.
///
/// The platform gives scrolling its own momentum, so the app is sent the momentum's scrolling input, but the host
/// owns no scroller.
#[must_use]
pub const fn macos_desktop_state(size: Size) -> HostState {
    HostState {
        area: AppArea {
            size,
            scale: Scale(1.0),
            covered: Insets::ZERO,
            keyboard: None,
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Mouse,
            draws_caret: false,
            draws_selection: false,
            handles_selection_gestures: false,
            scrolling: Scrolling::HostMomentum,
            key_conventions: KeyConventions::CommandKey,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: Some(Duration::from_millis(500)),
            reduce_motion: false,
        },
    }
}
