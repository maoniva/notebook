use drawing::FontData;

/// The parts of a font's tables that say where its glyphs put ink and what the font is called.
pub struct FontTables<'f> {
    font: &'f FontData,
}

/// A glyph's box in font units, measured up from its baseline and right from its origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

const DEFAULT_UNITS_PER_EM: u16 = 1000;
const F2DOT14_ONE: f32 = 16384.0;
const FULL_NAME_ID: u16 = 4;

impl<'f> FontTables<'f> {
    pub const fn of(font: &'f FontData) -> Self {
        Self { font }
    }

    pub fn units_per_em(&self) -> f32 {
        f32::from(
            self.font
                .table(*b"head")
                .and_then(|head| read_u16(head, 18))
                .filter(|units| *units > 0)
                .unwrap_or(DEFAULT_UNITS_PER_EM),
        )
    }

    /// The box of the ink of glyph `id` from its outline in the `glyf` table, at the font's default instance; or for
    /// a font without outlines there, such as a bitmap emoji font, its advance across and its ascender and descender
    /// up and down; or `None` for a glyph that draws nothing.
    pub fn glyph_box(&self, id: u32) -> Option<GlyphBox> {
        match self.font.table(*b"glyf") {
            Some(glyf) => self.outline_box(glyf, usize::try_from(id).ok()?),
            None => self.em_box(usize::try_from(id).ok()?),
        }
    }

    fn outline_box(&self, glyf: &[u8], id: usize) -> Option<GlyphBox> {
        let loca = self.font.table(*b"loca")?;
        let long_offsets = self
            .font
            .table(*b"head")
            .and_then(|head| read_i16(head, 50))
            .is_some_and(|format| format == 1);
        let offset_at = |index: usize| {
            if long_offsets {
                read_u32(loca, index * 4).and_then(|offset| usize::try_from(offset).ok())
            } else {
                read_u16(loca, index * 2).map(|half| usize::from(half) * 2)
            }
        };
        let (start, end) = (offset_at(id)?, offset_at(id + 1)?);
        if end <= start {
            return None;
        }
        let corner = |at: usize| read_i16(glyf, start + at).map(f32::from);
        Some(GlyphBox {
            left: corner(2)?,
            bottom: corner(4)?,
            right: corner(6)?,
            top: corner(8)?,
        })
    }

    fn em_box(&self, id: usize) -> Option<GlyphBox> {
        let hhea = self.font.table(*b"hhea")?;
        let hmtx = self.font.table(*b"hmtx")?;
        let metrics_count = usize::from(read_u16(hhea, 34)?);
        let advance = read_u16(hmtx, id.min(metrics_count.checked_sub(1)?) * 4)?;
        Some(GlyphBox {
            left: 0.0,
            top: f32::from(read_i16(hhea, 4)?),
            right: f32::from(advance),
            bottom: f32::from(read_i16(hhea, 6)?),
        })
    }

    /// The font's full name from its `name` table, or `unnamed font` when it gives none.
    pub fn full_name(&self) -> String {
        self.font
            .table(*b"name")
            .and_then(full_name_in)
            .unwrap_or_else(|| "unnamed font".to_owned())
    }

    /// Each variation axis `normalized_coords` sets, by tag, at its value in the axis's own units to a tenth: the
    /// coordinate mapped back through the `avar` table, then out from the axis's default towards its least or most.
    /// The coordinates' steps of 1/16384 make a value such as 700.02 for 700, which the tenth rounds away.
    pub fn axes_at(&self, normalized_coords: &[i16]) -> Vec<(String, f32)> {
        let Some(axes) = self.font.table(*b"fvar").and_then(variation_axes) else {
            return Vec::new();
        };
        let segment_maps = self
            .font
            .table(*b"avar")
            .map(segment_maps)
            .unwrap_or_default();
        axes.into_iter()
            .zip(normalized_coords)
            .enumerate()
            .map(|(index, (axis, coordinate))| {
                let mapped = f32::from(*coordinate) / F2DOT14_ONE;
                let normalized = segment_maps
                    .get(index)
                    .map_or(mapped, |map| unmapped(map, mapped));
                let value = (axis.value_at(normalized) * 10.0).round() / 10.0;
                (axis.tag, value)
            })
            .collect()
    }
}

struct VariationAxis {
    tag: String,
    least: f32,
    default: f32,
    most: f32,
}

impl VariationAxis {
    fn value_at(&self, normalized: f32) -> f32 {
        if normalized < 0.0 {
            normalized.mul_add(self.default - self.least, self.default)
        } else {
            normalized.mul_add(self.most - self.default, self.default)
        }
    }
}

fn variation_axes(fvar: &[u8]) -> Option<Vec<VariationAxis>> {
    let axes_start = usize::from(read_u16(fvar, 4)?);
    let axis_count = usize::from(read_u16(fvar, 8)?);
    let axis_size = usize::from(read_u16(fvar, 10)?);
    (0..axis_count)
        .map(|index| {
            let record = axes_start + index * axis_size;
            let fixed = |at: usize| read_i32(fvar, record + at).map(fixed_value);
            Some(VariationAxis {
                tag: String::from_utf8_lossy(fvar.get(record..record + 4)?).into_owned(),
                least: fixed(4)?,
                default: fixed(8)?,
                most: fixed(12)?,
            })
        })
        .collect()
}

fn segment_maps(avar: &[u8]) -> Vec<Vec<(f32, f32)>> {
    let axis_count = read_u16(avar, 6).map_or(0, usize::from);
    let mut at = 8;
    let mut maps = Vec::new();
    for _ in 0..axis_count {
        let Some(pair_count) = read_u16(avar, at).map(usize::from) else {
            break;
        };
        let pairs = (0..pair_count)
            .filter_map(|pair| {
                let from = read_i16(avar, at + 2 + pair * 4)?;
                let to = read_i16(avar, at + 4 + pair * 4)?;
                Some((f32::from(from) / F2DOT14_ONE, f32::from(to) / F2DOT14_ONE))
            })
            .collect();
        maps.push(pairs);
        at += 2 + pair_count * 4;
    }
    maps
}

fn unmapped(map: &[(f32, f32)], mapped: f32) -> f32 {
    map.windows(2)
        .find_map(|pair| {
            let [(from_low, to_low), (from_high, to_high)] = [pair[0], pair[1]];
            if mapped < to_low || mapped > to_high {
                return None;
            }
            if (to_high - to_low).abs() < f32::EPSILON {
                return Some(from_low);
            }
            Some((mapped - to_low).mul_add((from_high - from_low) / (to_high - to_low), from_low))
        })
        .unwrap_or(mapped)
}

fn full_name_in(name: &[u8]) -> Option<String> {
    let count = usize::from(read_u16(name, 2)?);
    let strings_start = usize::from(read_u16(name, 4)?);
    let mut found = None;
    for record in (0..count).map(|index| 6 + index * 12) {
        let platform = read_u16(name, record)?;
        if read_u16(name, record + 6)? != FULL_NAME_ID {
            continue;
        }
        let length = usize::from(read_u16(name, record + 8)?);
        let start = strings_start + usize::from(read_u16(name, record + 10)?);
        let bytes = name.get(start..start + length)?;
        match platform {
            0 | 3 => {
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes(*pair))
                    .collect();
                return String::from_utf16(&units).ok();
            }
            _ => found = found.or_else(|| Some(String::from_utf8_lossy(bytes).into_owned())),
        }
    }
    found
}

impl FontTables<'_> {
    /// The character the font's `cmap` table maps to glyph `id`, the lowest where several map to it, or `None` when
    /// none does. It reads a format 12 subtable for Unicode where the font has one, and a format 4 one otherwise.
    pub fn character_of(&self, id: u32) -> Option<char> {
        let cmap = self.font.table(*b"cmap")?;
        let subtable_count = usize::from(read_u16(cmap, 2)?);
        let subtables: Vec<&[u8]> = (0..subtable_count)
            .filter_map(|index| {
                let offset = usize::try_from(read_u32(cmap, 4 + 8 * index + 4)?).ok()?;
                cmap.get(offset..)
            })
            .collect();
        let of_format = |format: u16| {
            subtables
                .iter()
                .find(|subtable| read_u16(subtable, 0) == Some(format))
        };
        if let Some(subtable) = of_format(12) {
            return character_in_segmented_coverage(subtable, id);
        }
        of_format(4).and_then(|subtable| character_in_segment_mapping(subtable, id))
    }
}

fn character_in_segmented_coverage(subtable: &[u8], id: u32) -> Option<char> {
    let group_count = usize::try_from(read_u32(subtable, 12)?).ok()?;
    (0..group_count)
        .filter_map(|group| {
            let at = 16 + 12 * group;
            let first_character = read_u32(subtable, at)?;
            let last_character = read_u32(subtable, at + 4)?;
            let first_glyph = read_u32(subtable, at + 8)?;
            let steps = id.checked_sub(first_glyph)?;
            let character = first_character.checked_add(steps)?;
            (character <= last_character).then_some(character)
        })
        .min()
        .and_then(char::from_u32)
}

fn character_in_segment_mapping(subtable: &[u8], id: u32) -> Option<char> {
    let segment_count = usize::from(read_u16(subtable, 6)? / 2);
    let ends_at = 14;
    let starts_at = ends_at + 2 * segment_count + 2;
    let deltas_at = starts_at + 2 * segment_count;
    let id_range_offsets_at = deltas_at + 2 * segment_count;
    (0..segment_count)
        .filter_map(|segment| {
            let last = read_u16(subtable, ends_at + 2 * segment)?;
            let first = read_u16(subtable, starts_at + 2 * segment)?;
            let delta = read_u16(subtable, deltas_at + 2 * segment)?;
            let segment_range_offset_at = id_range_offsets_at + 2 * segment;
            let range_offset = usize::from(read_u16(subtable, segment_range_offset_at)?);
            (first..=last).find(|&character| {
                let glyph = if range_offset == 0 {
                    Some(character.wrapping_add(delta))
                } else {
                    let place =
                        segment_range_offset_at + range_offset + 2 * usize::from(character - first);
                    read_u16(subtable, place)
                        .filter(|glyph| *glyph != 0)
                        .map(|glyph| glyph.wrapping_add(delta))
                };
                glyph.map(u32::from) == Some(id)
            })
        })
        .min()
        .and_then(|character| char::from_u32(u32::from(character)))
}

fn fixed_value(fixed: i32) -> f32 {
    let [whole_high, whole_low, fraction_high, fraction_low] = fixed.to_be_bytes();
    let whole = i16::from_be_bytes([whole_high, whole_low]);
    let fraction = u16::from_be_bytes([fraction_high, fraction_low]);
    f32::from(whole) + f32::from(fraction) / 65536.0
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at + 2)
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
}

fn read_i16(bytes: &[u8], at: usize) -> Option<i16> {
    bytes
        .get(at..at + 2)
        .map(|pair| i16::from_be_bytes([pair[0], pair[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .map(|quad| u32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]]))
}

fn read_i32(bytes: &[u8], at: usize) -> Option<i32> {
    bytes
        .get(at..at + 4)
        .map(|quad| i32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]]))
}
