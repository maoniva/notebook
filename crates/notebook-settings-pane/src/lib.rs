//! What the settings pane shows: its page of theme settings, titled "Appearance", in the kit's panel, whose rows send
//! [`SettingsPaneAction`]s.
//!
//! `docs/design/settings.md`, "The settings pane", holds the design. The pane shows and changes the library's own values
//! ([`ShownSettings`]), and keeps none itself. Its page holds a group Text, with the mode and the font size, and Reset
//! Appearance, which asks first. Whether it is
//! open is the interface model's, and where it lies the kit's panel's.

mod appearance_page;
mod reset_appearance;
mod settings_pane;

pub use settings_pane::{
    SETTINGS_PANE, SETTINGS_PANE_SCROLLER, SettingsPaneAction, SettingsPaneProps, ShownSettings,
    settings_pane,
};
