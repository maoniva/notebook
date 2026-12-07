use std::collections::HashMap;

use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use notebook_drawing::{Theme, ViewportPicture, ViewportSelection, draw_viewport, lay_out_block};
use notebook_model::{Block, Formats, Id, Kind, NoteId, Selection, TextOffset, TextPosition, Time};
use notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NoteViewMargins, NotebookView};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::blocks::{block, block_with_spans};

const ENVIRONMENT: TextLayoutEnvironment = TextLayoutEnvironment {
    text_width: 360,
    text_size: 17,
};

const PICTURE: ViewportPicture = ViewportPicture {
    area: Size::new(400.0, 300.0),
    text_left: 20,
    text_width: 360,
    theme: Theme::LIGHT,
    bounce: 0,
    scroller_fraction: 0.0,
};

enum Drawn {
    Fill(Rect, Colour),
    Glyphs {
        left: f32,
        top: f32,
        colour: Colour,
        count: usize,
    },
}

impl std::fmt::Debug for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fill(rect, colour) => write!(
                f,
                "fill {} {} {} {} {:?}",
                rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, colour
            ),
            Self::Glyphs {
                left,
                top,
                colour,
                count,
            } => {
                write!(f, "{count} glyphs at {left} {top} {colour:?}")
            }
        }
    }
}

fn drawn_block(block: &Block, list_number: Option<u32>) -> Vec<String> {
    drawn_block_with(block, list_number, None)
}

fn drawn_block_with(
    block: &Block,
    list_number: Option<u32>,
    selection: Option<ViewportSelection>,
) -> Vec<String> {
    let note = NoteId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [1; 10]));
    let layout = lay_out_block(&mut Fonts::bundled(), block, list_number, ENVIRONMENT);
    let mut view = NotebookView::new(
        vec![NoteEntry {
            id: note,
            block_count: 1,
            exact_height: None,
            estimated_height: layout.height(),
        }],
        NoteViewMargins {
            top_margin: 0,
            bottom_margin: 0,
            separator_height: 1,
            room_above_short_note_percent: 40,
        },
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![LaidOutBlock {
            note,
            block: block.id(),
            height: layout.height(),
        }],
        reaches_start: true,
        reaches_end: true,
    });
    let block_top = f32::from(
        u16::try_from(view.blocks_in_viewport()[0].block_top).expect("a block top near 0"),
    );
    let layouts = HashMap::from([(block.id(), layout)]);
    draw_viewport(&view, &layouts, PICTURE, selection).items()[1..]
        .iter()
        .map(|item| match item {
            DisplayItem::FillRect { rect, colour } => Drawn::Fill(
                Rect::new(
                    Point::new(rect.origin.x, rect.origin.y - block_top),
                    rect.size,
                ),
                *colour,
            ),
            DisplayItem::GlyphRun(glyph_run) => Drawn::Glyphs {
                left: glyph_run.origin.x + glyph_run.glyphs[0].place.x,
                top: glyph_run.origin.y - block_top,
                colour: glyph_run.colour,
                count: glyph_run.glyphs.len(),
            },
            DisplayItem::FillRoundedRect { .. }
            | DisplayItem::RoundedRectShadow(_)
            | DisplayItem::StrokePath { .. }
            | DisplayItem::Clip { .. }
            | DisplayItem::FillRectFadingDown { .. }
            | DisplayItem::FillRectFadingUp { .. }
            | DisplayItem::Group(_)
            | DisplayItem::PlatformViewSlot(_) => {
                panic!("a block draws no rounded shape, line, clip or fade")
            }
        })
        .map(|drawn| format!("{drawn:?}"))
        .collect()
}

const INK: &str = "Colour { red: 55, green: 52, blue: 44, alpha: 255 }";

#[test]
fn a_body_block_draws_its_text_in_the_ink_from_its_top_left_corner() {
    assert_eq!(
        drawn_block(&block(Kind::Body, 0, "Plain"), None),
        [format!("5 glyphs at 20 0 {INK}")]
    );
}

#[test]
fn a_heading_draws_its_text_below_the_space_above_it() {
    assert_eq!(
        drawn_block(&block(Kind::LargeHeading, 0, "Title"), None),
        [format!("5 glyphs at 20 18 {INK}")]
    );
}

#[test]
fn a_bullet_draws_its_marker_before_its_text_in_the_step_it_sits_in() {
    assert_eq!(
        drawn_block(&block(Kind::Bullet, 1, "Item"), None),
        [
            format!("1 glyphs at 58.4375 0 {INK}"),
            format!("4 glyphs at 76 0 {INK}")
        ]
    );
}

#[test]
fn a_numbered_item_draws_its_number_ending_the_marker_gap_before_its_text() {
    assert_eq!(
        drawn_block(&block(Kind::Numbered, 0, "Item"), Some(12)),
        [
            format!("3 glyphs at 17.820313 0 {INK}"),
            format!("4 glyphs at 48 0 {INK}")
        ]
    );
}

#[test]
fn an_unchecked_checkbox_is_an_outline_and_its_text_is_in_the_ink() {
    assert_eq!(
        drawn_block(&block(Kind::Checkbox { checked: false }, 0, "Item"), None),
        [
            format!("fill 25 5 15 1.5 {INK}"),
            format!("fill 25 18.5 15 1.5 {INK}"),
            format!("fill 25 6.5 1.5 12 {INK}"),
            format!("fill 38.5 6.5 1.5 12 {INK}"),
            format!("4 glyphs at 48 0 {INK}")
        ]
    );
}

#[test]
fn a_checked_checkbox_is_filled_and_its_text_is_in_the_checked_ink() {
    let checked_ink = "Colour { red: 150, green: 146, blue: 136, alpha: 255 }";
    assert_eq!(
        drawn_block(&block(Kind::Checkbox { checked: true }, 0, "Item"), None),
        [
            format!("fill 25 5 15 15 {INK}"),
            format!("4 glyphs at 48 0 {checked_ink}")
        ]
    );
}

#[test]
fn a_section_break_draws_a_centred_divider_and_no_text() {
    let separator = "Colour { red: 226, green: 223, blue: 216, alpha: 255 }";
    assert_eq!(
        drawn_block(&block(Kind::Body, 0, "***"), None),
        [format!("fill 158 13 84 1 {separator}")]
    );
}

fn selected(block: &Block, from: usize, to: usize, filled: bool) -> ViewportSelection {
    let position = |byte| {
        TextPosition::new(
            block.id(),
            TextOffset::new(block.text(), byte).expect("a character boundary"),
        )
    };
    ViewportSelection {
        selection: Selection {
            anchor: position(from),
            head: position(to),
        },
        filled,
    }
}

#[test]
fn a_section_break_the_selection_touches_draws_its_text_so_that_it_can_be_edited() {
    let section_break = block(Kind::Body, 0, "***");
    let text = [format!("3 glyphs at 20 0 {INK}")];
    assert_eq!(
        drawn_block_with(
            &section_break,
            None,
            Some(selected(&section_break, 3, 3, true))
        ),
        text
    );
    assert_eq!(
        drawn_block_with(
            &section_break,
            None,
            Some(selected(&section_break, 0, 3, false))
        ),
        text
    );
}

#[test]
fn a_selection_the_host_draws_is_not_filled() {
    let plain = block(Kind::Body, 0, "Plain");
    assert_eq!(
        drawn_block_with(&plain, None, Some(selected(&plain, 0, 5, false))),
        [format!("5 glyphs at 20 0 {INK}")]
    );
    assert_eq!(
        drawn_block_with(&plain, None, Some(selected(&plain, 0, 5, true))).len(),
        2
    );
}

#[test]
fn a_highlight_fills_behind_its_text_in_the_themes_highlight() {
    let highlight = "Colour { red: 255, green: 236, blue: 153, alpha: 255 }";
    assert_eq!(
        drawn_block(
            &block_with_spans(Kind::Body, 0, "Lit", &[(0, 3, Formats::HIGHLIGHT)]),
            None
        ),
        [
            format!("fill 20 0 19.291016 26 {highlight}"),
            format!("3 glyphs at 20 0 {INK}")
        ]
    );
}
