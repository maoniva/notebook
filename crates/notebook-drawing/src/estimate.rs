use crate::theme::{KindTypography, Typography};
use crate::type_settings::TextLayoutEnvironment;

/// What a note holds, counted without reading its blocks: enough to estimate its height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NoteContents {
    /// How many blocks it holds.
    pub block_count: u64,
    /// How many bytes their texts take, in UTF-8.
    pub text_bytes: u64,
    /// How many of its blocks are large headings.
    pub large_heading_count: u64,
    /// How many of its blocks are small headings.
    pub small_heading_count: u64,
}

/// An estimate of a note height from what the note holds, for a note none of whose blocks is laid out.
///
/// It counts a body line for each block and for each width of text, taking a character to be half the text size
/// wide, and the space below each block; then for each heading, how much taller its one line and its spacing are
/// than a body block's. Every block counts the paragraph spacing, list items among them, and the first line indent is
/// left out. A note date that shows adds its height exactly.
#[must_use]
pub fn estimated_note_height(contents: NoteContents, environment: TextLayoutEnvironment) -> u32 {
    let text_size = environment.type_settings.text_size;
    let typography = Typography::of(environment.type_settings);
    let body = typography.body;
    let bytes_per_line =
        (u64::from(environment.text_width) * 2 / u64::from(text_size.max(1))).max(1);
    let lines = contents.block_count + contents.text_bytes / bytes_per_line;
    let height = u64::from(typography.note_date_height())
        + lines * u64::from(body.paragraph.line_height)
        + contents.block_count * u64::from(body.space_below)
        + contents.large_heading_count * extra_height(typography.large_heading, body)
        + contents.small_heading_count * extra_height(typography.small_heading, body);
    u32::try_from(height).unwrap_or(u32::MAX)
}

fn extra_height(heading: KindTypography, body: KindTypography) -> u64 {
    let total = |kind: KindTypography| {
        u64::from(kind.space_above)
            + u64::from(kind.paragraph.line_height)
            + u64::from(kind.space_below)
    };
    total(heading).saturating_sub(total(body))
}
