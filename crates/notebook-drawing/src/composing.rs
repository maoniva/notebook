use std::collections::HashMap;
use std::hash::BuildHasher;
use std::ops::Range;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use notebook_model::{BlockId, TextOffset, TextPosition};
use notebook_view::NotebookView;

use crate::block_layout::BlockLayout;
use crate::theme::COMPOSING_UNDERLINES;
use crate::viewport::{ViewportPicture, caret_rect_where_laid_out, drawn_stretch_of_block};

/// A stretch of composing text to underline: one clause, or all of the composing text when it has no clauses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposingUnderline {
    /// The stretch, as UTF-8 byte offsets into the block's text.
    pub text: Range<usize>,
    /// Whether it is the clause being converted, which is underlined heavier.
    pub active: bool,
}

/// Composing text shown in a block: the block, its text as shown, and the stretches to underline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposingText<'a> {
    /// The block the composing text is in.
    pub block: BlockId,
    /// The block's text as it is shown, with the composing text in it.
    pub text: &'a str,
    /// The stretches to underline.
    pub underlines: Vec<ComposingUnderline>,
}

/// The underlines under each stretch of `composing`, one for each line it runs over, from the content origin
/// of `picture`.
///
/// Each is thin, or heavy for the active clause, with a gap at its end so that clauses next to each other read
/// apart. There are none while the viewport of `view` shows none of the block; while it shows some of it, every line has its
/// own.
#[must_use]
pub fn composing_underlines<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    composing: &ComposingText<'_>,
    picture: ViewportPicture,
) -> Vec<Rect> {
    if drawn_stretch_of_block(view, composing.block, picture).is_none() {
        return Vec::new();
    }
    let mut underlines = Vec::new();
    let caret_rect = |byte: usize| {
        let offset = TextOffset::new(composing.text, byte).ok()?;
        caret_rect_where_laid_out(
            view,
            layouts,
            TextPosition::new(composing.block, offset),
            picture,
        )
    };
    for underline in &composing.underlines {
        let thickness = if underline.active {
            COMPOSING_UNDERLINES.heavy
        } else {
            COMPOSING_UNDERLINES.thin
        };
        let boundaries = char_boundaries(composing.text, underline.text.clone());
        let mut line: Option<(Rect, Rect)> = None;
        let mut lines = Vec::new();
        for rect in boundaries.into_iter().filter_map(caret_rect) {
            match line {
                Some((first, _)) if (first.origin.y - rect.origin.y).abs() < 0.5 => {
                    line = Some((first, rect));
                }
                _ => {
                    lines.extend(line);
                    line = Some((rect, rect));
                }
            }
        }
        lines.extend(line);
        for (first, last) in lines {
            let left = first.origin.x;
            let right = last.origin.x - COMPOSING_UNDERLINES.gap_after;
            if right <= left {
                continue;
            }
            let top = first.origin.y + first.size.height - COMPOSING_UNDERLINES.raise - thickness;
            underlines.push(Rect::new(
                Point::new(left, top),
                Size::new(right - left, thickness),
            ));
        }
    }
    underlines
}

/// Draws `underlines`, from [`composing_underlines`], as fills of the ink.
pub fn draw_composing_underlines(
    underlines: &[Rect],
    picture: ViewportPicture,
    display_list: &mut DisplayList,
) {
    for &rect in underlines {
        display_list.push(DisplayItem::FillRect {
            rect,
            colour: picture.theme.ink,
        });
    }
}

fn char_boundaries(text: &str, range: Range<usize>) -> Vec<usize> {
    let end = range.end.min(text.len());
    let start = range.start.min(end);
    let Some(stretch) = text.get(start..end) else {
        return Vec::new();
    };
    stretch
        .char_indices()
        .map(|(byte, _)| start + byte)
        .chain([end])
        .collect()
}
