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

/// How the info sidebar's dates read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DatesRead {
    /// As a full date and time.
    #[default]
    Full,
    /// As how long ago, such as "3 days ago".
    Relative,
}

impl DatesRead {
    /// The other way of reading dates.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Full => Self::Relative,
            Self::Relative => Self::Full,
        }
    }
}

impl InterfaceModel {
    /// The same model with `open` open, as the device last had them, in place of the sidebars open at a first
    /// launch, each shown in full.
    #[must_use]
    pub const fn with_open_sidebars(mut self, open: OpenSidebars) -> Self {
        self.open_sidebars = open;
        self.chrome = super::ChromeShowing::with_open(open);
        self
    }

    /// Which sidebars are open.
    #[must_use]
    pub const fn open_sidebars(&self) -> OpenSidebars {
        self.open_sidebars
    }

    /// The same model with dates reading as `dates_read`, as the device last had them, in place of full dates.
    #[must_use]
    pub const fn with_dates_read(mut self, dates_read: DatesRead) -> Self {
        self.dates_read = dates_read;
        self
    }

    /// How the info sidebar's dates read.
    #[must_use]
    pub const fn dates_read(&self) -> DatesRead {
        self.dates_read
    }
}
