use std::time::Duration;

use geometry::{Insets, Scale, Size};
use host_contract::{
    AppArea, Appearance, EditMenu, Haptics, HostAbilities, HostState, KeyConventions, PointerKind,
    Preferences, Scrolling, Sheets, SpellChecker, TimeZoneOffsets,
};

/// What the Linux desktop host reports for a window whose inside is `size`, at a scale of 1, with nothing covered,
/// in its light appearance and with the fallback preferences it reports.
#[must_use]
pub fn linux_desktop_state(size: Size) -> HostState {
    HostState {
        area: AppArea {
            size,
            scale: Scale(1.0),
            covered: Insets::ZERO,
            keyboard: None,
            window_buttons: None,
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Mouse,
            draws_caret: false,
            draws_selection: false,
            handles_selection_gestures: false,
            scrolling: Scrolling::AppMomentum,
            key_conventions: KeyConventions::ControlKey,
            haptics: Haptics::NotPlayed,
            edit_menu: EditMenu::None,
            menus: host_contract::Menus::Drawn,
            alerts: host_contract::Alerts::Drawn,
            day_pickers: host_contract::DayPickers::Drawn,
            paste_control: host_contract::PasteControl::Drawn,
            segmented_controls: host_contract::SegmentedControls::Drawn,
            covered_top: host_contract::CoveredTop::Backed,
            secrets: host_contract::Secrets::DeviceOnly,
            window_growth: host_contract::WindowGrowth::EitherSide,
            spell_checker: SpellChecker::None,
            sheets: Sheets::NotShown,
            held_rows: host_contract::HeldRows::TimedByApp,
            text_look_up: host_contract::TextLookUp::None,
            settings_platform: "linux",
            host_platform: host_contract::HostPlatform::Linux,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: Some(Duration::from_millis(500)),
            reduce_motion: false,
            body_text_size: 13,
            time_zone: TimeZoneOffsets::utc(),
            replaces_misspelled_words: false,
            capitalizes_sentences: false,
        },
        gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
        sheet: None,
    }
}
