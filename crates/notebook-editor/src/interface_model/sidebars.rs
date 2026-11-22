use super::InterfaceModel;

/// Which sidebars are open: where each is going, not how far it has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct OpenSidebars {
    /// Whether the notes sidebar is open.
    pub notes: bool,
    /// Whether the info sidebar is open.
    pub info: bool,
}

impl OpenSidebars {
    /// The sidebars open at a first launch: the notes sidebar alone.
    pub const AT_FIRST_LAUNCH: Self = Self {
        notes: true,
        info: false,
    };

    /// These with `sidebar` opened when it is closed and closed when it is open.
    #[must_use]
    pub const fn toggled(self, sidebar: crate::Sidebar) -> Self {
        match sidebar {
            crate::Sidebar::Notes => Self {
                notes: !self.notes,
                ..self
            },
            crate::Sidebar::Info => Self {
                info: !self.info,
                ..self
            },
        }
    }
}

impl InterfaceModel {
    /// The same model with `open` open, as the device last had them, in place of the sidebars open at a first
    /// launch.
    #[must_use]
    pub const fn with_open_sidebars(mut self, open: OpenSidebars) -> Self {
        self.open_sidebars = open;
        self
    }

    /// Which sidebars are open.
    #[must_use]
    pub const fn open_sidebars(&self) -> OpenSidebars {
        self.open_sidebars
    }
}
