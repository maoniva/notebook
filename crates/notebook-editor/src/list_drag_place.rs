use geometry::whole_pixels_toward_zero;
use notebook_editing::LiftedListItem;
use notebook_model::Indent;

/// Where a block lies in the notebook view as layout places it, in whole pixels from the notebook view's top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockExtent {
    /// Its block top.
    pub top: i64,
    /// Its bottom: its block top and its height.
    pub bottom: i64,
}

/// The pointer while a list item is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragPointer {
    /// How far the pointer is from the top of the notebook view, in whole pixels.
    pub y: i64,
    /// How far below the lifted item's block top the pointer was when it lifted, in whole pixels.
    pub grab: i64,
    /// How far right of where it pressed the pointer is, in pixels: negative to the left.
    pub sideways: f32,
    /// How far right one indent puts a block, in pixels.
    pub indent_step: u16,
}

/// Where a lifted list item would land with the pointer where it is, and how its list makes room there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListDragPlace {
    /// The gap it would land in: how many of the other blocks of its list come before it.
    pub gap: usize,
    /// The indent it would land at.
    pub indent: Indent,
    /// How far below its place the lifted item is drawn, in whole pixels: negative above it.
    pub lift: i64,
    /// How far each other block of the list slides down to open the gap, in order, in whole pixels:
    /// negative up.
    pub shifts: Vec<i64>,
}

impl ListDragPlace {
    /// Whether the item would land in the same gap and at the same indent as at `other`.
    #[must_use]
    pub fn lands_as(&self, other: &Self) -> bool {
        (self.gap, self.indent) == (other.gap, other.indent)
    }
}

/// Where `item` would land with the pointer at `pointer`, with its blocks and the other blocks of its list where
/// layout places them, `lifted` and `others`, in order.
///
/// The lifted blocks are drawn with their top at the pointer less the grab. The gap is the number of other blocks
/// whose middle is still above the lifted blocks' top, for those before the item's origin, or above their bottom, for
/// those after it. Every indent step the pointer moves sideways is one indent, rounded half away from zero, from the
/// item's own indent, down to 0 and up to the deepest the gap allows. The other blocks between the origin and the
/// gap slide by the item's pitch toward its place: the distance from its top to the top of the block after it, or
/// from the bottom of the block before it to its own bottom at the end of the list.
#[must_use]
pub fn list_drag_place(
    item: &LiftedListItem,
    lifted: &[BlockExtent],
    others: &[BlockExtent],
    pointer: DragPointer,
) -> ListDragPlace {
    let home_top = lifted.first().map_or(0, |extent| extent.top);
    let home_bottom = lifted
        .iter()
        .map(|extent| extent.bottom)
        .max()
        .unwrap_or(home_top);
    let origin = item.origin();
    let top = pointer.y - pointer.grab;
    let bottom = top + home_bottom - home_top;
    let gap = others
        .iter()
        .enumerate()
        .position(|(index, other)| {
            other.top + other.bottom >= 2 * if index < origin { top } else { bottom }
        })
        .unwrap_or(others.len());
    let pitch = match (others.get(origin), origin.checked_sub(1)) {
        (Some(next), _) => next.top - home_top,
        (None, Some(before)) => home_bottom - others[before].bottom,
        (None, None) => 0,
    };
    let shifts = (0..others.len())
        .map(|index| {
            if (origin..gap).contains(&index) {
                -pitch
            } else if (gap..origin).contains(&index) {
                pitch
            } else {
                0
            }
        })
        .collect();
    ListDragPlace {
        gap,
        indent: landing_indent(item, gap, pointer),
        lift: top - home_top,
        shifts,
    }
}

fn landing_indent(item: &LiftedListItem, gap: usize, pointer: DragPointer) -> Indent {
    let steps = whole_pixels_toward_zero(
        (pointer.sideways / f32::from(pointer.indent_step.max(1))).round(),
    );
    let wanted = i32::from(item.indent().get()) + steps;
    let deepest = item.deepest_indent_at(gap);
    let depth = u8::try_from(wanted.max(0))
        .unwrap_or(u8::MAX)
        .min(deepest.get());
    Indent::new(depth).expect("an indent no deeper than the deepest allowed")
}
