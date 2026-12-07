use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling};
use host_contract::Frame;

use super::Placing;

/// How a frame draws a row of controls: faded and scaled by the groups around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnRow {
    /// The opacity every fade around the row leaves it at, from 0 for nothing showing to 255.
    pub opacity: u8,
    /// The innermost scaling around the row, its fixed point placed in the app area; [`Scaling::NONE`] when no group
    /// around it scales.
    pub scaling: Scaling,
}

/// How `frame` draws its first row of controls, under the selection or over it, the first rounded rectangle filled in
/// `row_fill` over a shadow in `row_shadow` cast by the same rectangle; `None` when it draws no such row.
#[must_use]
pub fn first_row_drawn(frame: &Frame, row_fill: Colour, row_shadow: Colour) -> Option<DrawnRow> {
    let whole_area = Rect::new(Point::new(0.0, 0.0), frame.size);
    let around = Around {
        placing: Placing::app_area(whole_area),
        scaling: Scaling::NONE,
    };
    [&frame.display_list, &frame.over_selection]
        .into_iter()
        .find_map(|list| find_row(list, around, row_fill, row_shadow))
}

#[derive(Clone, Copy)]
struct Around {
    placing: Placing,
    scaling: Scaling,
}

fn find_row(
    list: &DisplayList,
    around: Around,
    row_fill: Colour,
    row_shadow: Colour,
) -> Option<DrawnRow> {
    let mut shadow_before = None;
    for item in list.items() {
        let found = match item {
            DisplayItem::Clip { items: inner, .. } => find_row(inner, around, row_fill, row_shadow),
            DisplayItem::Group(group) => {
                let scaling = if group.scaling == Scaling::NONE {
                    around.scaling
                } else {
                    Scaling::new(
                        around.placing.point(group.scaling.about),
                        group.scaling.factor,
                    )
                };
                let inner = Around {
                    placing: around.placing.grouped(group),
                    scaling,
                };
                find_row(&group.items, inner, row_fill, row_shadow)
            }
            DisplayItem::FillRoundedRect { rect, colour, .. }
                if *colour == row_fill && shadow_before == Some(*rect) =>
            {
                Some(DrawnRow {
                    opacity: around.placing.opacity,
                    scaling: around.scaling,
                })
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        shadow_before = match item {
            DisplayItem::RoundedRectShadow(shadow) if shadow.colour == row_shadow => {
                Some(shadow.rect)
            }
            _ => None,
        };
    }
    None
}
