use drawing::FontData;

#[derive(Clone, Copy, Debug, PartialEq)]
struct VariationAxis {
    tag: [u8; 4],
    min: f32,
    default: f32,
    max: f32,
}

/// Where the font's variation axes are set, in the font's own units, for coordinates normalized as OpenType defines
/// them: each normalized coordinate taken back through the axis's `avar` mapping, then spread over the axis's range
/// from its `fvar` record. An axis with no coordinate stays at its default; a font with no `fvar` table has no axes.
pub fn design_position(font: &FontData, normalized_coords: &[i16]) -> Vec<([u8; 4], f32)> {
    let Some(axes) = font.table(*b"fvar").and_then(variation_axes) else {
        return Vec::new();
    };
    let avar_maps = font
        .table(*b"avar")
        .and_then(|avar| avar_segment_maps(avar, axes.len()));
    axes.iter()
        .enumerate()
        .map(|(index, axis)| {
            let normalized = normalized_coords.get(index).copied().unwrap_or(0);
            let before_avar = avar_maps
                .as_ref()
                .and_then(|maps| maps.get(index))
                .map_or(normalized, |map| unmapped(map, normalized));
            (axis.tag, design_value(axis, before_avar))
        })
        .collect()
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn read_i16(bytes: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn read_fixed(bytes: &[u8], at: usize) -> Option<f32> {
    let whole = read_i16(bytes, at)?;
    let fraction = read_u16(bytes, at + 2)?;
    Some(f32::from(whole) + f32::from(fraction) / 65536.0)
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
                min: read_fixed(fvar, record + 4)?,
                default: read_fixed(fvar, record + 8)?,
                max: read_fixed(fvar, record + 12)?,
            })
        })
        .collect()
}

fn avar_segment_maps(avar: &[u8], axis_count: usize) -> Option<Vec<Vec<(i16, i16)>>> {
    let mut at = 8;
    (0..axis_count)
        .map(|_| {
            let pair_count = usize::from(read_u16(avar, at)?);
            let pairs = (0..pair_count)
                .map(|pair| {
                    let pair_at = at + 2 + pair * 4;
                    Some((read_i16(avar, pair_at)?, read_i16(avar, pair_at + 2)?))
                })
                .collect();
            at += 2 + pair_count * 4;
            pairs
        })
        .collect()
}

fn unmapped(map: &[(i16, i16)], mapped: i16) -> i16 {
    let Some(after) = map.iter().position(|&(_, to)| to >= mapped) else {
        return map.last().map_or(mapped, |&(from, _)| from);
    };
    let (from_after, to_after) = map[after];
    if to_after == mapped || after == 0 {
        return from_after;
    }
    let (from_before, to_before) = map[after - 1];
    let mapped_span = i32::from(to_after) - i32::from(to_before);
    let from_span = i32::from(from_after) - i32::from(from_before);
    let along = (i32::from(mapped) - i32::from(to_before)) * from_span;
    let rounded_along = (2 * along + mapped_span) / (2 * mapped_span);
    i16::try_from(i32::from(from_before) + rounded_along).unwrap_or(from_after)
}

fn design_value(axis: &VariationAxis, normalized: i16) -> f32 {
    let normalized = f32::from(normalized) / 16384.0;
    let reach = if normalized < 0.0 {
        axis.default - axis.min
    } else {
        axis.max - axis.default
    };
    normalized.mul_add(reach, axis.default)
}
