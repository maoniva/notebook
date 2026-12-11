use geometry::Point;
use interface_kit::{BarComing, BarLook, BarMotion};

use crate::shell::NotebookShell;

#[derive(Debug, Default)]
pub(in crate::shell) struct ComingAndGoing {
    coming: Option<BarComing>,
    pub(in crate::shell) motion: Option<BarMotion>,
    pub(in crate::shell) look: BarLook,
    pub(in crate::shell) come_wholly: bool,
    pub(in crate::shell) grows_from: Point,
    pub(in crate::shell) hidden_since_last_frame: bool,
}

impl ComingAndGoing {
    pub(in crate::shell) const fn bar(&self) -> BarComing {
        self.coming
            .expect("the root's values give the shell the toolbar's coming as the app is made")
    }
}

impl NotebookShell {
    /// Keeps `coming`, the toolbar's coming and going, made with the root's values, which the toolbar's views read.
    pub const fn keep_toolbar_coming(&mut self, coming: BarComing) {
        self.toolbar.coming_and_going.coming = Some(coming);
    }
}
