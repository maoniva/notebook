/// The margins of a note view and the note separator between two note views, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteViewMargins {
    /// The least top margin of any note view, which a note whose blocks leave no room over the two least margins has.
    pub top_margin: u32,
    /// The least bottom margin of any note view, which a note whose blocks leave no room over the two least margins
    /// has.
    pub bottom_margin: u32,
    /// The height of the note separator between two note views.
    pub separator_height: u32,
    /// The share of the room a note's blocks and the two least margins leave in the viewport, in percent, that goes
    /// into its top margin. The rest goes into its bottom margin.
    pub room_above_short_note_percent: u32,
    /// How much of each margin the note views keep.
    pub spacing: NoteSpacing,
}

/// How much of the margins every other number gives a note view keeps, evenly from one line to all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteSpacing {
    /// How tall every margin is at a share of 0, one line of body text, in ten-thousandths of a pixel.
    pub line: u32,
    /// How far each margin is from the line to its widest, in ten-thousandths.
    pub share: u32,
}

impl NoteSpacing {
    /// Every margin at its widest.
    pub const WIDEST: Self = Self {
        line: 0,
        share: WHOLE_SHARE,
    };

    pub(crate) fn margin(self, widest: u64) -> u64 {
        let whole = u64::from(WHOLE_SHARE);
        let share = u64::from(self.share.min(WHOLE_SHARE));
        let in_parts = u64::from(self.line) * (whole - share) + widest * whole * share;
        (in_parts + whole * whole / 2) / (whole * whole)
    }
}

const WHOLE_SHARE: u32 = 10_000;
