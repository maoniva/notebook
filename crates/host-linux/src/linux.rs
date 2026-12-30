use std::path::PathBuf;

use host_contract::{
    EditMenu, EmojiFont, EmojiFontSizing, Haptics, HostAbilities, KeyConventions, PointerKind,
    Scrolling, Sheets, SpellChecker,
};
use host_shared::data_folder::{DataFolderEnvironment, linux_cache_folder, linux_data_folder};

pub const ABILITIES: HostAbilities = HostAbilities {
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
};

/// The data folder of the app named `identifier`, such as `com.example.app`, as [`linux_data_folder`] finds it in
/// this process's environment.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    linux_data_folder(identifier, &DataFolderEnvironment::of_process())
}

/// The platform's colour emoji font: the first of [`host_shared::emoji_font::LINUX_EMOJI_FONT_FILES`] that is there,
/// drawn at the size of the text around it, or `None` when none is there.
#[must_use]
pub fn emoji_font() -> Option<EmojiFont> {
    host_shared::emoji_font::linux_emoji_font_file(std::path::Path::is_file).map(|file| EmojiFont {
        file,
        sizing: EmojiFontSizing::TextSize,
    })
}

/// The files of the platform's own font: none, since a Linux system has no one font of its own, so text set in it is
/// set in Inter.
#[must_use]
pub const fn system_font_files() -> Option<host_contract::SystemFontFiles> {
    None
}

/// The cache folder of the app named `identifier`, as [`linux_cache_folder`] finds it in this process's environment.
#[must_use]
pub fn cache_folder(identifier: &str) -> Option<PathBuf> {
    linux_cache_folder(identifier, &DataFolderEnvironment::of_process())
}
