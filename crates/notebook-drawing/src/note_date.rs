use std::collections::HashMap;
use std::hash::BuildHasher;

use drawing::{Colour, DisplayItem, DisplayList, GlyphRun};
use geometry::{Point, Rect, Size, pixels_from_whole, pixels_from_whole_u32};
use notebook_model::NoteId;
use notebook_view::NotebookView;
use text_layout::{Fonts, ParagraphLayout, TextColours, TextStyle};

use crate::theme::{Typography, WHOLE_SHARE};
use crate::type_settings::TextLayoutEnvironment;
use crate::viewport::{ViewportPicture, screen_y_anywhere};

/// A note date laid out: its words on one line, cut with an ellipsis where they do not fit the text width.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteDateLayout {
    words: String,
    environment: TextLayoutEnvironment,
    line: ParagraphLayout,
}

impl NoteDateLayout {
    /// Whether it is `words` laid out in `environment`.
    #[must_use]
    pub fn is_of(&self, words: &str, environment: TextLayoutEnvironment) -> bool {
        self.words == words && self.environment == environment
    }

    fn size(&self) -> Size {
        Size::new(self.line.width(), pixels_from_whole_u32(self.line.height()))
    }
}

/// Lays out a note date of `words`, or gives `None` when no note date shows in `environment`.
pub fn lay_out_note_date(
    fonts: &mut Fonts,
    words: String,
    environment: TextLayoutEnvironment,
) -> Option<NoteDateLayout> {
    let style = Typography::of(environment.type_settings)
        .note_date?
        .paragraph;
    let line =
        fonts.lay_out_line_cut_to_width(&words, style, TextStyle::PLAIN, environment.text_width);
    Some(NoteDateLayout {
        words,
        environment,
        line,
    })
}

struct PlacedNoteDate<'dates> {
    note: NoteId,
    layout: &'dates NoteDateLayout,
    corner: Point,
}

/// Whether the words of a note date that [`draw_note_dates`] draws from the same arguments lie at `point`.
#[must_use]
pub fn drawn_note_date_lies_at<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    point: Point,
) -> bool {
    placed_note_dates(view, note_dates, picture)
        .iter()
        .any(|placed| Rect::new(placed.corner, placed.layout.size()).contains(point))
}

fn placed_note_dates<'dates, S: BuildHasher>(
    view: &NotebookView,
    note_dates: &'dates HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
) -> Vec<PlacedNoteDate<'dates>> {
    let left = pixels_from_whole(picture.text_left);
    view.note_dates_in_viewport()
        .into_iter()
        .filter_map(|(note, top)| {
            Some(PlacedNoteDate {
                note,
                layout: note_dates.get(&note)?,
                corner: Point::new(left, screen_y_anywhere(view, picture, top)?),
            })
        })
        .collect()
}

/// Draws the note dates the viewport of `view` shows, each in the ink at `opacity`, in ten-thousandths of the ink's
/// own. A note whose note date is not in `note_dates` draws none.
pub fn draw_note_dates<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    opacity: u32,
    display_list: &mut DisplayList,
) {
    let ink = Colour {
        alpha: share_of_alpha(picture.theme.ink.alpha, opacity),
        ..picture.theme.ink
    };
    let colours = TextColours {
        ink,
        highlight: picture.theme.highlight,
    };
    for placed in placed_note_dates(view, note_dates, picture) {
        let mut drawn = DisplayList::new();
        placed.layout.line.draw(placed.corner, colours, &mut drawn);
        for item in drawn.into_items() {
            display_list.push(match item {
                DisplayItem::GlyphRun(run) => DisplayItem::GlyphRun(GlyphRun {
                    label: Some(note_date_label(placed.note)),
                    ..run
                }),
                other => other,
            });
        }
    }
}

/// The label the viewport gives each glyph run of the note date of `note`: the note's id's bytes as one number.
#[must_use]
pub const fn note_date_label(note: NoteId) -> u128 {
    u128::from_be_bytes(note.id().to_bytes())
}

fn share_of_alpha(alpha: u8, share: u32) -> u8 {
    let share = u64::from(share).min(WHOLE_SHARE);
    let nearest = (share * u64::from(alpha) + WHOLE_SHARE / 2) / WHOLE_SHARE;
    u8::try_from(nearest).unwrap_or(alpha)
}
