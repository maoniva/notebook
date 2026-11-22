use drawing::FontData;

/// How a platform's text system sizes the glyphs of its emoji font beside text of a given size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EmojiSizing {
    /// At the size of the text around them, each as wide as the font says, as Linux's text systems draw Noto Color
    /// Emoji.
    #[default]
    TextSize,
    /// As Core Text draws Apple Color Emoji on macOS and iOS: larger than the text below 24 pixels, spaced by the
    /// font's tracking table and a whole number of pixels wide (`docs/research/emoji.md`).
    CoreText,
}

/// The emoji font's tracking table, `trak`, for the track nearest 0: its values in font units at each text size.
#[derive(Clone, Debug, Default, PartialEq)]
struct Tracking {
    values_at_sizes: Vec<(f64, f64)>,
}

impl Tracking {
    fn of(font: &FontData) -> Self {
        font.table(*b"trak")
            .and_then(horizontal_tracking)
            .unwrap_or_default()
    }

    fn font_units_at(&self, text_size: f64) -> f64 {
        let values = &self.values_at_sizes;
        let Some(&(first_size, first_value)) = values.first() else {
            return 0.0;
        };
        if text_size <= first_size {
            return first_value.floor();
        }
        let between = values.windows(2).find_map(|pair| {
            let [(size_below, value_below), (size_above, value_above)] = [pair[0], pair[1]];
            (text_size <= size_above).then(|| {
                value_below
                    + (value_above - value_below) * (text_size - size_below)
                        / (size_above - size_below)
            })
        });
        between
            .unwrap_or_else(|| values.last().map_or(0.0, |&(_, value)| value))
            .floor()
    }
}

/// What Core Text does to one emoji of Apple Color Emoji beside text of one size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreTextEmoji {
    /// The size the emoji's glyph is drawn at.
    pub drawn_size: f32,
    /// How far right of where its advance starts the glyph is drawn.
    pub glyph_shift_right: f32,
    /// How far below where the glyph would sit at the drawn size it is drawn, which keeps its middle where it is at
    /// the text's size.
    pub glyph_shift_down: f32,
    /// How far the caret moves past the emoji: its advance at the drawn size with the tracking, rounded to a whole
    /// pixel.
    pub advance: f32,
}

const ENLARGED_UP_TO: f64 = 16.0;
const ENLARGEMENT: f64 = 1.25;
const EASED_UP_TO: f64 = 24.0;
const MIDDLE_ABOVE_BASELINE: f64 = 0.375;
const TRACKING_BEFORE_GLYPH: f64 = 0.4;

/// The size Core Text draws Apple Color Emoji at beside text of `text_size`: a quarter larger up to 16, then growing
/// half as fast as the text until the two meet at 24.
fn drawn_size(text_size: f64) -> f64 {
    if text_size <= ENLARGED_UP_TO {
        text_size * ENLARGEMENT
    } else if text_size <= EASED_UP_TO {
        ENLARGED_UP_TO.mul_add(ENLARGEMENT, (text_size - ENLARGED_UP_TO) / 2.0)
    } else {
        text_size
    }
}

/// The emoji font and the sizing its platform's text system gives it.
#[derive(Clone, Debug)]
pub struct SizedEmojiFont {
    tracking: Option<Tracking>,
    units_per_em: f64,
}

impl SizedEmojiFont {
    pub fn new(font: &FontData, sizing: EmojiSizing) -> Self {
        let units_per_em = font
            .table(*b"head")
            .and_then(|head| head.get(18..20))
            .map_or(1000.0, |bytes| f64::from(u16::from_be_bytes([bytes[0], bytes[1]])));
        let tracking = (sizing == EmojiSizing::CoreText).then(|| Tracking::of(font));
        Self {
            tracking,
            units_per_em,
        }
    }

    /// What Core Text does to an emoji `advance_at_text_size` wide at `text_size`, or `None` when the platform draws
    /// emoji at the text's size.
    pub fn core_text_emoji(&self, text_size: f32, advance_at_text_size: f32) -> Option<CoreTextEmoji> {
        let tracking = self.tracking.as_ref()?;
        let text_size = f64::from(text_size);
        let drawn = drawn_size(text_size);
        let tracking_pixels = tracking.font_units_at(text_size) * drawn / self.units_per_em;
        let advance = f64::from(advance_at_text_size) * drawn / text_size + tracking_pixels;
        Some(CoreTextEmoji {
            drawn_size: drawn as f32,
            glyph_shift_right: (tracking_pixels * TRACKING_BEFORE_GLYPH) as f32,
            glyph_shift_down: (MIDDLE_ABOVE_BASELINE * (drawn - text_size)) as f32,
            advance: advance.round() as f32,
        })
    }
}

fn read_u16(table: &[u8], at: usize) -> Option<u16> {
    let bytes = table.get(at..at + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_fixed(table: &[u8], at: usize) -> Option<f64> {
    let bytes = table.get(at..at + 4)?;
    Some(f64::from(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])) / 65536.0)
}

fn horizontal_tracking(trak: &[u8]) -> Option<Tracking> {
    let data = usize::from(read_u16(trak, 6)?);
    let track_count = usize::from(read_u16(trak, data)?);
    let size_count = usize::from(read_u16(trak, data + 2)?);
    let bytes = trak.get(data + 4..data + 8)?;
    let size_table = usize::try_from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()?;
    let nearest_zero = (0..track_count)
        .filter_map(|index| {
            let entry = data + 8 + 8 * index;
            Some((read_fixed(trak, entry)?, usize::from(read_u16(trak, entry + 6)?)))
        })
        .min_by(|(track, _), (other, _)| track.abs().total_cmp(&other.abs()))?;
    let (_, values) = nearest_zero;
    let values_at_sizes = (0..size_count)
        .map(|index| {
            let size = read_fixed(trak, size_table + 4 * index)?;
            let value = i16::from_be_bytes(trak.get(values + 2 * index..values + 2 * index + 2)?.try_into().ok()?);
            Some((size, f64::from(value)))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Tracking { values_at_sizes })
}
