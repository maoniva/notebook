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
    /// Inter, which the app carries.
    Inter,
    /// The platform's own font.
    System,
    /// EB Garamond, which the app carries.
    EbGaramond,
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

/// The value of every setting in one notebook on this device, each default filled in and each value read into its
/// range. Amounts are as stored: pixels, ten-thousandths or lines, as each setting says.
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
    /// `note_date_format`, a pattern that reads.
    pub note_date_format: String,
    /// `note_date_opacity`, in ten-thousandths.
    pub note_date_opacity: u32,
    /// `note_date_size`, in ten-thousandths of the way from body text to a large heading.
    pub note_date_size: u32,
    /// `note_date_space_below`, in whole lines.
    pub note_date_space_below: u8,
}

/// The appearance mode's choices by their stored names, the first its default.
pub const APPEARANCE_MODE_CHOICES: [(&str, AppearanceMode); 3] = [
    ("system", AppearanceMode::System),
    ("light", AppearanceMode::Light),
    ("dark", AppearanceMode::Dark),
];
/// The font's choices by their stored names, the first its default.
pub const FONT_CHOICES: [(&str, Font); 3] = [
    ("inter", Font::Inter),
    ("system", Font::System),
    ("eb_garamond", Font::EbGaramond),
];
/// The choices of which note date is shown, by their stored names, the first its default.
pub const NOTE_DATE_SHOWN_CHOICES: [(&str, NoteDateShown); 3] = [
    ("none", NoteDateShown::None),
    ("written", NoteDateShown::Written),
    ("modified", NoteDateShown::Modified),
];

pub const APPEARANCE_MODE_NAMES: [&str; 3] = stored_names(&APPEARANCE_MODE_CHOICES);
pub const FONT_NAMES: [&str; 3] = stored_names(&FONT_CHOICES);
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
