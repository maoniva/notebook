use geometry::{Point, Rect, Size, whole_pixels_at_most};
use interface_kit::{ControlId, Role, Theme, View, shown_when};
use reactive_values::{Derived, Readable, derived};
use text_layout::Fonts;

use super::views::{NoteListLook, WordsShown, whole_area, words_view};
use super::{NoteList, NoteListBands, RECENTLY_DELETED};
use crate::sidebar_words::SidebarWords;
use crate::theme::{
    STRIP_HEADER_BUTTON_SIDE, STRIP_HEADER_SIDE_ROOM, STRIP_HEADING, STRIP_HEADING_GAP_TO_BUTTON,
    STRIP_ROWS_BELOW_HEADER_BUTTON,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Heading {
    words: SidebarWords,
    room: u16,
}

impl NoteList {
    /// Heads the list on a phone's strip with `notebook_name`, or with "Recently Deleted" while it shows that, cut
    /// short before the note list filter button. Beside the notebook view the list has no heading.
    pub fn head_with(&mut self, notebook_name: Option<&str>, fonts: &mut Fonts) {
        let words = if self.shows_deleted {
            Some(RECENTLY_DELETED)
        } else {
            notebook_name
        };
        let Some((words, room)) = words.zip(self.heading_room()) else {
            if self.heading.take().is_some() {
                self.look_changed();
            }
            return;
        };
        if self
            .heading
            .as_ref()
            .is_some_and(|heading| heading.words.words() == words && heading.room == room)
        {
            return;
        }
        self.heading = Some(Heading {
            words: SidebarWords::cut_to_width(
                ControlId::new("note list heading", 0),
                words.to_owned(),
                STRIP_HEADING,
                room,
                fonts,
            ),
            room,
        });
        self.look_changed();
    }

    fn heading_room(&self) -> Option<u16> {
        let place = self
            .place
            .filter(|place| matches!(place.bands, NoteListBands::Strip { .. }))?;
        let taken_by_button =
            STRIP_HEADER_SIDE_ROOM + STRIP_HEADER_BUTTON_SIDE + STRIP_HEADING_GAP_TO_BUTTON;
        let room = place.content.size.width - rows_words_left(&self.theme) - taken_by_button;
        Some(u16::try_from(whole_pixels_at_most(room).max(1)).unwrap_or(1))
    }

    pub(super) fn heading_and_place(&self) -> Option<(SidebarWords, Rect)> {
        let NoteListBands::Strip { above, .. } = self.place?.bands else {
            return None;
        };
        let words = &self.heading.as_ref()?.words;
        let height = f32::from(STRIP_HEADING.line_height);
        let button_middle = above - STRIP_ROWS_BELOW_HEADER_BUTTON - STRIP_HEADER_BUTTON_SIDE / 2.0;
        Some((
            words.clone(),
            Rect::new(
                Point::new(rows_words_left(&self.theme), button_middle - height / 2.0),
                Size::new(words.width().ceil(), height),
            ),
        ))
    }
}

fn rows_words_left(theme: &Theme) -> f32 {
    f32::from(theme.sizes.list_side_inset) + f32::from(theme.sizes.list_line_inset)
}

pub(super) fn heading<A: 'static>(look: Derived<NoteListLook>) -> View<A> {
    shown_when(
        look.map(|look| look.heading.is_some()),
        "note list heading shown",
        look,
        heading_words,
    )
    .style(whole_area())
}

fn heading_words<A: 'static>(look: Derived<NoteListLook>) -> View<A> {
    let shown = derived("note list heading", move || {
        look.with(|look| WordsShown {
            words: look.heading.clone(),
            ink: look.theme.ink,
            highlight: look.theme.label_highlight,
        })
    });
    words_view(shown, Role::Heading)
        .described_where_shown()
        .named("note list heading")
}
