use drawing::Colour;
use geometry::{Point, Rect, Size};
use interface_kit::{ControlId, ControlsFade, FloatingControlSizes, Theme, floating_label_size};
use notebook_editor::SearchMode;

use crate::theme::CONTROLS_LEAST_HEIGHT;

/// The search button's id, which its view is named after.
pub const SEARCH_BUTTON: ControlId = ControlId::new("notes sidebar search", 0);

/// The New Note button's id, which its view is named after.
pub const NEW_NOTE_BUTTON: ControlId = ControlId::new("notes sidebar new note", 0);

/// The id of the button that leaves search mode, which its view is named after.
pub const CLOSE_SEARCH_BUTTON: ControlId = ControlId::new("notes sidebar close search", 0);

/// Where the notes sidebar controls lie, and how far the search field has grown.
///
/// The search button, the notebook switcher and the new note button stand in a row over the sidebar's foot, above what
/// the platform covers there and above an on-screen keyboard. As search mode comes on, the search button grows into the
/// search field up to the new note button, which turns into the button that leaves search mode, and the notebook
/// switcher's leading edge gives way to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarControls {
    /// Where the sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// How far up the platform covers the app area at the bottom, as the home indicator does.
    pub covered_bottom: f32,
    /// How far up from the sidebar's foot an on-screen keyboard reaches, 0 when none shows.
    pub keyboard: f32,
    /// Whether search mode is on.
    pub search_mode: SearchMode,
    /// How far the search button has grown into the search field: from 0 for the button to 1 for the field.
    pub search_grown: f32,
    /// How many notes the search found, while there is an answer to one.
    pub search_found: Option<usize>,
    /// The paper the note list fades into under them.
    pub paper: Colour,
    /// Their theme, which sizes them.
    pub theme: Theme,
}

impl NotesSidebarControls {
    /// The room below the last row that brings it clear of the controls and of what fades above them.
    #[must_use]
    pub fn room_below_rows(&self) -> f32 {
        let count = self
            .search_count_size()
            .map_or(0.0, |size| size.height + self.gap());
        self.above_foot() + self.height() + f32::from(self.sizes().fade_above).max(count)
    }

    /// Where the search button lies, grown towards the search field as far as it has.
    #[must_use]
    pub fn search(&self) -> Rect {
        let left = self.content.origin.x + f32::from(self.sizes().side_room);
        let height = self.height();
        let field_width = (self.new_note().origin.x - self.gap() - left).max(height);
        Rect::new(
            Point::new(left, self.top()),
            Size::new(
                (field_width - height)
                    .mul_add(self.search_grown, height)
                    .round(),
                height,
            ),
        )
    }

    /// Where the notebook switcher lies while the search button has not grown.
    #[must_use]
    pub fn notebook_switcher_at_rest(&self) -> Rect {
        Self {
            search_grown: 0.0,
            ..*self
        }
        .notebook_switcher()
    }

    /// Where the notebook switcher lies now, between the search button and the new note button.
    #[must_use]
    pub fn notebook_switcher(&self) -> Rect {
        let search = self.search();
        let left = search.origin.x + search.size.width + self.gap();
        let right = self.new_note().origin.x - self.gap();
        Rect::new(
            Point::new(left, self.top()),
            Size::new((right - left).max(0.0), self.height()),
        )
    }

    /// Where the new note button lies, and the button that leaves search mode in its place.
    #[must_use]
    pub fn new_note(&self) -> Rect {
        let content = self.content;
        let height = self.height();
        let right = content.origin.x + content.size.width - f32::from(self.sizes().side_room);
        Rect::new(
            Point::new(right - height, self.top()),
            Size::new(height, height),
        )
    }

    pub(crate) fn search_count(&self) -> Option<String> {
        match self.search_found? {
            0 => None,
            1 => Some("1 result".to_owned()),
            found => Some(format!("{found} results")),
        }
    }

    pub(crate) fn search_count_place(&self) -> Option<Rect> {
        let size = self.search_count_size()?;
        let search = self.search();
        Some(Rect::new(
            Point::new(search.origin.x, search.origin.y - self.gap() - size.height),
            size,
        ))
    }

    pub(crate) fn fade(&self) -> ControlsFade {
        ControlsFade {
            content: self.content,
            controls_top: self.top(),
            controls_height: self.height(),
            above: f32::from(self.sizes().fade_above),
            paper: self.paper,
        }
    }

    fn search_count_size(&self) -> Option<Size> {
        Some(floating_label_size(&self.search_count()?, &self.theme))
    }

    const fn sizes(&self) -> FloatingControlSizes {
        self.theme.sizes.floating_control
    }

    fn gap(&self) -> f32 {
        f32::from(self.sizes().gap)
    }

    fn height(&self) -> f32 {
        f32::from(self.sizes().control_size).max(CONTROLS_LEAST_HEIGHT)
    }

    fn above_foot(&self) -> f32 {
        (self.covered_bottom + f32::from(self.sizes().foot_room)).max(self.keyboard + self.gap())
    }

    fn top(&self) -> f32 {
        self.content.origin.y + self.content.size.height - self.above_foot() - self.height()
    }
}
