use std::fmt;

use geometry::{Insets, Point, Rect, Size};
use host_contract::PointerKind;
use interface_kit::ControlSizes;
use notebook_model::{BlockId, Selection, TextPosition, TextSelection};

/// The part of the app area the toolbar may use: its size, the parts the platform covers and the on-screen
/// keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarRoom {
    /// The size of the app area.
    pub area: Size,
    /// How far in from each edge the platform covers the app area.
    pub covered: Insets,
    /// The part an on-screen keyboard covers, if one shows.
    pub keyboard: Option<Rect>,
}

impl ToolbarRoom {
    /// The part of the app area outside the covered parts and above the keyboard.
    #[must_use]
    pub fn uncovered(&self) -> Rect {
        let floor = (self.area.height - self.covered.bottom).min(
            self.keyboard
                .map_or(f32::INFINITY, |keyboard| keyboard.origin.y),
        );
        Rect::new(
            Point::new(self.covered.left, self.covered.top),
            Size::new(
                self.area.width - self.covered.left - self.covered.right,
                (floor - self.covered.top).max(0.0),
            ),
        )
    }
}

/// The selection the toolbar floats beside, with what the placement needs to know of the notebook view.
#[derive(Clone, Copy)]
pub struct SelectionOnScreen<'a> {
    /// The selection.
    pub selection: TextSelection,
    /// The rectangle around the selection's text, in the app area.
    pub rect: Rect,
    /// Where a laid out block's top is, in the app area, or `None` for a block that is not laid out.
    pub block_top: &'a dyn Fn(BlockId) -> Option<f32>,
    /// Whether the first text position comes before the second in notebook order.
    pub comes_before: &'a dyn Fn(TextPosition, TextPosition) -> bool,
}

impl fmt::Debug for SelectionOnScreen<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SelectionOnScreen")
            .field("selection", &self.selection)
            .field("rect", &self.rect)
            .finish_non_exhaustive()
    }
}

/// What the toolbar is placed from.
#[derive(Clone, Copy, Debug)]
pub struct PlacementInput<'a> {
    pointer: PointerKind,
    selection: SelectionOnScreen<'a>,
    room: ToolbarRoom,
    toolbar: Size,
}

/// What the toolbar is placed from: the pointer the interface is sized for, the selection, the room it has and
/// its own size.
#[must_use]
pub const fn placement_input(
    pointer: PointerKind,
    selection: SelectionOnScreen<'_>,
    room: ToolbarRoom,
    toolbar: Size,
) -> PlacementInput<'_> {
    PlacementInput {
        pointer,
        selection,
        room,
        toolbar,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    top: f32,
    side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct KeptPlace {
    selection: TextSelection,
    area_width: f32,
    centre: f32,
    side: Side,
    block: BlockId,
    below_block_top: f32,
}

/// Where the toolbar floats, kept from one frame to the next so that it stays still while the person formats.
///
/// The toolbar keeps the place it was first placed: while the selection stays the same, keeps its selection
/// anchor, overlaps the one before or grows from the caret it was, the toolbar keeps its centre, its side and its
/// distance from the top of the block it was placed by. So a format, a kind or an indent that reflows the block
/// leaves it where it is, and a move of the viewport the app makes carries it with its block. It moves only when
/// its place no longer fits the room, or the selection would cover it, and is placed afresh for a selection
/// elsewhere, a narrower or wider app area, or a block that is no longer laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolbarPlacement {
    kept: Option<KeptPlace>,
}

/// A bar to be placed beside a selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarToPlace {
    /// The selection, which may be a note date.
    pub selection: Selection,
    /// The bar's width and height.
    pub size: Size,
}

/// Where a bar placed beside a selection lies in the app area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedBar {
    /// Its top left corner.
    pub top_left: Point,
    /// The point beside the selection that it grows from.
    pub grows_from: Point,
}

impl ToolbarPlacement {
    /// Places a bar for `input` as [`Self::place`] does, and gives the point it grows from too.
    pub fn place_bar(&mut self, input: &PlacementInput<'_>) -> Option<PlacedBar> {
        let top_left = self.place(input)?;
        let bar = Rect::new(top_left, input.toolbar);
        Some(PlacedBar {
            top_left,
            grows_from: toolbar_grows_from(bar, input.selection.rect),
        })
    }

    /// Places the toolbar for `input`, and gives its top left corner, at whole pixels, or `None` when it does not fit inside the
    /// room, outside the covered parts and off the keyboard.
    ///
    /// With a mouse it floats 8 pixels above the selection when that fits, and below it otherwise, centred on it and
    /// kept 12 from the room's sides. With a finger it spans the room 16 in from its sides, and floats 15 above the
    /// selection when that fits below the covered top, and 15 below it otherwise, as the edit menu of iOS keeps 15
    /// from the selection (`docs/research/ios-edit-menu-placement.md`).
    pub fn place(&mut self, input: &PlacementInput<'_>) -> Option<Point> {
        let room = Room::of(input);
        let rect = input.selection.rect;
        if input.pointer == PointerKind::Finger
            && (rect.origin.y + rect.size.height < room.top || rect.origin.y > room.floor)
        {
            self.kept = None;
            return None;
        }
        let kept = self.kept_place(input);
        let centre = kept.map_or(rect.origin.x + rect.size.width / 2.0, |(kept, _)| {
            kept.centre
        });
        let left = room.clamp_left(centre - input.toolbar.width / 2.0).floor();
        let side = kept.map(|(kept, _)| kept.side);
        let spot = kept
            .map(|(kept, block_top)| {
                room.clear_of_text(Spot {
                    top: block_top + kept.below_block_top,
                    side: kept.side,
                })
            })
            .filter(|spot| room.fits(*spot))
            .unwrap_or_else(|| match input.pointer {
                PointerKind::Finger => room.for_finger(),
                PointerKind::Mouse | PointerKind::Pen => room.for_mouse(side),
            });
        let reference = kept.map_or_else(
            || {
                let block = input.selection.selection.anchor.block;
                (input.selection.block_top)(block).map(|top| (block, top))
            },
            |(kept, block_top)| Some((kept.block, block_top)),
        );
        self.kept = reference.map(|(block, block_top)| KeptPlace {
            selection: input.selection.selection,
            area_width: input.room.area.width,
            centre,
            side: spot.side,
            block,
            below_block_top: spot.top - block_top,
        });
        room.fits(spot)
            .then_some(Point::new(left, spot.top.floor()))
    }

    /// Lets go of where the toolbar was, so that it is placed afresh when it shows again.
    pub const fn forget(&mut self) {
        self.kept = None;
    }

    /// Keeps the place the toolbar has for `selection` as well, as when the keyboard moves the caret while it floats it
    /// and the toolbar stays where it is, as iOS's edit menu does.
    pub const fn carry_to(&mut self, selection: TextSelection) {
        if let Some(kept) = self.kept.as_mut() {
            kept.selection = selection;
        }
    }

    fn kept_place(&self, input: &PlacementInput<'_>) -> Option<(KeptPlace, f32)> {
        let kept = self.kept?;
        let selection = input.selection;
        let continued = (kept.area_width - input.room.area.width).abs() < f32::EPSILON
            && selection_keeps_toolbar_place(
                kept.selection,
                selection.selection,
                selection.comes_before,
            );
        if !continued {
            return None;
        }
        Some((kept, (selection.block_top)(kept.block)?))
    }
}

/// Whether the toolbar placed for the selection `was` keeps its place for the selection `now`: when they are the
/// same, or `now` holds characters and keeps the selection anchor of `was` or overlaps it.
#[must_use]
pub fn selection_keeps_toolbar_place(
    was: TextSelection,
    now: TextSelection,
    comes_before: &dyn Fn(TextPosition, TextPosition) -> bool,
) -> bool {
    if was == now {
        return true;
    }
    if now.is_caret() {
        return false;
    }
    let in_order = |selection: TextSelection| {
        if comes_before(selection.head, selection.anchor) {
            (selection.head, selection.anchor)
        } else {
            (selection.anchor, selection.head)
        }
    };
    let (was_start, was_end) = in_order(was);
    let (now_start, now_end) = in_order(now);
    was.anchor == now.anchor
        || (!was.is_caret() && comes_before(was_start, now_end) && comes_before(now_start, was_end))
}

/// How far below a caret's line a toolbar of size `toolbar`, pressed with `pointer`, reaches when it floats under
/// the caret, in pixels: a gap and its height.
#[must_use]
pub fn toolbar_reach_below_caret(toolbar: Size, pointer: PointerKind) -> f32 {
    f32::from(ControlSizes::for_pointer(pointer).selection_gap) + toolbar.height
}

/// How wide a toolbar pressed with `pointer` may be in `room`: the part not covered, less the room kept at each side.
#[must_use]
pub fn width_for_toolbar(room: &ToolbarRoom, pointer: PointerKind) -> f32 {
    let edge_room = f32::from(ControlSizes::for_pointer(pointer).bar_edge_room);
    edge_room.mul_add(-2.0, room.uncovered().size.width)
}

struct Room {
    gap: f32,
    rect: Rect,
    toolbar: Size,
    top: f32,
    floor: f32,
    left: f32,
    right: f32,
}

impl Room {
    fn of(input: &PlacementInput<'_>) -> Self {
        let room = input.room;
        let keyboard_top = room
            .keyboard
            .map_or(f32::INFINITY, |keyboard| keyboard.origin.y);
        let sizes = ControlSizes::for_pointer(input.pointer);
        let edge = f32::from(sizes.bar_edge_room);
        Self {
            gap: f32::from(sizes.selection_gap),
            rect: input.selection.rect,
            toolbar: input.toolbar,
            top: room.covered.top,
            floor: (room.area.height - room.covered.bottom).min(keyboard_top),
            left: room.covered.left + edge,
            right: room.area.width - room.covered.right - edge,
        }
    }

    fn clamp_left(&self, left: f32) -> f32 {
        left.min(self.right - self.toolbar.width).max(self.left)
    }

    fn fits(&self, spot: Spot) -> bool {
        spot.top >= self.top && spot.top + self.toolbar.height <= self.floor
    }

    fn rect_bottom(&self) -> f32 {
        self.rect.origin.y + self.rect.size.height
    }

    fn for_mouse(&self, side: Option<Side>) -> Spot {
        let above = Spot {
            top: self.rect.origin.y - self.gap - self.toolbar.height,
            side: Side::Above,
        };
        let below = Spot {
            top: self.rect_bottom() + self.gap,
            side: Side::Below,
        };
        [below, above]
            .into_iter()
            .find(|spot| Some(spot.side) == side && self.fits(*spot))
            .unwrap_or_else(|| {
                if above.top >= self.top {
                    above
                } else {
                    Spot {
                        top: below.top.min(self.floor - self.toolbar.height),
                        side: Side::Below,
                    }
                }
            })
    }

    fn for_finger(&self) -> Spot {
        let reach = self.toolbar.height + self.gap;
        let selection_top = self.rect.origin.y;
        let spot = if selection_top - self.top >= reach {
            Spot {
                top: selection_top - reach,
                side: Side::Above,
            }
        } else {
            Spot {
                top: self.rect_bottom() + self.gap,
                side: Side::Below,
            }
        };
        Spot {
            top: spot.top.min(self.floor - self.toolbar.height).max(self.top),
            ..spot
        }
    }

    fn clear_of_text(&self, spot: Spot) -> Spot {
        let top = match spot.side {
            Side::Below => spot.top.max(self.rect_bottom()),
            Side::Above => spot.top.min(self.rect.origin.y - self.toolbar.height),
        };
        Spot { top, ..spot }
    }
}

/// The point a toolbar placed at `toolbar` beside the selection at `selection` grows in from and shrinks back into.
///
/// As the edit menu of iOS grows from the point of its edge nearest the selection
/// (`docs/research/ios-edit-menu-animation.md`), it lies on the edge that faces the selection, the bottom edge of a
/// toolbar above it and the top edge of one below it, across from the selection's middle, kept within the toolbar's
/// ends.
#[must_use]
pub fn toolbar_grows_from(toolbar: Rect, selection: Rect) -> Point {
    let toolbar_middle = toolbar.origin.y + toolbar.size.height / 2.0;
    let selection_middle = selection.origin.y + selection.size.height / 2.0;
    let y = if toolbar_middle < selection_middle {
        toolbar.origin.y + toolbar.size.height
    } else {
        toolbar.origin.y
    };
    let x = (selection.origin.x + selection.size.width / 2.0)
        .clamp(toolbar.origin.x, toolbar.origin.x + toolbar.size.width);
    Point::new(x, y)
}
