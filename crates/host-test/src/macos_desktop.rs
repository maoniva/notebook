use std::time::Duration;

use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{
    AppArea, Appearance, EditMenu, Haptics, HostAbilities, HostState, KeyConventions, PointerKind,
    Preferences, Scrolling, Sheets, SpellChecker, TimeZoneOffsets,
};

const MACOS_TITLE_BAR_HEIGHT: f32 = 66.0;

const MACOS_WINDOW_BUTTONS: Rect = Rect::new(Point::new(19.0, 19.0), Size::new(60.0, 14.0));

/// What the macOS host reports for a window whose inside is `size`.
///
/// It is at a scale of 1, with its title bar covering a band 66 pixels tall at the top and the window's own buttons
/// where the host reports them for its window with an empty toolbar in the unified style, in its light appearance and
/// with the fallback preferences it reports.
///
/// Unlike the macOS host, it has no checker of spelling and leaves the menus to the kit, until a script's host line
/// says otherwise.
///
/// The host owns its scroller, so the app is sent where the scroller is instead of scrolling input.
#[must_use]
pub fn macos_desktop_state(size: Size) -> HostState {
    HostState {
        area: AppArea {
            size,
            scale: Scale(1.0),
            covered: Insets {
                top: MACOS_TITLE_BAR_HEIGHT,
                ..Insets::ZERO
            },
            keyboard: None,
            window_buttons: Some(MACOS_WINDOW_BUTTONS),
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Mouse,
            draws_caret: false,
            draws_selection: false,
            handles_selection_gestures: false,
            scrolling: Scrolling::HostScroller,
            key_conventions: KeyConventions::CommandKey,
            haptics: Haptics::Played,
            edit_menu: EditMenu::None,
            menus: host_contract::Menus::Drawn,
            alerts: host_contract::Alerts::Drawn,
            day_pickers: host_contract::DayPickers::Drawn,
            paste_control: host_contract::PasteControl::Drawn,
            segmented_controls: host_contract::SegmentedControls::Drawn,
            covered_top: host_contract::CoveredTop::Backed,
            secrets: host_contract::Secrets::Unavailable,
            window_growth: host_contract::WindowGrowth::EitherSide,
            spell_checker: SpellChecker::None,
            sheets: Sheets::NotShown,
            held_rows: host_contract::HeldRows::TimedByApp,
            text_look_up: host_contract::TextLookUp::None,
            settings_platform: "macos",
            host_platform: host_contract::HostPlatform::Macos,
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
