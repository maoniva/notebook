use geometry::Point;

use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// The expectations about where a list drag draws blocks, read beside the other steps.
pub const LIST_DRAG_STEPS: &[(&str, ReadStep)] = &[
    ("expect blocks drawn at", read_blocks_drawn_at),
    ("expect lifted item drawn at", |values| {
        let x = values.number("an x in pixels")?;
        let y = values.number("a y in pixels")?;
        Ok(Step::ExpectLiftedItemDrawnAt(Some(Point::new(x, y))))
    }),
    ("expect no lifted item", |_| {
        Ok(Step::ExpectLiftedItemDrawnAt(None))
    }),
];

fn read_blocks_drawn_at(values: &mut Values) -> Result<Step, String> {
    let mut tops = vec![values.number("a y in pixels")?];
    while !values.rest_is_empty() {
        tops.push(values.number("a y in pixels")?);
    }
    Ok(Step::ExpectBlocksDrawnAt(tops))
}
