use geometry::{Point, Rect, Size};
use interface_kit::ControlId;
use text_layout::Fonts;

use super::{NO_DELETED_NOTES, NO_MATCHES, NO_NOTES, NoteList};
use crate::sidebar_words::SidebarWords;

impl NoteList {
    /// What it says in place of rows, as read, while it has none.
    #[must_use]
    pub fn words_shown(&self) -> Vec<String> {
        self.words_and_places()
            .into_iter()
            .map(|(words, _)| words.words().to_owned())
            .collect()
    }

    pub(super) fn words_and_places(&self) -> Vec<(&SidebarWords, Rect)> {
        self.one_line_empty_words_shown().map_or_else(
            || {
                self.no_notes_shown()
                    .map_or_else(Vec::new, |(no_notes, hint)| {
                        let (no_notes_at, hint_at) = self.empty_places(no_notes, hint);
                        vec![(no_notes, no_notes_at), (hint, hint_at)]
                    })
            },
            |empty_words| {
                let (empty_words_at, _) = self.empty_places(empty_words, empty_words);
                vec![(empty_words, empty_words_at)]
            },
        )
    }

    pub(super) fn no_notes_shown(&self) -> Option<&(SidebarWords, SidebarWords)> {
        self.empty_lines
            .as_ref()
            .filter(|_| self.count == 0 && !self.shows_deleted && !self.searched)
    }

    pub(super) const fn one_line_empty_words_shown(&self) -> Option<&SidebarWords> {
        if self.count > 0 {
            None
        } else if self.shows_deleted {
            self.no_deleted_notes.as_ref()
        } else if self.searched {
            self.no_matches.as_ref()
        } else {
            None
        }
    }

    pub(super) fn lay_out_words(&mut self, fonts: &mut Fonts) {
        if self.no_deleted_notes.is_none() {
            self.no_deleted_notes = Some(SidebarWords::new(
                ControlId::new("no deleted notes", 0),
                NO_DELETED_NOTES.to_owned(),
                self.theme.sizes.list_first_line,
                fonts,
            ));
        }
        if self.no_matches.is_none() {
            self.no_matches = Some(SidebarWords::new(
                ControlId::new("no matches", 0),
                NO_MATCHES.to_owned(),
                self.theme.sizes.list_first_line,
                fonts,
            ));
        }
        let style = self.theme.sizes.list_second_line;
        if self.empty_lines.is_none() {
            self.empty_lines = Some((
                SidebarWords::new(
                    ControlId::new("no notes", 0),
                    NO_NOTES.to_owned(),
                    self.theme.sizes.list_first_line,
                    fonts,
                ),
                SidebarWords::new(
                    ControlId::new("no notes hint", 0),
                    self.hint.to_owned(),
                    style,
                    fonts,
                ),
            ));
        }
    }

    pub(super) fn empty_places(
        &self,
        no_notes: &SidebarWords,
        hint: &SidebarWords,
    ) -> (Rect, Rect) {
        let content = self.place.map_or(
            Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            |place| place.content,
        );
        let sizes = self.theme.sizes;
        let first_height = f32::from(sizes.list_first_line.line_height);
        let second_height = f32::from(sizes.list_second_line.line_height);
        let middle = content.origin.x + content.size.width / 2.0;
        let top = (content.origin.y + content.size.height / 2.0 - first_height).round();
        let centred = |width: f32, top: f32, height: f32| {
            Rect::new(
                Point::new((middle - width / 2.0).round(), top),
                Size::new(width, height),
            )
        };
        (
            centred(no_notes.width(), top, first_height),
            centred(
                hint.width(),
                top + first_height + f32::from(sizes.list_line_gap),
                second_height,
            ),
        )
    }
}
