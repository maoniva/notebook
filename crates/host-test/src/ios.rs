use std::time::Duration;

use geometry::{Insets, Scale, Size};
use host_contract::{
    AppArea, Appearance, EditMenu, Haptics, HostAbilities, HostState, KeyConventions, PointerKind,
    Preferences, Scrolling, Sheets, SpellChecker, TimeZoneOffsets,
};

/// What the iOS host reports for a view whose inside is `size`, at a scale of 1, with nothing covered and no
/// on-screen keyboard, in its light appearance and with the fallback preferences it reports.
///
/// The host owns its scroller, so the app is sent where the scroller is instead of scrolling input. It reports that
/// it plays haptics, as the iOS column of the host contract says, though the iOS host itself reports that it plays
/// none so far (`docs/not-yet.md`), and that it has segmented controls of the platform's. It shows sheets, and none
/// shows yet.
#[must_use]
pub fn ios_state(size: Size) -> HostState {
    HostState {
        area: AppArea {
            size,
            scale: Scale(1.0),
            covered: Insets::ZERO,
            keyboard: None,
            window_buttons: None,
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Finger,
            draws_caret: true,
            draws_selection: true,
            handles_selection_gestures: true,
            scrolling: Scrolling::HostScroller,
            key_conventions: KeyConventions::CommandKey,
            haptics: Haptics::Played,
            edit_menu: EditMenu::OnRequest("Open iOS Menu"),
            menus: host_contract::Menus::Drawn,
            alerts: host_contract::Alerts::Drawn,
            day_pickers: host_contract::DayPickers::Drawn,
            paste_control: host_contract::PasteControl::Platform,
            segmented_controls: host_contract::SegmentedControls::Platform,
            covered_top: host_contract::CoveredTop::TextOnly,
            secrets: host_contract::Secrets::Shared,
            window_growth: host_contract::WindowGrowth::Never,
            spell_checker: SpellChecker::None,
            sheets: Sheets::Shown,
            held_rows: host_contract::HeldRows::TimedByApp,
            text_look_up: host_contract::TextLookUp::None,
            settings_platform: "ios",
            host_platform: host_contract::HostPlatform::Ios,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: Some(Duration::from_millis(500)),
            reduce_motion: false,
            body_text_size: 17,
            time_zone: TimeZoneOffsets::utc(),
            replaces_misspelled_words: false,
            capitalizes_sentences: true,
        },
        gesture_values: host_contract::GestureValues {
            finger: host_contract::PointerGestureValues {
                drag_distance: Some(10.0),
                hold_time: Some(Duration::from_millis(500)),
                hold_movement: Some(10.0),
                double_tap_distance: Some(45.0),
            },
            mouse: host_contract::PointerGestureValues::LEFT_TO_THE_KIT,
        },
        sheet: None,
    }
}
