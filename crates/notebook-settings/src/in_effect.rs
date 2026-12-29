use notebook_model::{DatePattern, SettingValue};

use crate::declared::{
    APPEARANCE_MODE, BLOCK_SPACING, FIRST_LINE_INDENT, FONT, FONT_WEIGHT, LINE_HEIGHT,
    LIST_ITEM_SPACING, NOTE_DATE_FORMAT, NOTE_DATE_OPACITY, NOTE_DATE_SHOWN, NOTE_DATE_SIZE,
    NOTE_DATE_SPACE_BELOW, NOTE_SEPARATOR_OPACITY, NOTE_SEPARATOR_WIDTH, NOTE_SPACING, SIDE_MARGIN,
    Setting, TEXT_SIZE, TEXT_WIDTH,
};

/// Whether the app follows the system's look or is always light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppearanceMode {
    /// Follows the system's look.
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// The font of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    /// The platform's own font, or Inter where the platform names none.
    System,
    /// EB Garamond, which the app carries.
    EbGaramond,
}

impl Font {
    /// Whether the font has every weight `font_weight` offers.
    #[must_use]
    pub const fn has_every_weight(self) -> bool {
        match self {
            Self::System => true,
            Self::EbGaramond => false,
        }
    }
}

/// Which of a note's dates the note date shows, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteDateShown {
    /// No note date.
    None,
    /// The note's written day.
    Written,
    /// The day of the note's modified time.
    Modified,
}

/// The value of every setting of the Appearance panel in one notebook on this device, each default filled in and each
/// value read into its range.
///
/// Amounts are as stored: pixels, ten-thousandths or lines, as each setting says.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SettingsInEffect {
    /// `appearance_mode`.
    pub appearance_mode: AppearanceMode,
    /// `font`.
    pub font: Font,
    /// `font_weight`: 300, 350 or 400.
    pub font_weight: u16,
    /// `text_size`, in whole pixels.
    pub text_size: u16,
    /// `line_height`, in ten-thousandths of the text size.
    pub line_height: u32,
    /// `text_width`, in whole pixels.
    pub text_width: u32,
    /// `side_margin`, in whole pixels.
    pub side_margin: u16,
    /// `block_spacing`, in ten-thousandths of a line.
    pub block_spacing: u32,
    /// `first_line_indent`, in ten-thousandths of the width of the digit 0.
    pub first_line_indent: u32,
    /// `list_item_spacing`, in ten-thousandths of a line.
    pub list_item_spacing: u32,
    /// `note_spacing`, in ten-thousandths of the room a margin can take.
    pub note_spacing: u32,
    /// `note_separator_opacity`, in ten-thousandths.
    pub note_separator_opacity: u32,
    /// `note_separator_width`, in ten-thousandths of the way from 40 pixels to the text column's width.
    pub note_separator_width: u32,
    /// `note_date_shown`.
    pub note_date_shown: NoteDateShown,
    /// `note_date_format`.
    pub note_date_format: DatePattern,
    /// `note_date_opacity`, in ten-thousandths.
    pub note_date_opacity: u32,
    /// `note_date_size`, in ten-thousandths of the way from body text to a large heading.
    pub note_date_size: u32,
    /// `note_date_space_below`, in whole lines.
    pub note_date_space_below: u8,
}

/// The two switches of spelling in effect on this device, of which a notebook holds no value and the Appearance panel
/// shows none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpellingInEffect {
    /// `check_spelling`.
    pub check_spelling: bool,
    /// `correct_spelling`.
    pub correct_spelling: bool,
}

/// The switch of capitals in effect on this device, `capitalize_sentences`, of which a notebook holds no value and the
/// Appearance panel shows none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CapitalsInEffect {
    /// The person has not chosen, and the platform's own switch says whether they are on.
    PlatformsOwn {
        /// Whether they are on.
        on: bool,
    },
    /// The person chose, whatever the platform's switch says.
    Chosen {
        /// Whether they are on.
        on: bool,
    },
}

impl CapitalsInEffect {
    /// Whether the start of a sentence gets a capital.
    #[must_use]
    pub const fn are_on(self) -> bool {
        match self {
            Self::PlatformsOwn { on } | Self::Chosen { on } => on,
        }
    }

    /// Whether the person turned them on, whatever the platform says.
    #[must_use]
    pub const fn person_chose_on(self) -> bool {
        matches!(self, Self::Chosen { on: true })
    }

    /// Whether the person turned them off, whatever the platform says.
    #[must_use]
    pub const fn person_chose_off(self) -> bool {
        matches!(self, Self::Chosen { on: false })
    }
}

impl SettingsInEffect {
    /// The value of one setting as it would be stored, a choice by its stored name, or `None` for a setting that is
    /// none of the Appearance panel's.
    #[must_use]
    pub fn value(&self, setting: &Setting) -> Option<SettingValue> {
        let number = |value: u32| SettingValue::Number(i64::from(value));
        let text = |value: &str| SettingValue::Text(value.to_owned());
        let mode = stored_name(&APPEARANCE_MODE_CHOICES, self.appearance_mode);
        let font = stored_name(&FONT_CHOICES, self.font);
        let note_date_shown = stored_name(&NOTE_DATE_SHOWN_CHOICES, self.note_date_shown);
        [
            (&APPEARANCE_MODE, text(mode)),
            (&FONT, text(font)),
            (&FONT_WEIGHT, number(self.font_weight.into())),
            (&TEXT_SIZE, number(self.text_size.into())),
            (&LINE_HEIGHT, number(self.line_height)),
            (&TEXT_WIDTH, number(self.text_width)),
            (&SIDE_MARGIN, number(self.side_margin.into())),
            (&BLOCK_SPACING, number(self.block_spacing)),
            (&FIRST_LINE_INDENT, number(self.first_line_indent)),
            (&LIST_ITEM_SPACING, number(self.list_item_spacing)),
            (&NOTE_SPACING, number(self.note_spacing)),
            (&NOTE_SEPARATOR_OPACITY, number(self.note_separator_opacity)),
            (&NOTE_SEPARATOR_WIDTH, number(self.note_separator_width)),
            (&NOTE_DATE_SHOWN, text(note_date_shown)),
            (&NOTE_DATE_FORMAT, text(self.note_date_format.text())),
            (&NOTE_DATE_OPACITY, number(self.note_date_opacity)),
            (&NOTE_DATE_SIZE, number(self.note_date_size)),
            (
                &NOTE_DATE_SPACE_BELOW,
                number(self.note_date_space_below.into()),
            ),
        ]
        .into_iter()
        .find(|(named, _)| named.name() == setting.name())
        .map(|(_, value)| value)
    }
}

/// The appearance mode's choices by their stored names, the first its default.
pub const APPEARANCE_MODE_CHOICES: [(&str, AppearanceMode); 3] = [
    ("system", AppearanceMode::System),
    ("light", AppearanceMode::Light),
    ("dark", AppearanceMode::Dark),
];
/// The font's choices by their stored names, the first its default, which "inter", stored by an earlier version, reads
/// as too.
pub const FONT_CHOICES: [(&str, Font); 2] =
    [("system", Font::System), ("eb_garamond", Font::EbGaramond)];
/// The choices of which note date is shown, by their stored names, the first its default.
pub const NOTE_DATE_SHOWN_CHOICES: [(&str, NoteDateShown); 3] = [
    ("none", NoteDateShown::None),
    ("written", NoteDateShown::Written),
    ("modified", NoteDateShown::Modified),
];

pub const APPEARANCE_MODE_NAMES: [&str; 3] = stored_names(&APPEARANCE_MODE_CHOICES);
pub const FONT_NAMES: [&str; 2] = stored_names(&FONT_CHOICES);
pub const NOTE_DATE_SHOWN_NAMES: [&str; 3] = stored_names(&NOTE_DATE_SHOWN_CHOICES);

const fn stored_names<T: Copy, const N: usize>(
    choices: &[(&'static str, T); N],
) -> [&'static str; N] {
    let mut names = [""; N];
    let mut index = 0;
    while index < N {
        names[index] = choices[index].0;
        index += 1;
    }
    names
}

pub fn choice_named<T: Copy, const N: usize>(choices: &[(&str, T); N], stored_name: &str) -> T {
    choices
        .iter()
        .find(|(name, _)| *name == stored_name)
        .map_or(choices[0].1, |&(_, choice)| choice)
}

fn stored_name<T: Copy + PartialEq, const N: usize>(
    choices: &[(&'static str, T); N],
    choice: T,
) -> &'static str {
    choices
        .iter()
        .find(|(_, named)| *named == choice)
        .map_or(choices[0].0, |(name, _)| *name)
}
