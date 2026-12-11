use crate::theme::{
    SEARCH_FIELD_ROOM_ABOVE, SEARCH_FIELD_ROOM_BELOW, SEARCH_FIELD_ROUND, SEARCH_FIELD_SIDE_ROOM,
};
use geometry::{Point, Rect, Size};
use interface_kit::{ControlId, Picture, PictureStep, TextFieldLook, TextFieldShape, Theme};

/// The search field's id.
pub const SEARCH_FIELD: ControlId = ControlId::new("search field", 0);

const MAGNIFYING_GLASS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(10.0, 4.0),
        PictureStep::CubicTo(
            10.0 + SEARCH_FIELD_ROUND,
            4.0,
            16.0,
            10.0 - SEARCH_FIELD_ROUND,
            16.0,
            10.0,
        ),
        PictureStep::CubicTo(
            16.0,
            10.0 + SEARCH_FIELD_ROUND,
            10.0 + SEARCH_FIELD_ROUND,
            16.0,
            10.0,
            16.0,
        ),
        PictureStep::CubicTo(
            10.0 - SEARCH_FIELD_ROUND,
            16.0,
            4.0,
            10.0 + SEARCH_FIELD_ROUND,
            4.0,
            10.0,
        ),
        PictureStep::CubicTo(
            4.0,
            10.0 - SEARCH_FIELD_ROUND,
            10.0 - SEARCH_FIELD_ROUND,
            4.0,
            10.0,
            4.0,
        ),
        PictureStep::MoveTo(14.5, 14.5),
        PictureStep::LineTo(20.0, 20.0),
    ],
};

/// The room the search field keeps at the top of the notes sidebar, below its header, in `theme`.
#[must_use]
pub fn search_band(theme: &Theme) -> f32 {
    SEARCH_FIELD_ROOM_ABOVE + f32::from(theme.sizes.text_field_height) + SEARCH_FIELD_ROOM_BELOW
}

/// Where the search field lies: its rectangle, and what shows of the notes sidebar, which clips it, both in the app
/// area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchFieldPlace {
    /// The field's rectangle.
    pub field: Rect,
    /// What shows of the notes sidebar.
    pub shown: Rect,
}

impl SearchFieldPlace {
    /// Below the header, from `top`, across `content`, the notes sidebar's content at its whole width, as tall as a
    /// text field of `theme`, showing within `shown`.
    #[must_use]
    pub fn below_header(content: Rect, top: f32, shown: Rect, theme: &Theme) -> Self {
        Self {
            field: Rect::new(
                Point::new(
                    content.origin.x + SEARCH_FIELD_SIDE_ROOM,
                    top + SEARCH_FIELD_ROOM_ABOVE,
                ),
                Size::new(
                    SEARCH_FIELD_SIDE_ROOM
                        .mul_add(-2.0, content.size.width)
                        .max(0.0),
                    f32::from(theme.sizes.text_field_height),
                ),
            ),
            shown,
        }
    }

    /// The field's rectangle from the corner of what shows of the sidebar.
    #[must_use]
    pub fn field_within_shown(&self) -> Rect {
        Rect::new(
            Point::new(
                self.field.origin.x - self.shown.origin.x,
                self.field.origin.y - self.shown.origin.y,
            ),
            self.field.size,
        )
    }
}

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
