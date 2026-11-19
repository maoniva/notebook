use std::collections::HashMap;
use std::ops::Range;

use parley::fontique::{Blob, Collection, GenericFamily};
use skrifa::raw::TableProvider;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider, Tag};

#[derive(Clone, Debug, PartialEq)]
pub struct CoreTextRun {
    pub utf16: Range<usize>,
    pub postscript: String,
    pub path: Option<String>,
    pub width: f64,
    pub glyphs: usize,
    pub variations: Vec<Axis>,
}

impl CoreTextRun {
    pub fn spacing(&self, size: f64, track: f32) -> f32 {
        if self.postscript.contains("Emoji") && self.glyphs > 0 {
            return (self.width / self.glyphs as f64 - size) as f32;
        }
        match self.variations.iter().any(|(tag, _)| tag == b"opsz") {
            true => 0.0,
            false => track,
        }
    }
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    data.get(at..at + 2).map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4).map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub fn track_from(trak: &[u8], units_per_em: u16, size: f32) -> Option<f32> {
    let data = usize::from(read_u16(trak, 6)?);
    if data == 0 {
        return None;
    }
    let tracks = usize::from(read_u16(trak, data)?);
    let sizes = usize::from(read_u16(trak, data + 2)?);
    let size_table = read_u32(trak, data + 4)? as usize;
    let entry = (0..tracks).map(|index| data + 8 + 8 * index).find(|entry| read_u32(trak, *entry) == Some(0))?;
    let values = usize::from(read_u16(trak, entry + 6)?);
    let points: Vec<(f32, f32)> = (0..sizes)
        .filter_map(|index| {
            let at = read_u32(trak, size_table + 4 * index)? as i32 as f32 / 65536.0;
            let value = f32::from(read_u16(trak, values + 2 * index)? as i16);
            Some((at, value))
        })
        .collect();
    let units = match points.iter().position(|(at, _)| *at >= size) {
        Some(0) => points.first()?.1,
        Some(index) => {
            let ((low, low_value), (high, high_value)) = (points[index - 1], points[index]);
            low_value + (high_value - low_value) * (size - low) / (high - low)
        }
        None => points.last()?.1,
    };
    Some(units / f32::from(units_per_em) * size)
}

pub fn track(data: &[u8], index: u32, size: f32) -> f32 {
    let Ok(font) = FontRef::from_index(data, index) else {
        return 0.0;
    };
    let units_per_em = font.head().map(|head| head.units_per_em()).unwrap_or(1000);
    font.table_data(Tag::new(b"trak")).and_then(|trak| track_from(trak.as_bytes(), units_per_em, size)).unwrap_or(0.0)
}

pub type Axis = ([u8; 4], f32);

#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub utf16: Range<usize>,
    pub family: String,
    pub variations: Vec<Axis>,
    pub spacing: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FamilyRun {
    pub bytes: Range<usize>,
    pub family: String,
    pub variations: Vec<Axis>,
    pub spacing: f32,
}

impl FamilyRun {
    pub fn settings(&self, keep_weight: bool) -> String {
        let axes: Vec<String> = self
            .variations
            .iter()
            .filter(|(tag, _)| keep_weight || tag != b"wght")
            .map(|(tag, value)| format!("\"{}\" {value}", String::from_utf8_lossy(tag)))
            .collect();
        axes.join(", ")
    }
}

#[derive(Default)]
pub struct Cascade {
    families: HashMap<String, Option<(String, f32)>>,
    base: Option<String>,
}

pub fn needs_cascade(text: &str) -> bool {
    text.chars().any(|character| {
        let code = u32::from(character);
        code > 0x24F && !(0x2000..=0x206F).contains(&code) && !(0x2190..=0x21FF).contains(&code)
    })
}

pub fn byte_ranges(text: &str, runs: &[Named]) -> Vec<FamilyRun> {
    let mut starts = Vec::with_capacity(text.len() + 1);
    let mut unit = 0;
    for (byte, character) in text.char_indices() {
        starts.push((unit, byte));
        unit += character.len_utf16();
    }
    starts.push((unit, text.len()));
    let byte_at = |unit: usize| {
        let index = starts.partition_point(|(start, _)| *start < unit);
        starts.get(index).map_or(text.len(), |(_, byte)| *byte)
    };
    let mut merged: Vec<FamilyRun> = Vec::new();
    for run in runs {
        let bytes = byte_at(run.utf16.start)..byte_at(run.utf16.end);
        if bytes.is_empty() {
            continue;
        }
        match merged.last_mut() {
            Some(last) if last.family == run.family && last.variations == run.variations && last.spacing == run.spacing && last.bytes.end == bytes.start => {
                last.bytes.end = bytes.end
            }
            _ => merged.push(FamilyRun {
                bytes,
                family: run.family.clone(),
                variations: run.variations.clone(),
                spacing: run.spacing,
            }),
        }
    }
    merged
}

pub fn drawable(data: &[u8], index: u32) -> bool {
    let Ok(font) = FontRef::from_index(data, index) else {
        return false;
    };
    let has = |tag: &[u8; 4]| font.table_data(Tag::new(tag)).is_some();
    (has(b"glyf") || has(b"CFF ") || has(b"CFF2") || has(b"sbix") || has(&HIDDEN_OUTLINES) || has(&RENAMED_OUTLINES)) && font.head().is_ok()
}

pub fn postscript_name(data: &[u8], index: u32) -> Option<String> {
    let font = FontRef::from_index(data, index).ok()?;
    let name = font.localized_strings(StringId::POSTSCRIPT_NAME).english_or_first()?;
    Some(name.chars().collect())
}

impl Cascade {
    pub fn new(base: Option<String>) -> Self {
        Self {
            families: HashMap::new(),
            base,
        }
    }

    pub fn families(&mut self, text: &str, collection: &mut Collection) -> Vec<FamilyRun> {
        if !needs_cascade(text) {
            return Vec::new();
        }
        let runs = core_text_runs(text);
        let mut named = Vec::new();
        for run in runs {
            if Some(&run.postscript) == self.base.as_ref() {
                continue;
            }
            if let Some((family, track)) = self.family_for(&run, collection) {
                named.push(Named {
                    spacing: run.spacing(CORE_TEXT_SIZE, track),
                    utf16: run.utf16,
                    family,
                    variations: run.variations,
                });
            }
        }
        byte_ranges(text, &named)
    }

    fn family_for(&mut self, run: &CoreTextRun, collection: &mut Collection) -> Option<(String, f32)> {
        if let Some(known) = self.families.get(&run.postscript) {
            return known.clone();
        }
        let family = run.path.as_deref().and_then(|path| register(path, &run.postscript, collection));
        self.families.insert(run.postscript.clone(), family.clone());
        family
    }
}

pub const HIDDEN_OUTLINES: [u8; 4] = *b"hvgl";
pub const RENAMED_OUTLINES: [u8; 4] = *b"hvgm";

fn face_offsets(data: &[u8]) -> Vec<usize> {
    let read = |at: usize| data.get(at..at + 4).map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize);
    if data.get(0..4) != Some(b"ttcf") {
        return vec![0];
    }
    let count = read(8).unwrap_or(0);
    (0..count).filter_map(|face| read(12 + 4 * face)).collect()
}

pub fn rename_hidden_outlines(data: &mut [u8]) -> bool {
    let mut renamed = false;
    for face in face_offsets(data) {
        let Some(count) = data.get(face + 4..face + 6).map(|bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]]))) else {
            continue;
        };
        for entry in 0..count {
            let tag = face + 12 + 16 * entry;
            if data.get(tag..tag + 4) == Some(&HIDDEN_OUTLINES[..]) {
                data[tag..tag + 4].copy_from_slice(&RENAMED_OUTLINES);
                renamed = true;
            }
        }
    }
    renamed
}

pub fn mapped(path: &str) -> Option<Blob<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut map = unsafe { memmap2::MmapOptions::new().map_copy(&file) }.ok()?;
    rename_hidden_outlines(&mut map);
    Some(Blob::new(std::sync::Arc::new(map)))
}

pub fn register_system_ui(path: &str, collection: &mut Collection) -> Option<String> {
    let blob = mapped(path)?;
    let registered = collection.register_fonts(blob, None);
    let (id, _) = registered.first()?;
    let id = *id;
    collection.set_generic_families(GenericFamily::SystemUi, std::iter::once(id));
    collection.family_name(id).map(str::to_owned)
}

fn register(path: &str, postscript: &str, collection: &mut Collection) -> Option<(String, f32)> {
    let blob = mapped(path)?;
    let registered = collection.register_fonts(blob.clone(), None);
    let stem = postscript.rsplit_once('-').map_or(postscript, |(stem, _)| stem);
    let matches = |exact: bool| {
        registered.iter().find_map(|(id, fonts)| {
            fonts
                .iter()
                .find(|font| {
                    let name = postscript_name(blob.as_ref(), font.index()).unwrap_or_default();
                    match exact {
                        true => name == postscript,
                        false => name.rsplit_once('-').map_or(name.as_str(), |(stem, _)| stem) == stem,
                    }
                })
                .map(|font| (*id, font.index()))
        })
    };
    let (id, info) = matches(true).or_else(|| matches(false))?;
    if !drawable(blob.as_ref(), info) {
        return None;
    }
    let track = track(blob.as_ref(), info, CORE_TEXT_SIZE as f32);
    collection.family_name(id).map(|name| (name.to_owned(), track))
}

pub const CORE_TEXT_SIZE: f64 = 17.0;

#[cfg(target_vendor = "apple")]
pub fn base_postscript() -> Option<String> {
    crate::cascade_apple::base_postscript()
}

#[cfg(not(target_vendor = "apple"))]
pub fn base_postscript() -> Option<String> {
    None
}

#[cfg(target_vendor = "apple")]
pub fn base_path() -> Option<String> {
    crate::cascade_apple::base_path()
}

#[cfg(not(target_vendor = "apple"))]
pub fn base_path() -> Option<String> {
    None
}

#[cfg(target_vendor = "apple")]
pub fn core_text_runs(text: &str) -> Vec<CoreTextRun> {
    crate::cascade_apple::runs(text)
}

#[cfg(not(target_vendor = "apple"))]
pub fn core_text_runs(_: &str) -> Vec<CoreTextRun> {
    Vec::new()
}

#[cfg(test)]
mod tests;
