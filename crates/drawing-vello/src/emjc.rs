const MAGIC: &[u8; 4] = b"emj1";
const HEADER_LENGTH: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowFilter {
    None,
    LeftOrUpperByBase,
    Left,
    Upper,
    MeanOfLeftAndUpper,
}

impl RowFilter {
    const fn of(byte: u8) -> Self {
        match byte {
            1 => Self::LeftOrUpperByBase,
            2 => Self::Left,
            3 => Self::Upper,
            4 => Self::MeanOfLeftAndUpper,
            _ => Self::None,
        }
    }
}

/// A picture of Apple's `emjc` format, decoded: its width, its height and its pixels as red, green, blue and alpha,
/// row by row, not premultiplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmjcPicture {
    /// The width in pixels.
    pub width: u16,
    /// The height in pixels.
    pub height: u16,
    /// Four bytes a pixel: red, green, blue and alpha, the colours not multiplied by the alpha.
    pub rgba: Vec<u8>,
}

fn read_u16_le(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// Decodes a picture of Apple's `emjc` format, in which the iOS Apple Color Emoji keeps its glyphs: a 16-byte header,
/// then, compressed with LZFSE, the alpha of each pixel, a predictor for each row, three colour components for each
/// pixel and the starting offsets of some components. Gives `None` for data that is not such a picture.
///
/// The format is Apple's and undocumented; this follows the decoder of `PoomSmart/EmojiFonts`, after
/// `cc4966/emjc-decoder` (`docs/research/emoji.md`).
#[must_use]
pub fn decode_emjc(data: &[u8]) -> Option<EmjcPicture> {
    if data.get(..4)? != MAGIC {
        return None;
    }
    let width = read_u16_le(data, 8)?;
    let height = read_u16_le(data, 10)?;
    let appendix_length = usize::from(read_u16_le(data, 12)?);
    let pixels = usize::from(width) * usize::from(height);
    let mut decompressed = Vec::new();
    lzfse_rust::decode_bytes(data.get(HEADER_LENGTH..)?, &mut decompressed).ok()?;
    let rows = usize::from(height);
    if decompressed.len() != pixels + rows + 3 * pixels + appendix_length {
        return None;
    }
    let (alpha, rest) = decompressed.split_at(pixels);
    let (filters, rest) = rest.split_at(rows);
    let (encoded, appendix) = rest.split_at(3 * pixels);
    let mut components = starting_offsets(appendix, 3 * pixels);
    undo_prediction(&mut components, encoded, filters, usize::from(width));
    let mut rgba = Vec::with_capacity(4 * pixels);
    for (pixel, alpha) in components.as_chunks::<3>().0.iter().zip(alpha) {
        rgba.extend(colour_of(*pixel));
        rgba.push(*alpha);
    }
    Some(EmjcPicture {
        width,
        height,
        rgba,
    })
}

fn starting_offsets(appendix: &[u8], component_count: usize) -> Vec<i32> {
    let mut components = vec![0; component_count];
    let mut offset = 0;
    for byte in appendix {
        offset += usize::from(byte >> 2);
        if offset >= component_count {
            break;
        }
        components[offset] = 128 * i32::from(byte & 3);
        offset += 1;
    }
    components
}

const fn difference(encoded: u8, offset: i32) -> i32 {
    let magnitude = (encoded >> 1) as i32;
    if encoded & 1 == 1 {
        -magnitude - offset
    } else {
        magnitude + offset
    }
}

fn undo_prediction(components: &mut [i32], encoded: &[u8], filters: &[u8], width: usize) {
    for (y, filter) in filters.iter().enumerate() {
        let filter = RowFilter::of(*filter);
        for x in 0..width {
            let pixel = y * width + x;
            for channel in 0..3 {
                let at = pixel * 3 + channel;
                components[at] = difference(encoded[at], components[at]);
            }
            let left = (x > 0).then(|| pixel - 1);
            let upper = (y > 0).then(|| pixel - width);
            let prediction = predicted(components, filter, left, upper);
            for (channel, predicted) in prediction.into_iter().enumerate() {
                components[pixel * 3 + channel] += predicted;
            }
        }
    }
}

const fn components_of(components: &[i32], pixel: usize) -> [i32; 3] {
    [
        components[pixel * 3],
        components[pixel * 3 + 1],
        components[pixel * 3 + 2],
    ]
}

fn predicted(
    components: &[i32],
    filter: RowFilter,
    left: Option<usize>,
    upper: Option<usize>,
) -> [i32; 3] {
    let neighbour = |pixel: Option<usize>| pixel.map(|pixel| components_of(components, pixel));
    let (left_values, upper_values) = (neighbour(left), neighbour(upper));
    let either = left_values.or(upper_values).unwrap_or_default();
    match (filter, left_values, upper_values) {
        (RowFilter::None, ..) => [0; 3],
        (RowFilter::Left, left_values, _) => left_values.unwrap_or_default(),
        (RowFilter::Upper, _, upper_values) => upper_values.unwrap_or_default(),
        (RowFilter::LeftOrUpperByBase, Some(left_values), Some(upper_values)) => {
            let corner = components[(upper.unwrap_or_default() - 1) * 3];
            if (left_values[0] - corner).abs() < (upper_values[0] - corner).abs() {
                upper_values
            } else {
                left_values
            }
        }
        (RowFilter::MeanOfLeftAndUpper, Some(left_values), Some(upper_values)) => {
            [0, 1, 2].map(|channel| (left_values[channel] + upper_values[channel] + 1) / 2)
        }
        (RowFilter::LeftOrUpperByBase | RowFilter::MeanOfLeftAndUpper, ..) => either,
    }
}

fn colour_of([base, p, q]: [i32; 3]) -> [u8; 3] {
    let half_up = |value: i32| (value + 1) >> 1;
    let half = |value: i32| value >> 1;
    let red_green_blue = match (p < 0, q < 0) {
        (true, true) => [
            base + half(p) - half_up(q),
            base + half(q),
            base - half_up(p) - half_up(q),
        ],
        (true, false) => [
            base + half(p) - half(q),
            base + half_up(q),
            base - half_up(p) - half(q),
        ],
        (false, true) => [
            base + half_up(p) - half_up(q),
            base + half(q),
            base - half(p) - half_up(q),
        ],
        (false, false) => [
            base + half_up(p) - half(q),
            base + half_up(q),
            base - half(p) - half(q),
        ],
    };
    red_green_blue.map(|value| u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX))
}
