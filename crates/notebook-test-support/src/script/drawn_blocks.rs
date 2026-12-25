use geometry::Point;
use host_contract::Frame;
use notebook_app::NotebookApp;
use notebook_drawing::glyph_run_label;
use notebook_model::{BlockId, Kind};

use crate::drawn_items::placed_glyph_runs;

/// Where a frame drew each block whose glyph runs it labelled with the block's id, read from those runs alone, the
/// runs a clip hides among them, as the lines of a block partly out of the viewport are.
///
/// A block's runs, its list marker's among them, are all placed from the top left corner of its text: its text's
/// from that corner, and its marker's from a point left of it on the same line. So the corner's y is any run's
/// origin, and its x the rightmost origin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnBlockTexts {
    texts: Vec<DrawnBlockText>,
}

/// One block's text as a frame drew it: the label of its glyph runs and the top left corner of its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnBlockText {
    /// The label the viewport gave the block's glyph runs.
    pub label: u128,
    /// The top left corner of the block's text on screen.
    pub text_corner: Point,
    /// Whether any of its lines show between the top and the bottom of the app area.
    pub shows: bool,
}

/// Where a block's top left corner lies on screen in a frame, or why the frame shows none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlockCorner {
    /// The frame drew the block's glyphs, from which its corner lies here.
    Read(Point),
    /// The block draws no glyphs, being blank or an untouched section break, so its corner is the app's record.
    Recorded(Point),
    /// The block has glyphs, but the frame drew none of them.
    NotDrawn,
}

impl BlockCorner {
    /// The corner, read or recorded, or `None` when the frame did not draw the block.
    pub const fn place(self) -> Option<Point> {
        match self {
            Self::Read(place) | Self::Recorded(place) => Some(place),
            Self::NotDrawn => None,
        }
    }
}

impl DrawnBlockTexts {
    /// The text corners of the blocks `frame` drew, in the order their first runs were drawn.
    pub fn of(frame: &Frame) -> Self {
        let mut texts: Vec<DrawnBlockText> = Vec::new();
        for placed in placed_glyph_runs(frame) {
            let (Some(label), origin) = (placed.label, placed.origin) else {
                continue;
            };
            match texts.iter_mut().find(|drawn| drawn.label == label) {
                Some(drawn) => {
                    drawn.text_corner.x = drawn.text_corner.x.max(origin.x);
                    drawn.shows |= placed.shows;
                }
                None => texts.push(DrawnBlockText {
                    label,
                    text_corner: origin,
                    shows: placed.shows,
                }),
            }
        }
        Self { texts }
    }

    /// The texts of the blocks some of whose lines show in the app area, in the order drawn.
    pub fn texts_that_show(&self) -> impl Iterator<Item = &DrawnBlockText> {
        self.texts.iter().filter(|drawn| drawn.shows)
    }

    /// The top left corner of the text of `block`, or `None` when the frame drew no glyph of it.
    pub fn text_corner(&self, block: BlockId) -> Option<Point> {
        let label = glyph_run_label(block);
        self.texts
            .iter()
            .find(|drawn| drawn.label == label)
            .map(|drawn| drawn.text_corner)
    }

    /// Where `block` lies on screen by its glyphs, its text corner moved back by where its text sits in it, with
    /// `recorded`, the app's record of its corner, standing in for a block that draws no glyphs.
    pub fn corner_of(&self, app: &NotebookApp, block: BlockId, recorded: Point) -> BlockCorner {
        let read = self.text_corner(block).zip(app.block_text_offset(block));
        if let Some((text_corner, text_offset)) = read {
            return BlockCorner::Read(Point::new(
                text_corner.x - text_offset.x,
                text_corner.y - text_offset.y,
            ));
        }
        if draws_no_glyphs(app, block) {
            BlockCorner::Recorded(recorded)
        } else {
            BlockCorner::NotDrawn
        }
    }
}

fn draws_no_glyphs(app: &NotebookApp, block: BlockId) -> bool {
    let Some(note_block) = app.with_loaded_run(|run| run.block(block).cloned()) else {
        return false;
    };
    let block = &note_block.block;
    let marked = matches!(block.kind(), Kind::Bullet | Kind::Dash | Kind::Numbered);
    block.is_section_break() || (block.text().is_empty() && !marked)
}
