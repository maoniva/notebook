use std::cell::Cell;

use host_contract::{
    Alerts, CoveredTop, DayPickers, EditMenu, Haptics, HeldRows, HostAbilities, HostPlatform,
    KeyConventions, Menus, PasteControl, PointerKind, Scrolling, Secrets, SegmentedControls,
    Sheets, SpellChecker, TextLookUp, WindowGrowth,
};

thread_local! {
    pub static ON_A_MAC: Cell<bool> = const { Cell::new(false) };
}

pub fn abilities() -> HostAbilities {
    let on_a_mac = ON_A_MAC.get();
    HostAbilities {
        primary_pointer: PointerKind::Mouse,
        draws_caret: false,
        draws_selection: false,
        handles_selection_gestures: false,
        scrolling: Scrolling::AppMomentum,
        key_conventions: if on_a_mac {
            KeyConventions::CommandKey
        } else {
            KeyConventions::ControlKey
        },
        haptics: Haptics::NotPlayed,
        edit_menu: EditMenu::None,
        menus: Menus::Drawn,
        alerts: Alerts::Drawn,
        day_pickers: DayPickers::Drawn,
        segmented_controls: SegmentedControls::Drawn,
        paste_control: PasteControl::Drawn,
        covered_top: CoveredTop::Backed,
        secrets: Secrets::DeviceOnly,
        window_growth: WindowGrowth::Never,
        spell_checker: SpellChecker::None,
        sheets: Sheets::NotShown,
        held_rows: HeldRows::TimedByApp,
        text_look_up: TextLookUp::None,
        host_platform: if on_a_mac {
            HostPlatform::Macos
        } else {
            HostPlatform::Linux
        },
        settings_platform: "web",
    }
}
