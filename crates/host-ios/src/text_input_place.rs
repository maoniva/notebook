use geometry::{Point, pixels_from_f64};
use host_contract::SheetArea;

/// Where the text input document's field lies, which says which of the host's two text input views answers the
/// platform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextInputPlace {
    /// In the app area. The view in the notebook's scroll view answers, for the notebook as for a field of the kit's.
    #[default]
    AppArea,
    /// In the sheet area. The view in the platform sheet answers.
    SheetArea,
}

impl TextInputPlace {
    /// Whether the host shows the platform's own edit menu by itself for a field here. In the app area the app shows
    /// its toolbar instead, which also holds bold, italic and underline.
    #[must_use]
    pub const fn host_shows_edit_menu_by_itself(self) -> bool {
        matches!(self, Self::SheetArea)
    }

    /// How far the points of the view here lie from the same points of the app, while the notebook is scrolled by
    /// `notebook_scrolled`. The notebook's view scrolls with it, and the sheet's view covers the sheet area.
    #[must_use]
    pub fn view_offset(self, notebook_scrolled: f64) -> ViewOffset {
        match self {
            Self::AppArea => ViewOffset {
                across: 0.0,
                down: notebook_scrolled,
            },
            Self::SheetArea => ViewOffset {
                across: -f64::from(SheetArea::CORNER.x),
                down: -f64::from(SheetArea::CORNER.y),
            },
        }
    }
}

/// How far a point of a text input view lies from the same point in app area coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewOffset {
    /// How much further to the right it lies in the view.
    pub across: f64,
    /// How much further down it lies in the view.
    pub down: f64,
}

impl ViewOffset {
    /// Where the app's `point` lies in the view, across and down.
    #[must_use]
    pub fn in_view(self, point: Point) -> (f64, f64) {
        (
            f64::from(point.x) + self.across,
            f64::from(point.y) + self.down,
        )
    }

    /// Where the view's point `across` and `down` lies in the app.
    #[must_use]
    pub fn in_app(self, across: f64, down: f64) -> Point {
        Point::new(
            pixels_from_f64(across - self.across),
            pixels_from_f64(down - self.down),
        )
    }
}

/// The text input passing from one text input view to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextInputHandover {
    /// Whether the view that answers from now on takes the keyboard.
    pub with_keyboard: bool,
}

/// Which text input view answers the platform, and whether the keyboard goes with the text input as that changes.
///
/// The platform may take the keyboard from the sheet's view as it moves the sheet away, before the app hears that the
/// sheet is gone. The notebook's view then still gets it with the text input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextInputAnswering {
    place: TextInputPlace,
    keyboard_left_with_the_sheet: bool,
}

impl TextInputAnswering {
    /// Where the view lies that answers now.
    #[must_use]
    pub const fn place(self) -> TextInputPlace {
        self.place
    }

    /// Follows the app starting or stopping text input that lies at `place`, while the view that answered has the
    /// keyboard or not. It gives what passes to the other view, or `None` when the same one goes on answering.
    pub fn follow_text_input_to(
        &mut self,
        place: TextInputPlace,
        has_keyboard: bool,
    ) -> Option<TextInputHandover> {
        let left_with_the_sheet = std::mem::take(&mut self.keyboard_left_with_the_sheet);
        let from = std::mem::replace(&mut self.place, place);
        (from != place).then_some(TextInputHandover {
            with_keyboard: has_keyboard || left_with_the_sheet,
        })
    }

    /// Notes that the platform took the keyboard from the sheet's view because the sheet moves away.
    pub const fn note_keyboard_left_with_the_sheet(&mut self) {
        self.keyboard_left_with_the_sheet = true;
    }

    /// Notes that a text input view took the keyboard, as when a sheet dragged down is let go and rises again.
    pub const fn note_keyboard_came_up(&mut self) {
        self.keyboard_left_with_the_sheet = false;
    }

    /// Ends text input once the sheet the person dragged away went back, if the platform took the keyboard as the drag
    /// began and no view has it again. It gives whether text input ended, which the app is then to hear.
    pub const fn end_if_the_sheet_kept_no_keyboard(&mut self) -> bool {
        std::mem::replace(&mut self.keyboard_left_with_the_sheet, false)
    }
}
