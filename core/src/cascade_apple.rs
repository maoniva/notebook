use objc2_core_foundation::{CFArray, CFAttributedString, CFNumber, CFRange, CFDictionary, CFRetained, CFString, CFType, CFURL, CFURLPathStyle};
use objc2_core_text::{CTFont, CTFontUIFontType, CTLine, CTRun, kCTFontAttributeName, kCTFontURLAttribute};

use crate::cascade::{Axis, CoreTextRun};

thread_local! {
    static RUN_FONTS: std::cell::RefCell<std::collections::HashMap<String, CFRetained<CTFont>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn font_named(postscript: &str, size: f64) -> CFRetained<CTFont> {
    let stem = |name: &str| name.rsplit_once('-').map_or(name, |(stem, _)| stem).to_owned();
    let known = RUN_FONTS.with(|fonts| {
        let fonts = fonts.borrow();
        fonts.get(postscript).cloned().or_else(|| fonts.iter().find(|(name, _)| stem(name) == stem(postscript)).map(|(_, font)| font.clone()))
    });
    match known {
        Some(font) => unsafe { font.copy_with_attributes(size, std::ptr::null(), None) },
        None => {
            let name = if postscript.contains("Emoji") { "AppleColorEmoji" } else { postscript };
            unsafe { CTFont::with_name(&CFString::from_str(name), size, std::ptr::null()) }
        }
    }
}

pub const SIZE: f64 = crate::cascade::CORE_TEXT_SIZE;

fn system_font() -> Option<CFRetained<CTFont>> {
    unsafe { CTFont::new_ui_font_for_language(CTFontUIFontType::System, SIZE, None) }
}

pub fn base_postscript() -> Option<String> {
    system_font().map(|font| unsafe { font.post_script_name() }.to_string())
}

pub fn base_path() -> Option<String> {
    system_font().and_then(|font| path_of(&font))
}

fn path_of(font: &CTFont) -> Option<String> {
    let url = unsafe { font.attribute(kCTFontURLAttribute) }?;
    let url = url.downcast::<CFURL>().ok()?;
    url.file_system_path(CFURLPathStyle::CFURLPOSIXPathStyle).map(|path| path.to_string())
}

pub fn runs(text: &str) -> Vec<CoreTextRun> {
    let Some(font) = system_font() else {
        return Vec::new();
    };
    let key: &CFString = unsafe { kCTFontAttributeName };
    let value: &CFType = font.as_ref();
    let attributes = CFDictionary::<CFString, CFType>::from_slices(&[key], &[value]);
    let string = CFString::from_str(text);
    let Some(attributed) = (unsafe { CFAttributedString::new(None, Some(&string), Some(attributes.as_opaque())) }) else {
        return Vec::new();
    };
    let line = unsafe { CTLine::with_attributed_string(&attributed) };
    let glyph_runs = unsafe { CFRetained::cast_unchecked::<CFArray<CTRun>>(line.glyph_runs()) };
    let mut found = Vec::new();
    for index in 0..glyph_runs.len() {
        let Some(run) = glyph_runs.get(index) else {
            continue;
        };
        let range = unsafe { run.string_range() };
        let attributes = unsafe { run.attributes() };
        let attributes = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(attributes) };
        let Some(run_font) = attributes.get(key).and_then(|font| font.downcast::<CTFont>().ok()) else {
            continue;
        };
        let start = range.location as usize;
        let postscript = unsafe { run_font.post_script_name() }.to_string();
        RUN_FONTS.with(|fonts| {
            fonts.borrow_mut().entry(postscript).or_insert_with(|| run_font.clone());
        });
        found.push(CoreTextRun {
            utf16: start..start + range.length as usize,
            postscript: unsafe { run_font.post_script_name() }.to_string(),
            path: path_of(&run_font),
            variations: variations(&run_font),
            glyphs: unsafe { run.glyph_count() } as usize,
            width: unsafe { run.typographic_bounds(CFRange { location: 0, length: 0 }, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) },
        });
    }
    found.sort_by_key(|run| run.utf16.start);
    found
}

fn variations(font: &CTFont) -> Vec<Axis> {
    let Some(dictionary) = (unsafe { font.variation() }) else {
        return Vec::new();
    };
    let dictionary = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFNumber, CFNumber>>(dictionary) };
    let (keys, values) = dictionary.to_vecs();
    let mut axes: Vec<Axis> = keys
        .iter()
        .zip(values.iter())
        .filter_map(|(key, value)| {
            let tag = u32::try_from(key.as_i64()?).ok()?.to_be_bytes();
            Some((tag, value.as_f64()? as f32))
        })
        .collect();
    axes.sort_by_key(|(tag, _)| *tag);
    axes
}
