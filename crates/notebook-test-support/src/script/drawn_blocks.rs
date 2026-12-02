use geometry::Point;
use host_contract::Frame;
use notebook_app::NotebookApp;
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
    text_corners: Vec<(u128, Point)>,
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
        let mut text_corners: Vec<(u128, Point)> = Vec::new();
        for placed in placed_glyph_runs(frame) {
            let (Some(label), origin) = (placed.label, placed.origin) else {
                continue;
            };
            match text_corners.iter_mut().find(|(drawn, _)| *drawn == label) {
                Some((_, corner)) => corner.x = corner.x.max(origin.x),
                None => text_corners.push((label, origin)),
            }
        }
        Self { text_corners }
    }

    /// The labels of the blocks drawn, each with the top left corner of its text, in the order drawn.
    pub fn text_corners(&self) -> &[(u128, Point)] {
        &self.text_corners
    }

    /// The top left corner of the text of `block`, or `None` when the frame drew no glyph of it.
    pub fn text_corner(&self, block: BlockId) -> Option<Point> {
        let label = label_of(block);
        self.text_corners
            .iter()
            .find(|(drawn, _)| *drawn == label)
            .map(|(_, corner)| *corner)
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

/// The label the notebook's drawing gives the glyph runs of `block`.
pub const fn label_of(block: BlockId) -> u128 {
    u128::from_be_bytes(block.id().to_bytes())
}

fn draws_no_glyphs(app: &NotebookApp, block: BlockId) -> bool {
    let Some(note_block) = app.loaded_run().block(block) else {
        return false;
    };
    let block = &note_block.block;
    let marked = matches!(block.kind(), Kind::Bullet | Kind::Numbered);
    block.is_section_break() || (block.text().is_empty() && !marked)
}
