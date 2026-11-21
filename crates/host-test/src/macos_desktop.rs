use std::time::Duration;

use geometry::{Insets, Scale, Size};
use host_contract::{
    AppArea, Appearance, EditMenu, Haptics, HostAbilities, HostState, KeyConventions, PointerKind,
    Preferences, Scrolling,
};

/// What the macOS host reports for a window whose inside is `size`, at a scale of 1, with nothing covered, in its
/// light appearance and with the fallback preferences it reports.
///
/// The host owns its scroller, so the app is sent where the scroller is instead of scrolling input.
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
            scrolling: Scrolling::HostScroller,
            key_conventions: KeyConventions::CommandKey,
            haptics: Haptics::NotPlayed,
            edit_menu: EditMenu::None,
            paste_control: host_contract::PasteControl::Drawn,
            covered_top: host_contract::CoveredTop::Backed,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: Some(Duration::from_millis(500)),
            reduce_motion: false,
            body_text_size: 13,
        },
    }
}
