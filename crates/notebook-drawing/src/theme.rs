use drawing::Colour;
use geometry::{WHOLE_SHARE, share_of_the_way, whole_pixels_u16};
use notebook_view::{NoteSpacing, NoteViewMargins};
use text_layout::{FontFamily, ParagraphStyle, TextColours};

use crate::type_settings::{DEFAULT_LINE_HEIGHT, NoteDateTypeSettings, TypeSettings};

/// The colours a notebook view is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The background behind everything.
    pub paper: Colour,
    /// The text and the list markers.
    pub ink: Colour,
    /// The text of a checked checkbox list item.
    pub checked_ink: Colour,
    /// The fill behind highlighted text.
    pub highlight: Colour,
    /// The note separators and section breaks.
    pub separator: Colour,
    /// The fill behind selected text.
    pub selection: Colour,
    /// The fill behind the found word of the search hit opened last, under the selection: the system's yellow at 0.35 over
    /// the paper, as the Swift app filled it on the iPhone.
    pub found_word: Colour,
    /// The dots under a misspelled word: in the light appearance the red `UITextView` draws them in.
    pub misspelled_word: Colour,
}

impl Theme {
    /// Dark ink on light paper.
    pub const LIGHT: Self = Self {
        paper: Colour::opaque(255, 254, 252),
        ink: Colour::opaque(55, 52, 44),
        checked_ink: Colour::opaque(150, 146, 136),
        highlight: Colour::opaque(255, 236, 153),
        separator: Colour::opaque(226, 223, 216),
        selection: Colour::opaque(199, 220, 250),
        found_word: Colour::opaque(255, 237, 164),
        misspelled_word: Colour::opaque(255, 56, 60),
    };

    /// Light ink on dark paper.
    pub const DARK: Self = Self {
        paper: Colour::opaque(0, 0, 0),
        ink: Colour::opaque(224, 224, 224),
        checked_ink: Colour::opaque(128, 125, 118),
        highlight: Colour::opaque(94, 80, 24),
        separator: Colour::opaque(60, 58, 54),
        selection: Colour::opaque(42, 70, 110),
        found_word: Colour::opaque(101, 87, 15),
        misspelled_word: Colour::opaque(255, 66, 69),
    };

    pub(crate) const fn text_colours(self, checked: bool) -> TextColours {
        TextColours {
            ink: if checked { self.checked_ink } else { self.ink },
            highlight: self.highlight,
        }
    }
}

/// The sizes of the underlines under composing text, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComposingUnderlineSizes {
    /// The thickness of the underline of composing text with no clauses, and of a clause not being converted.
    pub thin: f32,
    /// The thickness of the underline of the clause being converted.
    pub heavy: f32,
    /// How far above the bottom of its line an underline's bottom is.
    pub raise: f32,
    /// The gap left at the end of each underline, so that clauses next to each other read apart.
    pub gap_after: f32,
}

/// The sizes of the underlines under composing text.
pub const COMPOSING_UNDERLINES: ComposingUnderlineSizes = ComposingUnderlineSizes {
    thin: 1.0,
    heavy: 2.0,
    raise: 3.0,
    gap_after: 2.0,
};

/// The sizes of the row of dots under a misspelled word, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MisspelledUnderlineSizes {
    /// How wide and tall each round dot is.
    pub dot: f32,
    /// The gap between two dots.
    pub gap: f32,
    /// How far above the bottom of its line the dots' bottom is, as a composing underline's.
    pub raise: f32,
}

/// The sizes of the row of dots under a misspelled word, as `UITextView` draws them.
pub const MISSPELLED_UNDERLINES: MisspelledUnderlineSizes = MisspelledUnderlineSizes {
    dot: 8.0 / 3.0,
    gap: 4.0 / 3.0,
    raise: COMPOSING_UNDERLINES.raise,
};

/// The margins of every note view at the default note spacing.
///
/// They are the least top margin and bottom margin, the share of a short note's room over them that goes above it, and
/// the height of the note separators between note views.
pub const NOTE_VIEW_MARGINS: NoteViewMargins = NoteViewMargins {
    top_margin: 200,
    bottom_margin: 200,
    separator_height: 1,
    room_above_short_note_percent: 40,
    spacing: NoteSpacing::WIDEST,
};

/// How much wider than the found word's text, on each side, the fill behind it is drawn, in whole pixels.
pub const FOUND_WORD_OVERHANG: u16 = 1;

/// The text size the app lays out at before it holds the settings, in whole pixels.
pub const DEFAULT_TEXT_SIZE: u16 = 13;

/// The text width where the person's own is not read, in pixels: with a finger, and before the settings are held.
pub const DEFAULT_TEXT_WIDTH: u16 = 544;

/// The least room between the text and each side of the app area, in pixels.
pub const SIDE_MARGIN: u16 = 24;

/// The share of the height nothing covers that the appearance preview takes.
pub const APPEARANCE_PREVIEW_SHARE_OF_HEIGHT: f32 = 1.0 / 3.0;

/// The room the appearance preview keeps above a heading or a note date it shows, in whole pixels.
pub const APPEARANCE_PREVIEW_ROOM_ABOVE: u16 = SIDE_MARGIN;

/// The widths a sidebar beside the notebook view opens at first and may be dragged between, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SidebarWidths {
    /// The width at a first launch.
    pub first: u16,
    /// The least it may be dragged to.
    pub least: u16,
    /// The most it may be dragged to.
    pub most: u16,
}

/// The widths of the notes sidebar.
pub const NOTES_SIDEBAR_WIDTHS: SidebarWidths = SidebarWidths {
    first: 250,
    least: 230,
    most: 400,
};

/// The widths of the info sidebar.
pub const INFO_SIDEBAR_WIDTHS: SidebarWidths = SidebarWidths {
    first: 230,
    least: 230,
    most: 500,
};

/// The least width the text column asks the window to keep for it beside the open sidebars, in pixels.
pub const LEAST_TEXT_COLUMN_WIDTH: u16 = 440;

/// The width of a note separator at the least width setting, in pixels, or the width of narrower text.
pub const LEAST_NOTE_SEPARATOR_WIDTH: u16 = 40;

/// The least height of a desktop window's inside, in pixels.
pub const LEAST_WINDOW_HEIGHT: u16 = 360;

/// The height of the new note control's place, the end of the last note view's bottom margin, in whole pixels.
///
/// At the default note spacing it is no taller than any note view's bottom margin, so the control fits there and adds
/// nothing to the notebook height. Where a closer note spacing leaves a shorter margin, the notebook view goes on
/// below the last note view until the place fits.
pub const NEW_NOTE_CONTROL_HEIGHT: u32 = 64;

/// How far a finger pulls the notebook view past its end to arm a new note, and how the new note control shows the
/// pull in the room past the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NewNotePull {
    /// How far past the end, in whole pixels, the pull arms a new note.
    pub arming_distance: u32,
    /// How opaque the control is, in 255ths, just short of the arming distance. A shorter pull shows it fainter, in
    /// proportion to its distance.
    pub opacity_before_armed: u8,
    /// How opaque the control is, in 255ths, once the pull is armed.
    pub opacity_when_armed: u8,
    /// Whether the control is drawn on once the pull is armed, in the interface kit's look for a control that is on.
    pub on_when_armed: bool,
}

/// The pull past the end that makes a new note.
pub const NEW_NOTE_PULL: NewNotePull = NewNotePull {
    arming_distance: 140,
    opacity_before_armed: 178,
    opacity_when_armed: 255,
    on_when_armed: true,
};

/// How one kind of block, or the note date, is set: its type, and the space above and below its text, which are part of
/// its height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KindTypography {
    /// The type of its text.
    pub paragraph: ParagraphStyle,
    /// The space above its text, in pixels.
    pub space_above: u16,
    /// The space below its text, in pixels.
    pub space_below: u16,
}

/// The sizes a notebook view's blocks are laid out and drawn at, for one set of type settings: the design values that
/// decide where lines break and how tall blocks are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Typography {
    /// Body blocks, list items and section breaks.
    pub body: KindTypography,
    /// The space between two list items that follow one another, in place of the space below body text, in pixels.
    pub space_between_list_items: u16,
    /// Large headings.
    pub large_heading: KindTypography,
    /// Small headings.
    pub small_heading: KindTypography,
    /// The note date above a note's first block, or `None` when none shows.
    pub note_date: Option<KindTypography>,
    /// How far each step of indent moves a block right, in pixels. A list item's text sits one more step right,
    /// with its list marker in that step, so a child block's text lines up with its parent block's.
    pub indent_step: u16,
    /// The room between a list marker and its item's text, in pixels.
    pub marker_gap: u16,
    /// The width and height of a checkbox, in pixels.
    pub checkbox_size: u16,
    /// How wide a section break's divider is, in pixels.
    pub section_break_width: u16,
    /// How thick a section break's divider is, in pixels.
    pub section_break_thickness: u16,
    /// How wide the caret is, in pixels.
    pub caret_width: u16,
    /// How wide a selection that runs on past a block's end is filled past the end of its text, for the line break,
    /// in pixels: about a space, as the platforms' text views show a selected line break, so that an empty block in
    /// a selection shows that it is selected.
    pub line_break_width: u16,
}

const BASE_TEXT_SIZE: u16 = 17;

const BASE: Typography = Typography {
    body: KindTypography {
        paragraph: ParagraphStyle {
            family: FontFamily::System,
            font_size: 17,
            line_height: 26,
            weight: 400,
            bold_weight: 700,
        },
        space_above: 0,
        space_below: 8,
    },
    space_between_list_items: 8,
    large_heading: KindTypography {
        paragraph: ParagraphStyle {
            family: FontFamily::System,
            font_size: 26,
            line_height: 34,
            weight: 650,
            bold_weight: 850,
        },
        space_above: 18,
        space_below: 6,
    },
    small_heading: KindTypography {
        paragraph: ParagraphStyle {
            family: FontFamily::System,
            font_size: 20,
            line_height: 28,
            weight: 600,
            bold_weight: 800,
        },
        space_above: 12,
        space_below: 4,
    },
    note_date: None,
    indent_step: 28,
    marker_gap: 8,
    checkbox_size: 15,
    section_break_width: 84,
    section_break_thickness: 1,
    caret_width: 2,
    line_break_width: 5,
};

impl Typography {
    /// The typography of `settings`: every size of the 17 px table scaled by the text size, each line height by the
    /// line height too, and the spaces below body text taken as shares of its line, each rounded once to a whole
    /// pixel. The space above and below a heading follows the text size alone. A weight past what the family has is its
    /// nearest.
    #[must_use]
    pub fn of(settings: TypeSettings) -> Self {
        let scale = |pixels: u16| scaled(pixels, settings, Factor::ONE);
        let line_height = Factor {
            numerator: settings.line_height,
            denominator: DEFAULT_LINE_HEIGHT,
        };
        let weights = settings.family.weights();
        let weight = |base: u16| {
            (base + settings.weight)
                .saturating_sub(BASE.body.paragraph.weight)
                .clamp(*weights.start(), *weights.end())
        };
        let kind = |base: KindTypography| KindTypography {
            paragraph: ParagraphStyle {
                family: settings.family,
                font_size: scale(base.paragraph.font_size),
                line_height: scaled(base.paragraph.line_height, settings, line_height),
                weight: weight(base.paragraph.weight),
                bold_weight: weight(base.paragraph.bold_weight),
            },
            space_above: scale(base.space_above),
            space_below: scale(base.space_below),
        };
        let share_of_a_line = |share: u32| share_of_a_line(share, settings, line_height);
        let body = KindTypography {
            space_below: share_of_a_line(settings.block_spacing),
            ..kind(BASE.body)
        };
        let large_heading = kind(BASE.large_heading);
        Self {
            body,
            space_between_list_items: share_of_a_line(settings.list_item_spacing),
            large_heading,
            small_heading: kind(BASE.small_heading),
            note_date: settings.note_date.map(|note_date| {
                note_date_typography(note_date, body.paragraph, large_heading.paragraph)
            }),
            indent_step: scale(BASE.indent_step),
            marker_gap: scale(BASE.marker_gap),
            checkbox_size: scale(BASE.checkbox_size),
            section_break_width: scale(BASE.section_break_width),
            section_break_thickness: scale(BASE.section_break_thickness),
            caret_width: scale(BASE.caret_width),
            line_break_width: scale(BASE.line_break_width),
        }
    }
}

impl TypeSettings {
    /// A line, which the shares of a line are of, in ten-thousandths of a pixel: body text's line height before it is
    /// rounded to a whole pixel.
    #[must_use]
    pub fn line_in_ten_thousandths(self) -> u32 {
        let numerator = u64::from(BASE.body.paragraph.line_height)
            * u64::from(self.text_size)
            * u64::from(self.line_height)
            * u64::from(WHOLE_SHARE);
        let denominator = u64::from(BASE_TEXT_SIZE) * u64::from(DEFAULT_LINE_HEIGHT);
        u32::try_from((numerator + denominator / 2) / denominator).unwrap_or(u32::MAX)
    }
}

impl Typography {
    /// How far a note's first block lies below the top of its note date, or 0 when no note date shows.
    #[must_use]
    pub fn note_date_height(&self) -> u32 {
        self.note_date.map_or(0, |note_date| {
            u32::from(note_date.paragraph.line_height) + u32::from(note_date.space_below)
        })
    }

    /// How thick an unchecked checkbox's border is: a tenth of the checkbox, and at least a pixel.
    #[must_use]
    pub fn checkbox_border(&self) -> f32 {
        (f32::from(self.checkbox_size) / 10.0).max(1.0)
    }
}

fn note_date_typography(
    note_date: NoteDateTypeSettings,
    body: ParagraphStyle,
    large_heading: ParagraphStyle,
) -> KindTypography {
    let between = |from: u16, to: u16| {
        let size = share_of_the_way(u64::from(from), u64::from(to), note_date.size);
        u16::try_from(size).unwrap_or(to)
    };
    KindTypography {
        paragraph: ParagraphStyle {
            font_size: between(body.font_size, large_heading.font_size),
            line_height: between(body.line_height, large_heading.line_height),
            ..body
        },
        space_above: 0,
        space_below: body
            .line_height
            .saturating_mul(u16::from(note_date.space_below)),
    }
}

#[derive(Clone, Copy)]
struct Factor {
    numerator: u32,
    denominator: u32,
}

impl Factor {
    const ONE: Self = Self {
        numerator: 1,
        denominator: 1,
    };
}

fn scaled(pixels: u16, settings: TypeSettings, by: Factor) -> u16 {
    rounded(
        u64::from(pixels) * u64::from(settings.text_size) * u64::from(by.numerator),
        u64::from(BASE_TEXT_SIZE) * u64::from(by.denominator),
    )
}

fn share_of_a_line(share: u32, settings: TypeSettings, line_height: Factor) -> u16 {
    let line = u64::from(BASE.body.paragraph.line_height)
        * u64::from(settings.text_size)
        * u64::from(line_height.numerator);
    rounded(
        line * u64::from(share),
        u64::from(BASE_TEXT_SIZE) * u64::from(line_height.denominator) * u64::from(WHOLE_SHARE),
    )
}

fn rounded(numerator: u64, denominator: u64) -> u16 {
    let nearest = (numerator * 2 + denominator) / (denominator * 2);
    whole_pixels_u16(u32::try_from(nearest).unwrap_or(u32::MAX))
}
