use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::PointerEvent;
use interface_kit::{
    ControlDescriptions, ControlId, HeaderButton, HeaderButtonPlace, Picture, PictureStep, Theme,
};
use notebook_editor::NamedAction;

const NEW_NOTE_GAP_TO_EDGE: f32 = 8.0;

const SQUARE_AND_PENCIL: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(12.0, 4.0),
        PictureStep::LineTo(4.0, 4.0),
        PictureStep::LineTo(4.0, 20.0),
        PictureStep::LineTo(20.0, 20.0),
        PictureStep::LineTo(20.0, 12.0),
        PictureStep::MoveTo(9.0, 15.0),
        PictureStep::LineTo(10.0, 11.0),
        PictureStep::LineTo(18.5, 2.5),
        PictureStep::LineTo(21.5, 5.5),
        PictureStep::LineTo(13.0, 14.0),
        PictureStep::LineTo(9.0, 15.0),
    ],
};

/// Where the notes sidebar's header lies: the sidebar's content at its whole width, the part of it that shows, and
/// the top of the button that opens the sidebar, which the header's buttons line up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarHeaderPlace {
    /// Where the sidebar's content is laid out.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The top of the button that opens the sidebar.
    pub buttons_top: f32,
}

/// What the notes sidebar's header did with a pointer event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotesSidebarHeaderResponse {
    /// The event was the header's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The action the event names, such as a new note.
    pub action: Option<NamedAction>,
}

/// The band at the top of the notes sidebar, holding the New Note button at its trailing end, level with the button
/// that opens the sidebar, and sliding with the sidebar.
#[derive(Clone, Debug, PartialEq)]
pub struct NotesSidebarHeader {
    new_note: HeaderButton,
    theme: Theme,
}

impl NotesSidebarHeader {
    /// A header in `theme`, not placed.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        Self {
            new_note: HeaderButton::new(
                ControlId::new("notes sidebar new note", 0),
                "New Note",
                SQUARE_AND_PENCIL,
                theme,
            ),
            theme,
        }
    }

    /// Puts it in the notes sidebar where `place` says.
    pub fn place(&mut self, place: NotesSidebarHeaderPlace) {
        let content = place.content;
        let width = f32::from(self.theme.sizes.sidebar_button_width);
        self.new_note.place(HeaderButtonPlace {
            top_left: Point::new(
                content.origin.x + content.size.width - NEW_NOTE_GAP_TO_EDGE - width,
                place.buttons_top,
            ),
            shown: place.shown,
        });
    }

    /// It stops showing and taking input, as the sidebar closes.
    pub const fn hide(&mut self) {
        self.new_note.hide();
    }

    /// Takes the pointer events that are its own, and names the action a press on a button makes.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> NotesSidebarHeaderResponse {
        let response = self.new_note.handle_pointer(event);
        NotesSidebarHeaderResponse {
            taken: response.taken,
            redraw: response.redraw,
            action: response
                .pressed
                .then_some(NamedAction::NewNote),
        }
    }

    /// Adds its buttons to a display list, clipped to what shows of the sidebar.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.new_note.draw(display_list);
    }

    /// Adds its buttons inside `parent`, the notes sidebar.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        if let Some(description) = self.new_note.describe(Some(parent)) {
            descriptions.push(description);
        }
    }
}
