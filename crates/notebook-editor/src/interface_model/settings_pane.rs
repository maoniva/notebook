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

    pub(super) const fn toggle_settings_pane(&mut self) -> bool {
        if self.settings_pane_open() {
            return self.close_settings_pane();
        }
        self.settings_pane = SettingsPaneShowing::Open;
        self.dragged_list_item = None;
        self.bring_back_hidden_chrome();
        true
    }

    pub(super) const fn close_settings_pane(&mut self) -> bool {
        std::mem::replace(&mut self.settings_pane, SettingsPaneShowing::Closed).is_open()
    }
}
