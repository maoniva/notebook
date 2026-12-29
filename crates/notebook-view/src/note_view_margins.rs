use geometry::{WHOLE_SHARE, share_of_the_way_in_ten_thousandths};

/// The margins of a note view and the note separator between two note views, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteViewMargins {
    /// The least top margin at the widest note spacing, which a note whose blocks leave no room over the two least
    /// margins has there. A closer spacing takes it down towards one line.
    pub top_margin: u32,
    /// The least bottom margin at the widest note spacing, as [`Self::top_margin`] is the least top margin.
    pub bottom_margin: u32,
    /// The height of the note separator between two note views.
    pub separator_height: u32,
    /// The share of the room a note's blocks and the two least margins leave in the viewport, in percent, that goes
    /// into its top margin at the widest note spacing. The rest goes into its bottom margin.
    pub room_above_short_note_percent: u32,
    /// How much of each margin the note views keep.
    pub spacing: NoteSpacing,
}

/// How much of its margins a note view keeps, evenly from one line to all of them: the note spacing, and the line it
/// starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteSpacing {
    /// How tall every margin is at a share of 0, one line of body text, in ten-thousandths of a pixel.
    pub line_height: u32,
    /// How far each margin is from that line to its widest, in ten-thousandths.
    pub share: u32,
}

impl NoteSpacing {
    /// Every margin at its widest, for before the text settings are known. Its line has no height, so while it is in
    /// use a long note is gone to with no line left above it.
    pub const WIDEST: Self = Self {
        line_height: 0,
        share: WHOLE_SHARE,
    };

    pub(crate) fn line_height_in_pixels(self) -> u64 {
        Self { share: 0, ..self }.margin(0)
    }

    pub(crate) fn margin(self, widest: u64) -> u64 {
        if self.share >= WHOLE_SHARE {
            return widest;
        }
        let ten_thousandths = u64::from(WHOLE_SHARE);
        let divisor = ten_thousandths * ten_thousandths;
        let margin = share_of_the_way_in_ten_thousandths(
            u64::from(self.line_height),
            widest * ten_thousandths,
            self.share,
        );
        (margin + divisor / 2) / divisor
    }
}
