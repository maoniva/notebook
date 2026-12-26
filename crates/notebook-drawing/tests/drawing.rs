use std::collections::{HashMap, HashSet};

use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use notebook_drawing::{
    BlockLayout, DrawnPartKind, FoundWordDrawn, NoteDatePaint, NoteDateTypeSettings,
    NoteSeparatorLook, TextLayoutEnvironment, Theme, TypeSettings, ViewportContents,
    ViewportPicture, ViewportSelection, draw_note_dates, draw_notes_in, draw_viewport,
    drawn_stretch_of, lay_out_block, lay_out_note_date,
};
use notebook_model::{
    Block, BlockId, Formats, Id, Kind, ListPlace, NoteId, TextOffset, TextPosition, TextSelection,
    Time,
};
use notebook_view::{
    LaidOutBlock, LaidOutRun, NoteEntry, NoteSpacing, NoteViewMargins, NotebookView,
};
use text_layout::Fonts;

use crate::blocks::{block, block_with_spans};

const ENVIRONMENT: TextLayoutEnvironment = TextLayoutEnvironment {
    text_width: 360,
    type_settings: TypeSettings::at_text_size(17),
};

const PICTURE: ViewportPicture = ViewportPicture {
    area: Size::new(400.0, 300.0),
    text_left: 20,
    text_width: 360,
    theme: Theme::LIGHT,
    bounce: 0,
    scroller_fraction: 0.0,
    viewport_below_content_origin: 0,
    note_separator: NoteSeparatorLook::DEFAULT,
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

fn laid_out_alone(
    block: &Block,
    list_number: Option<u32>,
) -> (NotebookView, HashMap<BlockId, BlockLayout>) {
    let note = NoteId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [1; 10]));
    let layout = lay_out_block(
        &mut Fonts::bundled(),
        block,
        ListPlace {
            number: list_number,
            item_follows: false,
        },
        ENVIRONMENT,
    );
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
            spacing: NoteSpacing::WIDEST,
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
    (view, HashMap::from([(block.id(), layout)]))
}

fn drawn_block(block: &Block, list_number: Option<u32>) -> Vec<String> {
    drawn_block_with(block, list_number, None)
}

fn drawn_block_with(
    block: &Block,
    list_number: Option<u32>,
    selection: Option<ViewportSelection>,
) -> Vec<String> {
    let (view, layouts) = laid_out_alone(block, list_number);
    let block_top = f32::from(
        u16::try_from(view.blocks_in_viewport()[0].block_top).expect("a block top near 0"),
    );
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
            | DisplayItem::FillPath { .. }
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
        selection: TextSelection {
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
fn a_block_drawn_again_with_another_selection_found_word_or_theme_shows_it() {
    let plain = block(Kind::Body, 0, "Plain");
    let (view, layouts) = laid_out_alone(&plain, None);
    let items_drawn = |picture, selection, found_word| {
        let contents = ViewportContents {
            selection,
            found_word,
            misspelled: &[],
            moved: &[],
            shown_further_up: 0.0,
        };
        let drawn = draw_notes_in(
            &view,
            &layouts,
            picture,
            contents,
            &view.stretch_of_whole_parts(),
        );
        (drawn.display_list().items().len(), drawn.drawn_again.len())
    };
    let found_word = FoundWordDrawn {
        block: plain.id(),
        found_word: &(0..2),
    };
    let selection = Some(selected(&plain, 0, 5, true));
    let dark = ViewportPicture {
        theme: Theme::DARK,
        ..PICTURE
    };
    let scrolled_part_of_a_pixel = ViewportPicture {
        scroller_fraction: 0.5,
        ..PICTURE
    };

    assert_eq!(
        [
            items_drawn(PICTURE, None, None),
            items_drawn(PICTURE, None, None),
            items_drawn(scrolled_part_of_a_pixel, None, None),
            items_drawn(PICTURE, selection, None),
            items_drawn(PICTURE, selection, Some(found_word)),
            items_drawn(PICTURE, None, None),
            items_drawn(dark, None, None),
        ],
        [(1, 1), (1, 0), (1, 0), (2, 1), (3, 1), (1, 1), (1, 1)]
    );
}

#[test]
fn a_block_drawn_as_it_was_kept_moves_with_the_scrolling() {
    let (view, layouts) = laid_out_alone(&block(Kind::Body, 0, "Plain"), None);
    let text_origin_at = |scroller_fraction| {
        let picture = ViewportPicture {
            scroller_fraction,
            ..PICTURE
        };
        let contents = ViewportContents {
            selection: None,
            found_word: None,
            misspelled: &[],
            moved: &[],
            shown_further_up: 0.0,
        };
        let drawn = draw_notes_in(
            &view,
            &layouts,
            picture,
            contents,
            &view.stretch_of_whole_parts(),
        );
        match drawn.display_list().items() {
            [DisplayItem::GlyphRun(glyph_run)] => (glyph_run.origin, drawn.drawn_again.len()),
            items => panic!("one glyph run is drawn, not {items:?}"),
        }
    };

    assert_eq!(text_origin_at(0.0), (Point::new(20.0, 106.0), 1));
    assert_eq!(text_origin_at(0.5), (Point::new(20.0, 105.5), 0));
}

#[test]
fn a_block_drawn_from_an_origin_that_stays_with_the_notes_keeps_its_place_as_the_viewport_scrolls()
{
    let (mut view, layouts) =
        laid_out_alone(&block(Kind::Body, 0, &"Plain words ".repeat(200)), None);
    let mut drawn_after_scrolling_to = |viewport_offset: u16| {
        view.scroll_to(u64::from(viewport_offset));
        let picture = ViewportPicture {
            viewport_below_content_origin: 1000 + i32::from(viewport_offset),
            ..PICTURE
        };
        let contents = ViewportContents {
            selection: None,
            found_word: None,
            misspelled: &[],
            moved: &[],
            shown_further_up: 0.0,
        };
        let drawn = draw_notes_in(
            &view,
            &layouts,
            picture,
            contents,
            &view.stretch_of_whole_parts(),
        );
        (
            drawn.parts,
            drawn_stretch_of(&view, &view.stretch_of_whole_parts(), picture),
        )
    };

    let at_the_start = drawn_after_scrolling_to(0);

    let [part] = at_the_start.0.as_slice() else {
        panic!("one block is drawn, not {:?}", at_the_start.0);
    };
    assert_eq!(part.kind, DrawnPartKind::Block);
    assert_eq!(part.stretch.top, 1000);
    assert_eq!(at_the_start.1, Some(part.stretch));
    assert_eq!(drawn_after_scrolling_to(150), at_the_start);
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

fn separator_drawn_at(separator: NoteSeparatorLook, text_width: u16) -> Vec<DisplayItem> {
    let note = |number: u8| NoteEntry {
        id: NoteId::new(Id::new(Time::from_unix_millis(0), [number; 10])),
        block_count: 1,
        exact_height: Some(100),
        estimated_height: 100,
    };
    let view = NotebookView::new(
        vec![note(1), note(2)],
        NoteViewMargins {
            top_margin: 0,
            bottom_margin: 0,
            separator_height: 1,
            room_above_short_note_percent: 40,
            spacing: NoteSpacing {
                line_height: 0,
                share: 0,
            },
        },
        300,
    );
    let picture = ViewportPicture {
        note_separator: separator,
        text_width,
        ..PICTURE
    };
    draw_viewport(&view, &HashMap::new(), picture, None).items()[1..].to_vec()
}

const fn separator_line(left: f32, width: f32, alpha: u8) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(left, 100.0), Size::new(width, 1.0)),
        colour: Colour {
            red: 226,
            green: 223,
            blue: 216,
            alpha,
        },
    }
}

#[test]
fn a_note_separator_is_drawn_centred_from_forty_pixels_to_the_width_of_the_text() {
    let width = |width_share: u32| NoteSeparatorLook {
        width_share,
        ..NoteSeparatorLook::DEFAULT
    };

    assert_eq!(
        separator_drawn_at(NoteSeparatorLook::DEFAULT, 360),
        [separator_line(20.0, 360.0, 255)]
    );
    assert_eq!(
        separator_drawn_at(width(5000), 360),
        [separator_line(100.0, 200.0, 255)]
    );
    assert_eq!(
        separator_drawn_at(width(0), 360),
        [separator_line(180.0, 40.0, 255)]
    );
    assert_eq!(
        separator_drawn_at(width(0), 30),
        [separator_line(20.0, 30.0, 255)]
    );
}

#[test]
fn a_note_separator_is_drawn_at_its_opacity_and_not_at_all_at_none() {
    let opacity = |opacity_share: u32| NoteSeparatorLook {
        opacity_share,
        ..NoteSeparatorLook::DEFAULT
    };

    assert_eq!(
        separator_drawn_at(opacity(6000), 360),
        [separator_line(20.0, 360.0, 153)]
    );
    assert_eq!(separator_drawn_at(opacity(0), 360), []);
}

#[test]
fn a_note_date_is_drawn_at_its_opacitys_share_of_a_see_through_ink() {
    let (mut view, _) = laid_out_alone(&block(Kind::Body, 0, "Milk"), None);
    view.set_note_date_height(52);
    let environment = TextLayoutEnvironment {
        type_settings: TypeSettings {
            note_date: Some(NoteDateTypeSettings {
                size: 0,
                space_below: 1,
            }),
            ..ENVIRONMENT.type_settings
        },
        ..ENVIRONMENT
    };
    let words = "December 19, 2026".to_owned();
    let note_date =
        lay_out_note_date(&mut Fonts::bundled(), words, environment).expect("a note date shows");
    let note_dates = HashMap::from([(view.notes()[0].id, note_date)]);
    let picture = ViewportPicture {
        theme: Theme {
            ink: Colour {
                alpha: 128,
                ..Theme::LIGHT.ink
            },
            ..Theme::LIGHT
        },
        ..PICTURE
    };

    let drawn = draw_note_dates(
        &view,
        &note_dates,
        picture,
        NoteDatePaint {
            opacity: 6_000,
            selected: &HashSet::new(),
        },
        &view.stretch_of_whole_parts(),
    );
    let alphas: Vec<u8> = drawn
        .iter()
        .flat_map(|note_date| note_date.items.items())
        .map(|item| match item {
            DisplayItem::GlyphRun(run) => run.colour.alpha,
            other => panic!("a note date draws glyphs, not {other:?}"),
        })
        .collect();
    assert_eq!(alphas, [77]);
}
