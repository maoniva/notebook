use super::InterfaceModel;

/// Whether the toolbar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToolbarShowing {
    /// It does not show.
    #[default]
    Hidden,
    /// It floats beside the selection.
    Shown,
}

impl InterfaceModel {
    /// Whether the toolbar shows: never while the settings pane is open, after which it shows again if it did before.
    #[must_use]
    pub const fn toolbar(&self) -> ToolbarShowing {
        if self.settings_pane_open() {
            ToolbarShowing::Hidden
        } else {
            self.toolbar
        }
    }

    pub(super) const fn set_toolbar(&mut self, toolbar: ToolbarShowing) -> bool {
        self.toolbar = toolbar;
        true
    }
}
