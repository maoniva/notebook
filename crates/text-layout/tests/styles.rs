use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{
    CaretOffset, FontFamily, Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange,
    TextColours, TextStyle,
};

use crate::paragraph::BODY;

const NARROW: u16 = 360;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const COLOURS: TextColours = TextColours {
    ink: Colour::opaque(10, 20, 30),
    highlight: Colour::opaque(250, 230, 120),
};

const LARGE_HEADING: ParagraphStyle = ParagraphStyle {
    family: FontFamily::Inter,
    font_size: 26,
    line_height: 34,
    weight: 650,
    bold_weight: 850,
};

const BOLD: TextStyle = TextStyle::BOLD;

fn lay_out(text: &str, styled_ranges: &[StyledRange], style: ParagraphStyle) -> ParagraphLayout {
    Fonts::bundled().lay_out_paragraph(
        Paragraph {
            text,
            styled_ranges,
            style,
            first_line_indent: 0,
        },
        NARROW,
    )
}

fn line_ranges(paragraph: &ParagraphLayout) -> Vec<std::ops::Range<usize>> {
    paragraph
        .lines()
        .iter()
        .map(|line| line.text_range.clone())
        .collect()
}

fn drawn(paragraph: &ParagraphLayout) -> Vec<DisplayItem> {
    let mut display_list = DisplayList::new();
    paragraph.draw(Point::new(10.0, 20.0), COLOURS, &mut display_list);
    display_list.items().to_vec()
}

fn filled_rects(items: &[DisplayItem]) -> Vec<(Rect, Colour)> {
    items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::FillRect { rect, colour } => Some((*rect, *colour)),
            DisplayItem::GlyphRun(_)
            | DisplayItem::FillRoundedRect { .. }
            | DisplayItem::RoundedRectShadow(_)
            | DisplayItem::StrokeRoundedRect { .. }
            | DisplayItem::StrokePath { .. }
            | DisplayItem::FillPath { .. }
            | DisplayItem::Clip { .. }
            | DisplayItem::FillRectFadingDown { .. }
            | DisplayItem::FillRectFadingUp { .. }
            | DisplayItem::Group(_)
            | DisplayItem::PlatformViewSlot(_) => None,
        })
        .collect()
}

const fn whole(styled: TextStyle, text: &str) -> [StyledRange; 1] {
    [StyledRange {
        range: 0..text.len(),
        style: styled,
    }]
}

#[test]
fn bold_text_is_set_on_the_weight_axis_and_takes_more_room() {
    let plain = lay_out("Notebook", &[], BODY);
    let bold = lay_out("Notebook", &whole(BOLD, "Notebook"), BODY);

    assert_eq!((plain.width(), bold.width()), (78.434_08, 80.999_02));
    let DisplayItem::GlyphRun(glyph_run) = &drawn(&bold)[0] else {
        panic!("bold text draws glyphs");
    };
    assert_eq!(glyph_run.normalized_coords, [0, 8848]);
}

#[test]
fn plain_text_is_set_at_the_paragraphs_weight() {
    let paragraph = lay_out(SAMPLE, &[], BODY);

    let DisplayItem::GlyphRun(glyph_run) = &drawn(&paragraph)[0] else {
        panic!("plain text draws glyphs");
    };
    assert_eq!(glyph_run.normalized_coords, []);
}

#[test]
fn italic_text_comes_from_the_italic_files() {
    let italic = TextStyle::ITALIC;
    let plain_font = match &drawn(&lay_out("Note", &[], BODY))[0] {
        DisplayItem::GlyphRun(glyph_run) => glyph_run.font.clone(),
        DisplayItem::FillRect { .. }
        | DisplayItem::FillRoundedRect { .. }
        | DisplayItem::RoundedRectShadow(_)
        | DisplayItem::StrokeRoundedRect { .. }
        | DisplayItem::StrokePath { .. }
        | DisplayItem::FillPath { .. }
        | DisplayItem::Clip { .. }
        | DisplayItem::FillRectFadingDown { .. }
        | DisplayItem::FillRectFadingUp { .. }
        | DisplayItem::Group(_)
        | DisplayItem::PlatformViewSlot(_) => {
            panic!("text draws glyphs")
        }
    };
    let paragraph = lay_out("Note", &whole(italic, "Note"), BODY);

    let DisplayItem::GlyphRun(glyph_run) = &drawn(&paragraph)[0] else {
        panic!("italic text draws glyphs");
    };
    assert_ne!(glyph_run.font, plain_font);
    assert_eq!(glyph_run.font.bytes().len(), 132_056);
}

#[test]
fn a_heading_is_set_at_its_size_on_its_own_lines() {
    let paragraph = lay_out(SAMPLE, &[], LARGE_HEADING);

    assert_eq!(
        line_ranges(&paragraph),
        [0..26, 26..55, 55..81, 81..102, 102..125, 125..134]
    );
    let placed: Vec<_> = paragraph
        .lines()
        .iter()
        .map(|line| (line.top, line.height, line.baseline))
        .collect();
    assert_eq!(
        placed,
        [
            (0, 34, 26.0),
            (34, 34, 60.0),
            (68, 34, 94.0),
            (102, 34, 128.0),
            (136, 34, 162.0),
            (170, 34, 196.0)
        ]
    );
    assert_eq!(paragraph.height(), 204);
    let DisplayItem::GlyphRun(glyph_run) = &drawn(&paragraph)[0] else {
        panic!("a heading draws glyphs");
    };
    assert_eq!(
        (glyph_run.font_size, glyph_run.normalized_coords.clone()),
        (26.0, vec![0, 7373])
    );
}

#[test]
fn a_styled_range_starts_and_ends_a_run_of_glyphs_inside_a_line() {
    let text = "plain bold plain";
    let ranges = [StyledRange {
        range: 6..10,
        style: BOLD,
    }];
    let paragraph = lay_out(text, &ranges, BODY);

    let runs: Vec<(usize, Vec<i16>)> = drawn(&paragraph)
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => {
                Some((glyph_run.glyphs.len(), glyph_run.normalized_coords.clone()))
            }
            DisplayItem::FillRect { .. }
            | DisplayItem::FillRoundedRect { .. }
            | DisplayItem::RoundedRectShadow(_)
            | DisplayItem::StrokeRoundedRect { .. }
            | DisplayItem::StrokePath { .. }
            | DisplayItem::FillPath { .. }
            | DisplayItem::Clip { .. }
            | DisplayItem::FillRectFadingDown { .. }
            | DisplayItem::FillRectFadingUp { .. }
            | DisplayItem::Group(_)
            | DisplayItem::PlatformViewSlot(_) => None,
        })
        .collect();
    assert_eq!(runs, [(6, vec![]), (4, vec![0, 8848]), (6, vec![])]);
}

#[test]
fn underline_and_strikethrough_draw_in_the_ink_over_the_glyphs_and_change_no_line_break() {
    let decorated = TextStyle::UNDERLINE.with(TextStyle::STRIKETHROUGH);
    let text = "Under struck";
    let paragraph = lay_out(text, &whole(decorated, text), BODY);

    let lines = line_ranges(&paragraph);
    assert_eq!((lines.len(), lines[0].clone()), (1, 0..12));
    let items = drawn(&paragraph);
    assert!(matches!(items[0], DisplayItem::GlyphRun(_)));
    assert_eq!(
        filled_rects(&items),
        [
            (
                Rect::new(Point::new(10.0, 42.0), Size::new(104.224_61, 1.0)),
                COLOURS.ink
            ),
            (
                Rect::new(Point::new(10.0, 33.0), Size::new(104.224_61, 1.0)),
                COLOURS.ink
            ),
        ]
    );
}

#[test]
fn a_highlight_fills_the_line_behind_its_text_before_the_glyphs_are_drawn() {
    let highlight = TextStyle::HIGHLIGHT;
    let text = "plain lit plain";
    let ranges = [StyledRange {
        range: 6..9,
        style: highlight,
    }];
    let paragraph = lay_out(text, &ranges, BODY);

    let items = drawn(&paragraph);
    assert_eq!(
        filled_rects(&items[..1]),
        [(
            Rect::new(Point::new(53.014_65, 20.0), Size::new(13.795_898, 26.0)),
            COLOURS.highlight
        )]
    );
    assert!(
        items[1..]
            .iter()
            .all(|item| matches!(item, DisplayItem::GlyphRun(_)))
    );
}

#[test]
fn a_highlight_that_wraps_fills_each_line_it_covers() {
    let highlight = TextStyle::HIGHLIGHT;
    let paragraph = lay_out(
        SAMPLE,
        &[StyledRange {
            range: 20..40,
            style: highlight,
        }],
        BODY,
    );

    let rects = filled_rects(&drawn(&paragraph));
    assert_eq!(
        rects,
        [
            (
                Rect::new(Point::new(191.081_54, 20.0), Size::new(98.978_516, 26.0)),
                COLOURS.highlight
            ),
            (
                Rect::new(Point::new(10.0, 46.0), Size::new(59.724_12, 26.0)),
                COLOURS.highlight
            ),
        ]
    );
}

#[test]
fn every_style_on_one_stretch_is_drawn() {
    let every = TextStyle::BOLD
        .with(TextStyle::ITALIC)
        .with(TextStyle::UNDERLINE)
        .with(TextStyle::STRIKETHROUGH)
        .with(TextStyle::HIGHLIGHT);
    let text = "All of them";
    let paragraph = lay_out(text, &whole(every, text), BODY);

    let items = drawn(&paragraph);
    let colours: Vec<Colour> = filled_rects(&items)
        .iter()
        .map(|(_, colour)| *colour)
        .collect();
    assert_eq!(colours, [COLOURS.highlight, COLOURS.ink, COLOURS.ink]);
    let DisplayItem::GlyphRun(glyph_run) = &items[1] else {
        panic!("the glyphs follow the highlight");
    };
    assert_eq!(glyph_run.normalized_coords, [0, 8848]);
    assert_eq!(glyph_run.font.bytes().len(), 132_056);
}

#[test]
fn a_selection_drawn_between_the_highlights_and_the_glyphs_covers_the_line_it_selects() {
    let text = "plain lit plain";
    let ranges = [StyledRange {
        range: 6..9,
        style: TextStyle::HIGHLIGHT,
    }];
    let paragraph = lay_out(text, &ranges, BODY);
    let selection_colour = Colour::opaque(200, 220, 250);
    let rects = paragraph.selection_rects(0..15, None, 360.0);

    let mut display_list = DisplayList::new();
    let origin = Point::new(10.0, 20.0);
    paragraph.draw_highlights(origin, COLOURS, &mut display_list);
    for rect in rects {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                rect.size,
            ),
            colour: selection_colour,
        });
    }
    paragraph.draw_over_highlights(origin, COLOURS, &mut display_list);
    let items = display_list.items();
    assert_eq!(
        filled_rects(&items[..2]),
        [
            (
                Rect::new(Point::new(53.014_65, 20.0), Size::new(13.795_898, 26.0)),
                COLOURS.highlight
            ),
            (
                Rect::new(Point::new(10.0, 20.0), Size::new(99.825_195, 26.0)),
                selection_colour
            ),
        ]
    );
    assert!(
        items[2..]
            .iter()
            .all(|item| matches!(item, DisplayItem::GlyphRun(_)))
    );
}

#[test]
fn the_caret_on_a_line_split_by_a_format_sits_where_the_format_starts_and_ends() {
    let text = "plain lit plain";
    let ranges = [StyledRange {
        range: 6..9,
        style: TextStyle::HIGHLIGHT,
    }];
    let paragraph = lay_out(text, &ranges, BODY);

    let highlight_left = 43.014_65;
    let highlight_right = 56.810_547;
    assert_eq!(paragraph.caret_place(CaretOffset::after(0)).x, 0.0);
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(6)).x,
        highlight_left
    );
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(9)).x,
        highlight_right
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(highlight_right, 10.0)),
        CaretOffset::after(9)
    );
}
