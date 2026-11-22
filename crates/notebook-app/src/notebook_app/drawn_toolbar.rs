use drawing::Colour;
use geometry::{Rect, Scaling};
use host_contract::{PlatformPasteControl, SelectionCover};

use super::NotebookApp;
use super::toolbar::DrawnToolbarControl;

impl NotebookApp {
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
            .control_looks()
            .into_iter()
            .map(|(action_name, look)| DrawnToolbarControl {
                action_name,
                on: look.on,
                enabled: look.enabled,
            })
            .collect();
        Some((toolbar.rect(), controls))
    }

    /// Where the last frame drew the raised fill of the toolbar's chosen heading, as it slides from one segment to
    /// another, or `None` when it drew no toolbar or no heading is chosen.
    ///
    /// A frame holds the fill as one rounded rectangle among many, so this is how a script sees it slide.
    #[must_use]
    pub fn drawn_chosen_heading(&self) -> Option<Rect> {
        self.toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.coming_and_going.look.opacity > 0)?
            .chosen_heading_rect()
    }

    /// How opaque the last frame drew the toolbar, from 0 for not drawn to 255 for drawn whole, as it fades in and out.
    ///
    /// A frame holds the fading toolbar as one faded picture, so this is how a script sees how far it has faded.
    #[must_use]
    pub const fn drawn_toolbar_opacity(&self) -> u8 {
        self.toolbar.coming_and_going.look.opacity
    }

    /// How the last frame scaled the toolbar as it grew in or shrank away: about which point, and by how much, 1
    /// when it drew it at its whole size.
    ///
    /// A frame holds the growing toolbar as one scaled picture, so this is how a script sees how far it has grown.
    #[must_use]
    pub const fn drawn_toolbar_scaling(&self) -> Scaling {
        Scaling::new(
            self.toolbar.coming_and_going.grows_from,
            self.toolbar.coming_and_going.look.scale,
        )
    }

    /// The controls the last frame drew, the toolbar's and the new note control, each by the name of its action,
    /// with where it is.
    ///
    /// A frame holds the controls as shapes and glyphs, so this is how a script finds a control to press.
    #[must_use]
    pub fn drawn_controls(&self) -> Vec<(&'static str, Rect)> {
        let mut controls = match &self.toolbar.toolbar {
            Some(toolbar) if self.toolbar.placed => toolbar.control_rects(),
            _ => Vec::new(),
        };
        controls.extend(self.drawn_new_note_control());
        controls
    }

    pub(super) fn drawn_paste_control(&self, paper: Colour) -> Option<PlatformPasteControl> {
        let toolbar = self.toolbar.toolbar.as_ref()?;
        let control = toolbar.platform_paste_control(paper)?;
        (self.toolbar.coming_and_going.look.opacity > 0).then_some(PlatformPasteControl {
            opacity: self.toolbar.coming_and_going.look.opacity,
            scaling: self.drawn_toolbar_scaling(),
            takes_presses: self.toolbar.placed && self.toolbar.coming_and_going.come_wholly,
            ..control
        })
    }

    pub(super) fn drawn_selection_cover(&self) -> Option<SelectionCover> {
        let host_draws_selection = self.host_state?.abilities.draws_selection;
        let toolbar = self
            .toolbar
            .toolbar
            .as_ref()
            .filter(|_| host_draws_selection)?;
        let opacity = self.toolbar.coming_and_going.look.opacity;
        (opacity > 0).then(|| {
            let (rect, items) = toolbar.glass();
            SelectionCover {
                rect,
                items,
                opacity,
                scaling: self.drawn_toolbar_scaling(),
            }
        })
    }
}
