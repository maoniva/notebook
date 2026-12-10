use geometry::{Rect, Scaling};
use interface_kit::PasteControlLook;
use notebook_toolbar::{MoreMenu, Toolbar, ToolbarBarValues, ToolbarComingAndGoing};

use super::NotebookShell;
use super::toolbar::DrawnToolbarControl;

impl NotebookShell {
    /// Keeps how far along the toolbar's bar has scrolled its row, which the bar writes in `values`.
    pub const fn keep_toolbar_row_offset(&mut self, values: ToolbarBarValues) {
        self.toolbar.row_offset = Some(values.row_offset());
    }

    /// Whether the toolbar is placed beside the selection or still drawn.
    #[must_use]
    pub fn toolbar_bar_shown(&self) -> bool {
        self.shown_toolbar_parts().is_some()
    }

    /// Writes how the toolbar's bar looks to `values`, while it is placed or still drawn.
    pub fn stamp_toolbar_bar(&self, values: ToolbarBarValues) {
        if let Some(toolbar) = self.shown_toolbar_parts() {
            values.stamp(toolbar, self.paste_control_drawn(toolbar));
        }
    }

    /// The toolbar's open menu, while the toolbar is placed or still drawn.
    #[must_use]
    pub fn toolbar_open_menu(&self) -> Option<MoreMenu> {
        self.shown_toolbar_parts()?.open_menu().cloned()
    }

    /// How the toolbar comes and goes, and the point it grows from.
    #[must_use]
    pub const fn toolbar_coming_and_going(&self) -> ToolbarComingAndGoing {
        let coming = &self.toolbar.coming_and_going;
        ToolbarComingAndGoing {
            motion: coming.motion,
            grows_from: coming.grows_from,
        }
    }

    /// Whether the toolbar is placed beside the selection, when its bar and its open menu take the pointer.
    #[must_use]
    pub const fn toolbar_placed(&self) -> bool {
        self.toolbar.placed
    }

    fn shown_toolbar_parts(&self) -> Option<&Toolbar> {
        let drawn = self.toolbar.coming_and_going.look.opacity > 0;
        self.toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.placed || drawn)
    }

    /// The toolbar the last frame drew shown, taking presses, with where it was and each control of its row, from the
    /// leading end, or `None` when it drew none or drew it fading out.
    ///
    /// A frame holds the toolbar as shapes and glyphs, so this is how a script sees where it floated and what its
    /// controls showed.
    #[must_use]
    pub fn drawn_toolbar(&self) -> Option<(Rect, Vec<DrawnToolbarControl>)> {
        let toolbar = self
            .toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.placed)?;
        let controls = toolbar
            .control_standings()
            .into_iter()
            .map(|(action_name, standing)| DrawnToolbarControl {
                action_name,
                on: standing.on,
                enabled: standing.enabled,
            })
            .collect();
        Some((toolbar.rect(), controls))
    }

    /// How opaque the app put the toolbar in the last frame, from 0 for not drawn to 255 for drawn whole, as it fades
    /// in and out.
    ///
    /// A toolbar placed but faded to nothing is not in the display list, so this tells a script's checks that one is
    /// placed though none is drawn.
    #[must_use]
    pub const fn drawn_toolbar_opacity(&self) -> u8 {
        self.toolbar.coming_and_going.look.opacity
    }

    fn paste_control_drawn(&self, toolbar: &Toolbar) -> Option<PasteControlLook> {
        let coming = &self.toolbar.coming_and_going;
        let paper = self.bounced_picture(self.host_state?).theme.paper;
        let (ink, fill) = toolbar.paste_control_colours(paper);
        (coming.look.opacity > 0).then_some(PasteControlLook {
            ink,
            fill,
            opacity: coming.look.opacity,
            scaling: Scaling::new(coming.grows_from, coming.look.scale),
            takes_presses: self.toolbar.placed && coming.come_wholly,
        })
    }
}
