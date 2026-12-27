//! What the settings pane shows: its page of theme settings, titled "Appearance", in the kit's panel, whose rows send
//! [`SettingsPaneAction`]s.
//!
//! `docs/design/settings.md`, "The settings pane", holds the design. The pane shows and changes the library's own
//! values ([`ShownSettings`]), and keeps none itself: the text in the custom format's field is the interface model's.
//! Its page holds a group Text, with the mode, the font, the weight, the font size, the line height and the note width,
//! which a finger is not shown; a group Paragraphs and lists, with the spacings and the first line indent; a group
//! Between notes; a group Note date, whose Custom format is typed in a field with an example and a key to the codes;
//! and Reset Appearance, which asks first. With a finger its user's appearance preview stays at its foot. Whether it is
//! open is the interface model's, and where it lies the kit's panel's. [`SampleNotes`] is the fixed text the appearance
//! preview draws, which the app lays out.

mod appearance_page;
mod custom_note_date_format;
mod library_value;
mod note_date_rows;
mod reset_appearance;
mod sample_notes;
mod setting_segment;
mod setting_sliders;
mod settings_pane;

pub use sample_notes::{SAMPLE_WRITTEN_DAY, SampleNotes};
pub use settings_pane::{
    SETTINGS_PANE, SETTINGS_PANE_SCROLLER, SettingsPaneAction, SettingsPaneProps, ShownSettings,
    settings_pane,
};
