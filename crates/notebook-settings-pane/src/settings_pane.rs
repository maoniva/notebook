use std::sync::Arc;

use host_contract::{PointerKind, ScrollerName};
use interface_kit::{ControlSizes, FieldEnd, PanelContent, Theme, View, panel};
use notebook_model::SettingValue;
use notebook_settings::{Setting, SettingsInEffect};
use reactive_values::{Derived, Reactive};

use crate::appearance_page::appearance_page;

/// The settings pane's name, which its view is described under.
pub const SETTINGS_PANE: &str = "settings pane";

/// The scroller the settings pane's page scrolls in.
pub const SETTINGS_PANE_SCROLLER: ScrollerName = ScrollerName("settings pane");

pub const SETTINGS_PANE_TITLE: &str = "Appearance";

/// What a control of the settings pane asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsPaneAction {
    /// The pane closes, by Escape, Done, a press outside it or a drag that lets it go.
    Close,
    /// The library's value of every setting of the page is cleared, which the person has confirmed.
    ResetAppearance,
    /// Custom is chosen in the menu of the note date's formats, so that its field shows, holding the pattern in use.
    ChooseCustomNoteDateFormat,
    /// The text in the custom format's field changes, to one that may not read as a pattern.
    TypeCustomNoteDateFormat(String),
    /// Return or Escape is pressed in the custom format's field.
    FinishCustomNoteDateFormat(FieldEnd),
    /// The library's value of a setting changes.
    Set {
        /// The setting.
        setting: &'static Setting,
        /// The value.
        value: SettingValue,
        /// Whether the change is saved, which each move of a slider's drag before its end is not.
        settled: bool,
    },
}

/// The settings the pane shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownSettings {
    /// The library's own values, whatever the current notebook holds, each default filled in.
    pub library: SettingsInEffect,
    /// The defaults on this device.
    pub defaults: SettingsInEffect,
}

/// What the settings pane's views are given.
#[derive(Clone, Copy, Debug)]
pub struct SettingsPaneProps {
    /// The settings it shows, or `None` until they are read at launch, when nothing opens it.
    pub settings: Reactive<Option<Arc<ShownSettings>>>,
    /// The text in the custom format's field, which may not read as a pattern, or `None` while neither
    /// Custom was chosen nor a text typed, or since it ended. The interface model says when it ends.
    pub custom_note_date_format: Reactive<Option<String>>,
    /// Today in the person's time zone, as days since the Unix epoch, which the formats of the note date are shown as.
    pub today: Reactive<i32>,
    /// The device's primary pointer: a finger is not shown the note width, which is not read there.
    pub primary_pointer: Derived<PointerKind>,
    /// The kit's theme on the device, which the tick over the page in a platform sheet is drawn in.
    pub theme: Derived<Theme>,
}

/// The settings pane: the kit's panel, titled "Appearance", holding the page of theme settings.
///
/// Its user opens it as an overlay of views, and turns each [`SettingsPaneAction`] into an action of its own.
#[must_use]
pub fn settings_pane<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    panel(PanelContent {
        name: SETTINGS_PANE,
        title: SETTINGS_PANE_TITLE,
        scroller: SETTINGS_PANE_SCROLLER,
        line_length: f32::from(ControlSizes::MOUSE.form_row_height),
        close: SettingsPaneAction::Close.into(),
        body: appearance_page(props),
    })
}
