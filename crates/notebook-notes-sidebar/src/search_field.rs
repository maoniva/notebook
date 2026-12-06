use crate::theme::{
    SEARCH_FIELD_ROOM_ABOVE, SEARCH_FIELD_ROOM_BELOW, SEARCH_FIELD_ROUND, SEARCH_FIELD_SIDE_ROOM,
};
use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostEvent, TextInputDocument};
use interface_kit::{
    ControlDescriptions, ControlId, FieldHost, Picture, PictureStep, TextField, TextFieldLook,
    TextFieldResponse, TextFieldShape, Theme,
};
use text_layout::Fonts;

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

/// The capsule at the top of the notes sidebar that the note list is searched from, with a magnifying glass, the
/// placeholder "Search" and a clear button while it holds text.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchField {
    field: TextField,
    theme: Theme,
    visible: Option<Rect>,
}

impl SearchField {
    /// An empty search field in `theme`, placed nowhere.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        Self {
            field: TextField::new(
                SEARCH_FIELD,
                "Search",
                TextFieldLook {
                    shape: TextFieldShape::Capsule,
                    leading: Some(MAGNIFYING_GLASS),
                    placeholder: "Search".to_owned(),
                },
                theme,
            ),
            theme,
            visible: None,
        }
    }

    /// Puts it below the header at the top of `content`, the notes sidebar's content at its whole width, showing
    /// within `shown`, and lays out its text.
    pub fn place(&mut self, (content, top): (Rect, f32), shown: Rect, fonts: &mut Fonts) {
        self.visible = Some(shown);
        let field_height = self.field_height();
        self.field.place(Rect::new(
            Point::new(
                content.origin.x + SEARCH_FIELD_SIDE_ROOM,
                top + SEARCH_FIELD_ROOM_ABOVE,
            ),
            Size::new(
                SEARCH_FIELD_SIDE_ROOM
                    .mul_add(-2.0, content.size.width)
                    .max(0.0),
                field_height,
            ),
        ));
        self.field.lay_out(fonts);
    }

    /// Puts it at `rect`, as the foot of a phone's notes sidebar places it, showing within `shown`, and lays out its
    /// text.
    pub fn place_at(&mut self, rect: Rect, shown: Rect, fonts: &mut Fonts) {
        self.visible = Some(shown);
        self.field.place(rect);
        self.field.lay_out(fonts);
    }

    fn field_height(&self) -> f32 {
        f32::from(self.theme.sizes.text_field_height)
    }

    /// It stops showing and taking input, as the sidebar closes. It keeps its text.
    pub const fn hide(&mut self) {
        self.visible = None;
    }

    /// Whether it shows.
    #[must_use]
    pub const fn shows(&self) -> bool {
        self.visible.is_some()
    }

    /// What it types, for starting the platform's text input.
    #[must_use]
    pub const fn content_type(&self) -> host_contract::InputContentType {
        self.field.content_type()
    }

    /// What it holds.
    #[must_use]
    pub fn text(&self) -> &str {
        self.field.text()
    }

    /// Empties it, as making a note does.
    pub fn clear(&mut self) {
        self.field.set_text("", false);
    }

    /// Whether it has the keyboard's focus, so that it draws its caret and takes keys.
    pub const fn set_focused(&mut self, focused: bool) {
        self.field.set_focused(focused);
    }

    /// Takes a press on it, a key while it has the focus, and the platform's text commands.
    pub fn handle_event(&mut self, event: &HostEvent, host: FieldHost) -> TextFieldResponse {
        if self.visible.is_none() {
            return TextFieldResponse::default();
        }
        self.field.handle_event(event, host)
    }

    /// Puts `text` in place of the selection, for a paste it asked for.
    pub fn paste(&mut self, text: &str) -> TextFieldResponse {
        self.field.paste(text)
    }

    /// The document the platform's text input edits while it has the focus.
    pub fn text_input(&mut self) -> &mut dyn TextInputDocument {
        &mut self.field
    }

    /// What shows of it, where a pointer reaches it through the views over it.
    #[must_use]
    pub fn shown_rect(&self) -> Option<Rect> {
        self.visible
            .and_then(|visible| visible.overlap(self.field.rect()))
    }

    /// Whether `point` lies on what shows of it.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.visible
            .is_some_and(|visible| visible.contains(point) && self.field.contains(point))
    }

    /// Whether `point` lies on its text.
    #[must_use]
    pub fn text_contains(&self, point: Point) -> bool {
        self.contains(point) && self.field.text_contains(point)
    }

    /// Lays out its text again after the platform's text input changed it, and says whether it moved on screen.
    pub fn lay_out(&mut self, fonts: &mut Fonts) -> bool {
        self.field.lay_out(fonts)
    }

    /// Adds it to a display list, clipped to what shows of the sidebar.
    pub fn draw(&self, display_list: &mut DisplayList) {
        let Some(visible) = self.visible else {
            return;
        };
        let mut items = DisplayList::new();
        self.field.draw(&mut items);
        display_list.push(DisplayItem::Clip {
            rect: visible,
            corner_radius: 0.0,
            items,
        });
    }

    /// Adds itself inside `parent`, the notes sidebar, with its clear button inside it while it holds text.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        if self.visible.is_some() {
            self.field.describe(Some(parent), None, descriptions);
        }
    }
}
