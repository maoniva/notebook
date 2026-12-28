use geometry::pixels_from_whole_i64;

use crate::viewport::ViewportPicture;

/// How far the notes are drawn from where the viewport offset puts them while a host's scroller moves them.
///
/// It is the bounce past an end, in whole pixels, and the scroller's fraction of a pixel past that, as a
/// [`ViewportPicture`] draws them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NotesShift {
    /// The bounce past an end.
    pub bounce: i32,
    /// The scroller's fraction of a pixel past it.
    pub scroller_fraction: f32,
}

impl NotesShift {
    /// The shift `picture` draws the notes with.
    #[must_use]
    pub const fn of(picture: ViewportPicture) -> Self {
        Self {
            bounce: picture.bounce,
            scroller_fraction: picture.scroller_fraction,
        }
    }

    /// How far below the top of the app area a place `below_viewport_top` pixels below the viewport's top is drawn.
    #[must_use]
    pub fn on_screen(self, below_viewport_top: i64) -> f32 {
        pixels_from_whole_i64(below_viewport_top - i64::from(self.bounce)) - self.scroller_fraction
    }
}
