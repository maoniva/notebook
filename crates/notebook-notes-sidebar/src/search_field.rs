use crate::theme::SEARCH_PICTURE_ROUND;
use interface_kit::{ControlId, Picture, PictureStep, TextFieldLook, TextFieldShape};

/// The search field's id.
pub const SEARCH_FIELD: ControlId = ControlId::new("search field", 0);

pub const MAGNIFYING_GLASS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(10.0, 4.0),
        PictureStep::CubicTo(
            10.0 + SEARCH_PICTURE_ROUND,
            4.0,
            16.0,
            10.0 - SEARCH_PICTURE_ROUND,
            16.0,
            10.0,
        ),
        PictureStep::CubicTo(
            16.0,
            10.0 + SEARCH_PICTURE_ROUND,
            10.0 + SEARCH_PICTURE_ROUND,
            16.0,
            10.0,
            16.0,
        ),
        PictureStep::CubicTo(
            10.0 - SEARCH_PICTURE_ROUND,
            16.0,
            4.0,
            10.0 + SEARCH_PICTURE_ROUND,
            4.0,
            10.0,
        ),
        PictureStep::CubicTo(
            4.0,
            10.0 - SEARCH_PICTURE_ROUND,
            10.0 - SEARCH_PICTURE_ROUND,
            4.0,
            10.0,
            4.0,
        ),
        PictureStep::MoveTo(14.5, 14.5),
        PictureStep::LineTo(20.0, 20.0),
    ],
};

/// How the search field looks: a capsule with a magnifying glass and the placeholder "Search", with a clear button
/// while it holds text.
#[must_use]
pub fn search_field_look() -> TextFieldLook {
    TextFieldLook {
        shape: TextFieldShape::Capsule,
        leading: Some(MAGNIFYING_GLASS),
        placeholder: SEARCH_LABEL.to_owned(),
    }
}

/// The search field's label.
pub const SEARCH_LABEL: &str = "Search";
