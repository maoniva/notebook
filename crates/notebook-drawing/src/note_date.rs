use std::collections::HashMap;
use std::hash::BuildHasher;

use drawing::{Colour, DisplayItem, DisplayList, GlyphRun};
use geometry::{Point, Rect, Size, pixels_from_whole, pixels_from_whole_u32};
use notebook_model::NoteId;
use notebook_view::NotebookView;
use text_layout::{Fonts, ParagraphLayout, TextColours, TextStyle};

use crate::theme::Typography;
use crate::type_settings::TextLayoutEnvironment;
use crate::viewport::{ViewportPicture, screen_y_anywhere};

const WHOLE_OPACITY: u32 = 10_000;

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

    /// Whether its words lie at `point`, measured from its top left corner.
    #[must_use]
    pub fn holds(&self, point: Point) -> bool {
        Rect::new(
            Point::default(),
            Size::new(self.line.width(), pixels_from_whole_u32(self.line.height())),
        )
        .contains(point)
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

/// Draws the note dates the viewport of `view` shows, each in the ink at `opacity`, in ten-thousandths. A note whose
/// note date is not in `note_dates` draws none.
pub fn draw_note_dates<S: BuildHasher>(
    view: &NotebookView,
    note_dates: &HashMap<NoteId, NoteDateLayout, S>,
    picture: ViewportPicture,
    opacity: u32,
    display_list: &mut DisplayList,
) {
    let ink = Colour {
        alpha: alpha_at(opacity),
        ..picture.theme.ink
    };
    let colours = TextColours {
        ink,
        highlight: picture.theme.highlight,
    };
    for (note, top) in view.note_dates_in_viewport() {
        let (Some(note_date), Some(y)) =
            (note_dates.get(&note), screen_y_anywhere(view, picture, top))
        else {
            continue;
        };
        let mut drawn = DisplayList::new();
        note_date.line.draw(
            Point::new(pixels_from_whole(picture.text_left), y),
            colours,
            &mut drawn,
        );
        for item in drawn.into_items() {
            display_list.push(match item {
                DisplayItem::GlyphRun(run) => DisplayItem::GlyphRun(GlyphRun {
                    label: Some(note_date_label(note)),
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

fn alpha_at(opacity: u32) -> u8 {
    let most = u32::from(u8::MAX);
    let nearest = (opacity.min(WHOLE_OPACITY) * most + WHOLE_OPACITY / 2) / WHOLE_OPACITY;
    u8::try_from(nearest).unwrap_or(u8::MAX)
}
