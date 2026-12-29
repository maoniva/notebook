use geometry::{Point, Rect, Size, whole_pixels_at_most};
use interface_kit::{ControlId, Role, Theme, View, shown_when};
use reactive_values::{Derived, Readable, derived};
use text_layout::Fonts;

use super::views::{NoteListLook, whole_area, words_view};
use super::{NoteList, NoteListBands, RECENTLY_DELETED};
use crate::header::{strip_header_button_left, strip_header_button_middle};
use crate::sidebar_words::SidebarWords;
use crate::theme::{STRIP_HEADING, STRIP_HEADING_GAP_TO_BUTTON};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NoteListHeading {
    words: SidebarWords,
    width_for_words: u16,
}

impl NoteList {
    /// Heads the list on a phone's strip with `notebook_name`, or with "Recently Deleted" while it shows that, cut
    /// short before the note list filter button. Beside the notebook view, or with no notebook open and Recently
    /// Deleted not shown, the list has no heading, and loses the one it had.
    pub fn head_with(&mut self, notebook_name: Option<&str>, fonts: &mut Fonts) {
        let words = if self.shows_deleted {
            Some(RECENTLY_DELETED)
        } else {
            notebook_name
        };
        let Some((words, width_for_words)) = words.zip(self.width_for_heading()) else {
            if self.heading.take().is_some() {
                self.look_changed();
            }
            return;
        };
        if self.heading.as_ref().is_some_and(|heading| {
            heading.words.words() == words && heading.width_for_words == width_for_words
        }) {
            return;
        }
        self.heading = Some(NoteListHeading {
            words: SidebarWords::cut_to_width(
                ControlId::new("note list heading", 0),
                words.to_owned(),
                STRIP_HEADING,
                width_for_words,
                fonts,
            ),
            width_for_words,
        });
        self.look_changed();
    }

    fn width_for_heading(&self) -> Option<u16> {
        let place = self
            .place
            .filter(|place| matches!(place.bands, NoteListBands::Strip { .. }))?;
        let right =
            strip_header_button_left(place.content.size.width) - STRIP_HEADING_GAP_TO_BUTTON;
        let width = right - rows_words_left(&self.theme);
        Some(u16::try_from(whole_pixels_at_most(width).max(1)).unwrap_or(1))
    }

    pub(super) fn heading_and_place(&self) -> Option<(SidebarWords, Rect)> {
        let NoteListBands::Strip { above, .. } = self.place?.bands else {
            return None;
        };
        let words = &self.heading.as_ref()?.words;
        let height = f32::from(STRIP_HEADING.line_height);
        Some((
            words.clone(),
            Rect::new(
                Point::new(
                    rows_words_left(&self.theme),
                    strip_header_button_middle(above) - height / 2.0,
                ),
                Size::new(words.width().ceil(), height),
            ),
        ))
    }
}

fn rows_words_left(theme: &Theme) -> f32 {
    f32::from(theme.sizes.list_side_inset) + f32::from(theme.sizes.list_line_inset)
}

pub(super) fn note_list_heading<A: 'static>(look: Derived<NoteListLook>) -> View<A> {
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
        look.with(|look| look.words_shown(look.heading.as_ref(), look.theme.ink))
    });
    words_view(shown, Role::Heading)
        .described_where_shown()
        .named("note list heading")
}
