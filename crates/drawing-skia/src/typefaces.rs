use drawing::FontData;
use skia_safe::font_arguments::VariationPosition;
use skia_safe::font_arguments::variation_position::Coordinate;
use skia_safe::{Data, FontArguments, FontMgr, FourByteTag, Typeface};

/// The typefaces made for the glyph runs drawn so far, kept between frames: one for each font file, and one for
/// each place its variation axes were set at.
///
/// A font mapped from a file is opened from its file, which Skia maps into memory, and every other one from a copy
/// of its bytes.
pub struct Typefaces {
    font_manager: FontMgr,
    fonts: Vec<(FontData, Option<Typeface>)>,
    variations: Vec<(FontData, Vec<i16>, Option<Typeface>)>,
}

impl Default for Typefaces {
    fn default() -> Self {
        Self {
            font_manager: FontMgr::custom_empty().unwrap_or_default(),
            fonts: Vec::new(),
            variations: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Typefaces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Typefaces")
            .field("font_count", &self.fonts.len())
            .field("variation_count", &self.variations.len())
            .finish_non_exhaustive()
    }
}

impl Typefaces {
    /// Typefaces made by the platform's own font machinery, such as Core Text on Apple's platforms, in place of
    /// `FreeType`'s.
    #[cfg(feature = "metal-device")]
    pub fn of_the_platform() -> Self {
        Self {
            font_manager: FontMgr::new(),
            ..Self::default()
        }
    }

    /// The typeface of `font` with its variation axes set at `normalized_coords`, or `None` when Skia cannot read
    /// the font.
    pub fn typeface(&mut self, font: &FontData, normalized_coords: &[i16]) -> Option<Typeface> {
        if normalized_coords.is_empty() {
            return self.font_typeface(font);
        }
        if let Some((_, _, typeface)) = self
            .variations
            .iter()
            .find(|(known, coords, _)| known == font && coords == normalized_coords)
        {
            return typeface.clone();
        }
        let typeface = self
            .font_typeface(font)
            .and_then(|typeface| varied(&typeface, font, normalized_coords));
        self.variations
            .push((font.clone(), normalized_coords.to_vec(), typeface.clone()));
        typeface
    }

    fn font_typeface(&mut self, font: &FontData) -> Option<Typeface> {
        if let Some((_, typeface)) = self.fonts.iter().find(|(known, _)| known == font) {
            return typeface.clone();
        }
        let data = font
            .file()
            .and_then(Data::from_filename)
            .unwrap_or_else(|| Data::new_copy(font.bytes()));
        let typeface = self.font_manager.new_from_data(data, font.index());
        self.fonts.push((font.clone(), typeface.clone()));
        typeface
    }
}

fn varied(typeface: &Typeface, font: &FontData, normalized_coords: &[i16]) -> Option<Typeface> {
    let coordinates: Vec<Coordinate> = font
        .variation_axis_values(normalized_coords)
        .into_iter()
        .map(|axis| Coordinate {
            axis: FourByteTag::from(u32::from_be_bytes(axis.tag)),
            value: axis.value,
        })
        .collect();
    typeface.clone_with_arguments(&FontArguments::new().set_variation_design_position(
        VariationPosition {
            coordinates: &coordinates,
        },
    ))
}
