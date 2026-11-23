use std::sync::Arc;

use drawing::FontData;
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{PixelMetadata, Pixmap};

use crate::emjc::decode_emjc;

const LINKS_FOLLOWED: usize = 4;

#[derive(Clone, Debug)]
pub struct GlyphPicture {
    pub pixmap: Arc<Pixmap>,
    pub strike_pixels_per_em: f32,
    pub origin_offset_x: f32,
    pub origin_offset_y: f32,
    pub mirrored: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StrikeGlyph {
    pub strike_start: usize,
    pub glyph_id: u16,
}

fn read_u16(table: &[u8], at: usize) -> Option<u16> {
    let bytes = table.get(at..at + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_i16(table: &[u8], at: usize) -> Option<i16> {
    let bytes = table.get(at..at + 2)?;
    Some(i16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_offset(table: &[u8], at: usize) -> Option<usize> {
    let bytes = table.get(at..at + 4)?;
    usize::try_from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
}

pub fn has_sbix(font: &FontData) -> bool {
    font.table(*b"sbix").is_some()
}

pub fn strike_for(font: &FontData, glyph_id: u32, pixels_per_em: f32) -> Option<StrikeGlyph> {
    let sbix = font.table(*b"sbix")?;
    let strike_count = read_offset(sbix, 4)?;
    let strikes = (0..strike_count)
        .filter_map(|index| {
            let start = read_offset(sbix, 8 + 4 * index)?;
            Some((read_u16(sbix, start)?, start))
        })
        .collect::<Vec<_>>();
    let large_enough = strikes
        .iter()
        .filter(|(ppem, _)| f32::from(*ppem) >= pixels_per_em)
        .min_by_key(|(ppem, _)| *ppem);
    let largest = strikes.iter().max_by_key(|(ppem, _)| *ppem);
    let (_, strike_start) = large_enough.or(largest)?;
    Some(StrikeGlyph {
        strike_start: *strike_start,
        glyph_id: u16::try_from(glyph_id).ok()?,
    })
}

fn strikes_nearest_first(sbix: &[u8], first: usize) -> Vec<usize> {
    let strike_count = read_offset(sbix, 4).unwrap_or(0);
    let mut strikes = (0..strike_count)
        .filter_map(|index| {
            let start = read_offset(sbix, 8 + 4 * index)?;
            Some((read_u16(sbix, start)?, start))
        })
        .collect::<Vec<_>>();
    let first_pixels_per_em = read_u16(sbix, first).unwrap_or(0);
    strikes.sort_by_key(|&(ppem, _)| {
        if ppem >= first_pixels_per_em {
            (0, ppem)
        } else {
            (1, u16::MAX - ppem)
        }
    });
    strikes.into_iter().map(|(_, start)| start).collect()
}

pub fn glyph_picture(font: &FontData, glyph: StrikeGlyph) -> Option<GlyphPicture> {
    let sbix = font.table(*b"sbix")?;
    strikes_nearest_first(sbix, glyph.strike_start)
        .into_iter()
        .find_map(|strike| picture_in_strike(font, sbix, strike, glyph.glyph_id))
}

fn picture_in_strike(
    font: &FontData,
    sbix: &[u8],
    strike: usize,
    glyph_id: u16,
) -> Option<GlyphPicture> {
    let glyph_count = usize::from(read_u16(font.table(*b"maxp")?, 4)?);
    let strike_pixels_per_em = f32::from(read_u16(sbix, strike)?);
    let mut glyph_id = usize::from(glyph_id);
    let mut mirrored = false;
    for _ in 0..LINKS_FOLLOWED {
        if glyph_id >= glyph_count {
            return None;
        }
        let start = strike + read_offset(sbix, strike + 4 + 4 * glyph_id)?;
        let end = strike + read_offset(sbix, strike + 8 + 4 * glyph_id)?;
        let record = sbix.get(start..end)?;
        let graphic_type = record.get(4..8)?;
        let data = record.get(8..)?;
        let pixmap = match graphic_type {
            b"dupe" | b"flip" => {
                mirrored ^= graphic_type == b"flip";
                glyph_id = usize::from(read_u16(data, 0)?);
                continue;
            }
            b"png " => Pixmap::from_png(std::io::Cursor::new(data)).ok()?,
            b"emjc" => {
                let picture = decode_emjc(data)?;
                Pixmap::from_parts(
                    picture.rgba,
                    picture.width,
                    picture.height,
                    PixelMetadata {
                        may_have_transparency: true,
                        alpha_type: ImageAlphaType::Alpha,
                    },
                )
            }
            _ => return None,
        };
        return Some(GlyphPicture {
            pixmap: Arc::new(pixmap),
            strike_pixels_per_em,
            origin_offset_x: f32::from(read_i16(record, 0)?),
            origin_offset_y: f32::from(read_i16(record, 2)?),
            mirrored,
        });
    }
    None
}
