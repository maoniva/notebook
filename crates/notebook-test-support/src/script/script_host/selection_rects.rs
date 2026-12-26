use geometry::Rect;
use host_contract::{InputRange, TextInputDocument};

pub fn selection_rects(document: &dyn TextInputDocument) -> Vec<Rect> {
    let selection = document.selection();
    let range = InputRange {
        start: selection.anchor.min(selection.head),
        end: selection.anchor.max(selection.head),
    };
    document
        .line_rects(range)
        .into_iter()
        .map(|line| line.rect)
        .collect()
}
