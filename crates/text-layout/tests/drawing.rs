use drawing::{Colour, DisplayItem, DisplayList};
use geometry::Point;
use text_layout::{Fonts, Paragraph, TextColours};

use crate::paragraph::BODY;

const NARROW: u16 = 360;

const INK: TextColours = TextColours {
    ink: Colour::BLACK,
    highlight: Colour::WHITE,
};

fn glyph_runs_of(text: &str, origin: Point) -> Vec<drawing::GlyphRun> {
    let mut fonts = Fonts::bundled();
    let mut display_list = DisplayList::new();
    fonts
        .lay_out_paragraph(Paragraph::plain(text, BODY), NARROW)
        .draw(origin, INK, &mut display_list);
    display_list
        .items()
        .iter()
        .map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => glyph_run.clone(),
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
                panic!("a paragraph draws only glyphs")
            }
        })
        .collect()
}

#[test]
fn a_paragraph_draws_its_glyphs_on_each_line_baseline_from_the_origin() {
    let glyph_runs = glyph_runs_of(
        "Wrap me round. Wrap me round. Wrap me round. Wrap me round.",
        Point::new(10.0, 20.0),
    );
    let baselines: Vec<Vec<f32>> = glyph_runs
        .iter()
        .map(|glyph_run| {
            assert_eq!(
                (glyph_run.origin, glyph_run.font_size),
                (Point::new(10.0, 20.0), 17.0)
            );
            let mut baselines: Vec<f32> =
                glyph_run.glyphs.iter().map(|glyph| glyph.place.y).collect();
            baselines.dedup();
            baselines
        })
        .collect();
    assert_eq!(baselines, [vec![19.0], vec![45.0]]);
    assert_eq!(glyph_runs[0].glyphs[0].place.x, 0.0);
}

#[test]
fn a_character_no_bundled_font_covers_is_drawn_as_glyph_zero_instead_of_from_a_system_font() {
    let glyph_runs = glyph_runs_of("AΩ", Point::default());
    let ids: Vec<u32> = glyph_runs
        .iter()
        .flat_map(|glyph_run| glyph_run.glyphs.iter())
        .map(|glyph| glyph.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], 0);
    assert_eq!(ids[1], 0);
}
