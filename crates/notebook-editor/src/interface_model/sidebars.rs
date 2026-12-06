use notebook_model::NoteOrder;

use super::InterfaceModel;

/// How the sidebars lie beside the notebook view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarArrangement {
    /// Beside it on the desktop, where both may be open at once.
    #[default]
    Beside,
    /// On one strip with it on a phone, which shows one of the three, so that opening one sidebar closes the other.
    Strip,
}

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

impl OpenSidebars {
    /// These with every sidebar but `sidebar` closed, as the strip keeps one open at most.
    #[must_use]
    pub const fn only(self, sidebar: crate::Sidebar) -> Self {
        match sidebar {
            crate::Sidebar::Notes => Self {
                notes: self.notes,
                info: false,
            },
            crate::Sidebar::Info => Self {
                notes: false,
                info: self.info,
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

/// What the note list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteListShows {
    /// The notebook's notes.
    #[default]
    Notes,
    /// The notebook's notes in Recently Deleted.
    RecentlyDeleted,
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

    /// How the sidebars lie beside the notebook view.
    #[must_use]
    pub const fn sidebar_arrangement(&self) -> SidebarArrangement {
        self.sidebar_arrangement
    }

    /// The same model with the sidebars arranged as the host's pointer asks; on the strip both start closed, since
    /// what a device keeps about open sidebars belongs beside the notebook view.
    #[must_use]
    pub const fn with_sidebar_arrangement(mut self, arrangement: SidebarArrangement) -> Self {
        self.sidebar_arrangement = arrangement;
        if matches!(arrangement, SidebarArrangement::Strip) {
            self.open_sidebars = OpenSidebars {
                notes: false,
                info: false,
            };
        }
        self
    }

    pub(super) const fn set_open_sidebars(&mut self, open: OpenSidebars) -> bool {
        self.open_sidebars = open;
        if self.sidebar_covers_notes_on_the_strip() {
            self.toolbar = super::ToolbarShowing::Hidden;
        }
        true
    }

    /// Whether a sidebar is open on the strip, which then shows it in place of the notebook view.
    pub(super) const fn sidebar_covers_notes_on_the_strip(&self) -> bool {
        matches!(self.sidebar_arrangement, SidebarArrangement::Strip)
            && (self.open_sidebars.notes || self.open_sidebars.info)
    }

    pub(super) const fn close_sidebars_on_the_strip(&mut self) {
        if matches!(self.sidebar_arrangement, SidebarArrangement::Strip) {
            self.open_sidebars = OpenSidebars {
                notes: false,
                info: false,
            };
        }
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

    /// The same model with the notes in `note_order`, as the device last had it, in place of the written order.
    #[must_use]
    pub const fn with_note_order(mut self, note_order: NoteOrder) -> Self {
        self.note_order = note_order;
        self
    }

    /// The note order the notebook view and the note list show.
    #[must_use]
    pub const fn note_order(&self) -> NoteOrder {
        self.note_order
    }

    /// Whether the note list shows the notebook's notes or Recently Deleted.
    #[must_use]
    pub const fn note_list_shows(&self) -> NoteListShows {
        self.note_list_shows
    }
}
