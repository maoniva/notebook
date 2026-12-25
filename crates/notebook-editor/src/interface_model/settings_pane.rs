use super::InterfaceModel;

/// Whether the settings pane is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsPaneShowing {
    /// It is closed.
    #[default]
    Closed,
    /// It is open, over the rest of the interface.
    Open,
}

impl SettingsPaneShowing {
    /// Whether it is open.
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

impl InterfaceModel {
    /// Whether the settings pane is open.
    #[must_use]
    pub const fn settings_pane_open(&self) -> bool {
        self.settings_pane.is_open()
    }

    /// The text in the settings pane's field for a custom format of the note date, or `None` until Custom is chosen or a
    /// text is typed there. It goes as the pane closes.
    #[must_use]
    pub fn custom_note_date_format(&self) -> Option<&str> {
        self.custom_note_date_format.as_deref()
    }

    pub(super) fn edit_custom_note_date_format(&mut self, text: Option<String>) -> bool {
        if !self.settings_pane_open() || self.custom_note_date_format == text {
            return false;
        }
        self.custom_note_date_format = text;
        true
    }

    pub(super) fn toggle_settings_pane(&mut self) -> bool {
        if self.settings_pane_open() {
            return self.close_settings_pane();
        }
        self.settings_pane = SettingsPaneShowing::Open;
        self.dragged_list_item = None;
        self.bring_back_hidden_chrome();
        true
    }

    pub(super) fn close_settings_pane(&mut self) -> bool {
        self.custom_note_date_format = None;
        std::mem::replace(&mut self.settings_pane, SettingsPaneShowing::Closed).is_open()
    }
}
