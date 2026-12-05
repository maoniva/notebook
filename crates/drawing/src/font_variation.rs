use crate::FontData;

/// Where one of a font's variation axes is set, in the axis's own units, such as a weight of 700.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VariationAxisValue {
    /// The axis's tag, such as `*b"wght"`.
    pub tag: [u8; 4],
    /// Where the axis is set.
    pub value: f32,
}

const F2DOT14_ONE: f32 = 16384.0;

impl FontData {
    /// Where each of the font's variation axes is set by `normalized_coords`, coordinates normalized as OpenType
    /// defines them in units of 1/16384, in the order of its `fvar` table.
    ///
    /// Each coordinate is mapped back through the axis's `avar` segment map, then out from the axis's default towards
    /// its least or most. An axis with no coordinate stays at its default, and a font without an `fvar` table has no
    /// axes.
    #[must_use]
    pub fn variation_axis_values(&self, normalized_coords: &[i16]) -> Vec<VariationAxisValue> {
        let Some(axes) = self.table(*b"fvar").and_then(variation_axes) else {
            return Vec::new();
        };
        let segment_maps = self.table(*b"avar").map(segment_maps).unwrap_or_default();
        axes.into_iter()
            .enumerate()
            .map(|(index, axis)| {
                let mapped = normalized_coords
                    .get(index)
                    .map_or(0.0, |coordinate| f32::from(*coordinate) / F2DOT14_ONE);
                let normalized = segment_maps
                    .get(index)
                    .map_or(mapped, |map| unmapped(map, mapped));
                VariationAxisValue {
                    tag: axis.tag,
                    value: axis.value_at(normalized),
                }
            })
            .collect()
    }
}

struct VariationAxis {
    tag: [u8; 4],
    least: f32,
    default: f32,
    most: f32,
}

impl VariationAxis {
    fn value_at(&self, normalized: f32) -> f32 {
        let reach = if normalized < 0.0 {
            self.default - self.least
        } else {
            self.most - self.default
        };
        normalized.mul_add(reach, self.default)
    }
}

fn variation_axes(fvar: &[u8]) -> Option<Vec<VariationAxis>> {
    let axes_start = usize::from(read_u16(fvar, 4)?);
    let axis_count = usize::from(read_u16(fvar, 8)?);
    let axis_size = usize::from(read_u16(fvar, 10)?);
    (0..axis_count)
        .map(|index| {
            let record = axes_start + index * axis_size;
            Some(VariationAxis {
                tag: fvar.get(record..record + 4)?.try_into().ok()?,
                least: read_fixed(fvar, record + 4)?,
                default: read_fixed(fvar, record + 8)?,
                most: read_fixed(fvar, record + 12)?,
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

fn read_fixed(bytes: &[u8], at: usize) -> Option<f32> {
    let whole = read_i16(bytes, at)?;
    let fraction = read_u16(bytes, at + 2)?;
    Some(f32::from(whole) + f32::from(fraction) / 65536.0)
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn read_i16(bytes: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}
