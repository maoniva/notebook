use drawing::Colour;
use geometry::{Rect, Scaling};
use host_contract::PlatformPasteControl;
use interface_kit::{ControlDescriptions, PlacedRow};
use notebook_toolbar::{Toolbar, ToolbarComingAndGoing};

use super::NotebookShell;
use super::toolbar::DrawnToolbarControl;

impl NotebookShell {
    /// The toolbar's bar as its view draws it, while the toolbar is drawn.
    #[must_use]
    pub fn toolbar_placed_bar(&self) -> PlacedRow {
        self.drawn_toolbar_parts()
            .map_or_else(PlacedRow::hidden, Toolbar::placed_bar)
    }

    /// The toolbar's open menu as its view draws it, while the toolbar is drawn.
    #[must_use]
    pub fn toolbar_placed_menu(&self) -> PlacedRow {
        self.drawn_toolbar_parts()
            .map_or_else(PlacedRow::hidden, Toolbar::placed_menu)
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

    /// The toolbar's bar where it takes the pointer, while it is placed, drawn or not.
    #[must_use]
    pub fn toolbar_input_bar(&self) -> PlacedRow {
        self.placed_toolbar_parts()
            .map_or_else(PlacedRow::hidden, Toolbar::placed_bar)
    }

    /// The toolbar's open menu where it takes the pointer, while it is placed, drawn or not.
    #[must_use]
    pub fn toolbar_input_menu(&self) -> PlacedRow {
        self.placed_toolbar_parts()
            .map_or_else(PlacedRow::hidden, Toolbar::placed_menu)
    }

    /// Whether the toolbar is placed beside the selection, when it takes the pointer over its bar and its open menu.
    #[must_use]
    pub const fn toolbar_placed(&self) -> bool {
        self.toolbar.placed
    }

    /// The toolbar's controls and its open menu's, while it is placed.
    #[must_use]
    pub fn toolbar_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        if let Some(toolbar) = self.placed_toolbar_parts() {
            toolbar.describe(&mut descriptions);
        }
        descriptions
    }

    fn placed_toolbar_parts(&self) -> Option<&Toolbar> {
        self.toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.placed)
    }

    fn drawn_toolbar_parts(&self) -> Option<&Toolbar> {
        self.toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.coming_and_going.look.opacity > 0)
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

    /// How opaque the app put the toolbar in the last frame, from 0 for not drawn to 255 for drawn whole, as it fades
    /// in and out.
    ///
    /// A toolbar placed but faded to nothing is not in the display list, so this tells a script's checks that one is
    /// placed though none is drawn.
    #[must_use]
    pub const fn drawn_toolbar_opacity(&self) -> u8 {
        self.toolbar.coming_and_going.look.opacity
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

    /// Where the platform's paste control goes over the toolbar's Paste control, as the frame being drawn lays it, while
    /// the platform draws it and the toolbar is drawn.
    #[must_use]
    pub fn paste_control_drawn(&self) -> Option<PlatformPasteControl> {
        let paper = self.bounced_picture(self.host_state?).theme.paper;
        self.drawn_paste_control(paper)
    }

    fn drawn_paste_control(&self, paper: Colour) -> Option<PlatformPasteControl> {
        let toolbar = self.toolbar.toolbar.as_ref()?;
        let control = toolbar.platform_paste_control(paper)?;
        (self.toolbar.coming_and_going.look.opacity > 0).then_some(PlatformPasteControl {
            opacity: self.toolbar.coming_and_going.look.opacity,
            scaling: Scaling::new(
                self.toolbar.coming_and_going.grows_from,
                self.toolbar.coming_and_going.look.scale,
            ),
            takes_presses: self.toolbar.placed && self.toolbar.coming_and_going.come_wholly,
            ..control
        })
    }
}
