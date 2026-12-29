use text_layout::{FontFamily, fingerprint_with};

/// The line height at which each kind keeps its line height of the 17 px table, in ten-thousandths of the text size.
pub const DEFAULT_LINE_HEIGHT: u32 = 15294;
const DEFAULT_WEIGHT: u16 = 400;
const DEFAULT_SPACING: u32 = 3077;

/// The settings the type and spacing of a notebook view's blocks and note dates are made from: the part of the text
/// layout environment the person chooses, but for the text width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeSettings {
    /// The family of the text's fonts.
    pub family: FontFamily,
    /// The text size, in whole pixels.
    pub text_size: u16,
    /// The line height of body text, in ten-thousandths of the text size. Headings follow in proportion.
    pub line_height: u32,
    /// The weight of body text that is not bold. Every other weight keeps its distance from it.
    pub weight: u16,
    /// The space below a body block, and below the last list item of a list, in ten-thousandths of a line.
    pub block_spacing: u32,
    /// The space between two list items that follow one another, in ten-thousandths of a line.
    pub list_item_spacing: u32,
    /// How far in the first line of a body block at indent 0 starts, in ten-thousandths of the width of the digit 0.
    pub first_line_indent: u32,
    /// How each note's note date is set, or `None` when no note date shows.
    pub note_date: Option<NoteDateTypeSettings>,
}

/// The settings a note date's height is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteDateTypeSettings {
    /// Its size, in ten-thousandths of the way from body text to a large heading.
    pub size: u32,
    /// The space below it, in whole lines of body text.
    pub space_below: u8,
}

impl TypeSettings {
    /// The text size given, with every other setting at its default.
    #[must_use]
    pub const fn at_text_size(text_size: u16) -> Self {
        Self {
            family: FontFamily::System,
            text_size,
            line_height: DEFAULT_LINE_HEIGHT,
            weight: DEFAULT_WEIGHT,
            block_spacing: DEFAULT_SPACING,
            list_item_spacing: DEFAULT_SPACING,
            first_line_indent: 0,
            note_date: None,
        }
    }

    /// `layout_fingerprint` with every setting but the text size mixed in, so that a note height saved at one look is
    /// never taken for a height at another. At their defaults it is `layout_fingerprint` itself, so that they
    /// alone take no saved height from a library that stores none of them.
    #[must_use]
    pub fn fingerprint(self, layout_fingerprint: [u8; 8]) -> [u8; 8] {
        let Self {
            family,
            text_size,
            line_height,
            weight,
            block_spacing,
            list_item_spacing,
            first_line_indent,
            note_date,
        } = self;
        if self == Self::at_text_size(text_size) {
            return layout_fingerprint;
        }
        let mut mixed_in = vec![
            line_height,
            u32::from(weight),
            block_spacing,
            list_item_spacing,
            first_line_indent,
            family_number(family),
        ];
        if let Some(note_date) = note_date {
            mixed_in.extend([note_date.size, u32::from(note_date.space_below)]);
        }
        fingerprint_with(layout_fingerprint, &mixed_in)
    }
}

const fn family_number(family: FontFamily) -> u32 {
    match family {
        FontFamily::Inter => 0,
        FontFamily::EbGaramond => 1,
        FontFamily::System => 2,
    }
}

/// Everything outside a notebook's content that changes where lines break and how tall blocks are, apart from the
/// fonts, which [`text_layout::Fonts`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextLayoutEnvironment {
    /// The width given to text, in whole pixels.
    pub text_width: u16,
    /// The room on the screen between the text and each side of the app area, in whole pixels, where it is narrower
    /// than [`DEFAULT_SIDE_MARGIN`](crate::DEFAULT_SIDE_MARGIN), or `None` where it is not. A list item whose number
    /// reaches further left of the text moves right, and the caret stops at its end after spaces that run on past the
    /// end of a full line.
    pub narrow_room_beside_text: Option<u16>,
    /// The settings of its type and spacing.
    pub type_settings: TypeSettings,
}

impl TextLayoutEnvironment {
    /// `layout_fingerprint` with the settings of the type and spacing mixed in, as [`TypeSettings::fingerprint`] does,
    /// and the room beside the text where it is narrower than the default side margin.
    #[must_use]
    pub fn fingerprint(self, layout_fingerprint: [u8; 8]) -> [u8; 8] {
        let with_settings = self.type_settings.fingerprint(layout_fingerprint);
        self.narrow_room_beside_text.map_or(with_settings, |room| {
            fingerprint_with(with_settings, &[u32::from(room)])
        })
    }
}
