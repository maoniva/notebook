use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::ops::Range;

use drawing::{DisplayItem, DisplayList, GlyphRun};
use geometry::{
    Point, Rect, Size, pixels_from_whole, pixels_from_whole_u32, whole_pixels_at_least,
};
use notebook_model::NoteId;
use notebook_view::NotebookView;
use text_layout::{Fonts, ParagraphLayout, TextColours, TextStyle};

use crate::drawn_part::{DrawnPart, DrawnPartKind, DrawnStretch};
use crate::share_of_alpha::with_share_of_alpha;
use crate::theme::Typography;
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
    stretch: DrawnStretch,
}

impl PlacedNoteDate<'_> {
    fn words_rect(&self) -> Rect {
        Rect::new(self.corner, self.layout.size())
    }
}

/// The note whose note date's words, as [`draw_note_dates`] draws them from the same arguments, lie at `point`.
#[must_use]
pub fn drawn_note_date_at<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    point: Point,
) -> Option<NoteId> {
    let shown = view.note_dates_in_viewport();
    placed_note_dates(view, note_dates, picture, shown)
        .iter()
        .find(|placed| placed.words_rect().contains(point))
        .map(|placed| placed.note)
}

/// Where the words of the note date of `note` lie, as [`draw_note_dates`] draws them from the same arguments, or `None`
/// when it draws none.
#[must_use]
pub fn drawn_note_date_rect<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    note: NoteId,
) -> Option<Rect> {
    let shown = view.note_dates_in_viewport();
    placed_note_dates(view, note_dates, picture, shown)
        .iter()
        .find(|placed| placed.note == note)
        .map(PlacedNoteDate::words_rect)
}

fn placed_note_dates<'dates, S: BuildHasher>(
    view: &NotebookView,
    note_dates: &'dates HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    note_date_tops: Vec<(NoteId, u64)>,
) -> Vec<PlacedNoteDate<'dates>> {
    let left = pixels_from_whole(picture.text_left);
    note_date_tops
        .into_iter()
        .filter_map(|(note, top)| {
            let y = screen_y_anywhere(view, picture, top)?;
            Some(PlacedNoteDate {
                note,
                layout: note_dates.get(&note)?,
                corner: Point::new(left, y),
                stretch: DrawnStretch::from_top(whole_pixels_at_least(y), view.note_date_height()),
            })
        })
        .collect()
}

/// How the note dates of a frame are painted.
#[derive(Clone, Copy, Debug)]
pub struct NoteDatePaint<'frame> {
    /// How opaque their ink is, in ten-thousandths of the ink's own.
    pub opacity: u32,
    /// The notes whose note dates the selection holds, each drawn over the fill of the selection.
    pub selected: &'frame HashSet<NoteId>,
}

/// The note dates that lie in `stretch` of `view`, measured from its top, with some of themselves, drawn as `paint` says, each a part that reaches down over the space below
/// it to its note's first block.
///
/// A note whose note date is not in `note_dates` draws none.
pub fn draw_note_dates<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    paint: NoteDatePaint<'_>,
    stretch: &Range<u64>,
) -> Vec<DrawnPart> {
    let colours = TextColours {
        ink: with_share_of_alpha(picture.theme.ink, paint.opacity),
        highlight: picture.theme.highlight,
    };
    let drawn = |placed: PlacedNoteDate<'_>| {
        let mut items = DisplayList::new();
        if paint.selected.contains(&placed.note) {
            items.push(DisplayItem::FillRect {
                rect: placed.words_rect(),
                colour: picture.theme.selection,
            });
        }
        let mut drawn = DisplayList::new();
        placed.layout.line.draw(placed.corner, colours, &mut drawn);
        for item in drawn.into_items() {
            items.push(match item {
                DisplayItem::GlyphRun(run) => DisplayItem::GlyphRun(GlyphRun {
                    label: Some(note_date_label(placed.note)),
                    ..run
                }),
                other => other,
            });
        }
        DrawnPart {
            kind: DrawnPartKind::NoteDate,
            stretch: placed.stretch,
            items,
        }
    };
    placed_note_dates(view, note_dates, picture, view.note_dates_in(stretch))
        .into_iter()
        .map(drawn)
        .collect()
}

/// The label the viewport gives each glyph run of the note date of `note`: the note's id's bytes as one number.
#[must_use]
pub const fn note_date_label(note: NoteId) -> u128 {
    u128::from_be_bytes(note.id().to_bytes())
}
