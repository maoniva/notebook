use crate::geometry::Rect;
use crate::text::Selection;

pub const HEIGHT: f64 = 44.0;
pub const INSET: f64 = 4.0;
pub const SLOT_WIDTHS: [f64; 4] = [48.0, 56.0, 64.0, 96.0];
pub const HANDLE_ROOM: f64 = 16.0;
pub const GAP: f64 = 8.0;
pub const MENU_ROOM: f64 = 56.0;
pub const SIDE: f64 = 12.0;
pub const CARET_ROOM: f64 = HANDLE_ROOM + GAP + HEIGHT + GAP;
pub const LAYER_MARGIN: f64 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pill {
    pub rect: Rect,
    pub slots: [Rect; 4],
    pub side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub top: f64,
    pub bottom: f64,
    pub width: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latch {
    pub selection: Selection,
    pub width: f64,
    pub centre: f64,
    pub top: f64,
    pub side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    pub selection: Selection,
    pub bounds: Rect,
    pub room: Room,
    pub menu: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Key {
    pub selection: Selection,
    pub edits: u64,
    pub inset_top: f64,
    pub inset_bottom: f64,
    pub width: f64,
    pub menu: Option<(i64, i64, i64, i64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub bold_on: bool,
    pub pressed: Option<usize>,
    pub debug: bool,
}

#[derive(Debug, Default)]
pub struct PillState {
    pub visible: bool,
    pub look: Look,
    pub placed: Option<(Key, Pill)>,
    pub latch: Option<Latch>,
    pub menu: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    top: f64,
    side: Side,
}

pub fn width() -> f64 {
    SLOT_WIDTHS.iter().sum::<f64>() + 2.0 * INSET
}

pub fn same_key(was: Selection, now: Selection) -> bool {
    if was.anchor == now.anchor && was.focus == now.focus {
        return true;
    }
    let caret = |selection: Selection| selection.anchor == selection.focus;
    if caret(now) {
        return false;
    }
    let (was_range, now_range) = (was.range(), now.range());
    was.anchor == now.anchor || (!caret(was) && was_range.start < now_range.end && now_range.start < was_range.end)
}

fn overlaps(menu: Option<Rect>, bar: Rect) -> bool {
    menu.is_some_and(|menu| menu.x < bar.x + bar.width && bar.x < menu.x + menu.width && menu.y < bar.max_y() && bar.y < menu.max_y())
}

struct Fit {
    room: Room,
    menu: Option<Rect>,
    left: f64,
}

impl Fit {
    fn fits(&self, spot: Spot) -> bool {
        let bar = Rect {
            x: self.left,
            y: spot.top,
            width: width(),
            height: HEIGHT,
        };
        spot.top >= self.room.top + GAP && spot.top + HEIGHT <= self.room.bottom - GAP && !overlaps(self.menu, bar)
    }
}

fn candidates(request: &Request) -> Vec<Spot> {
    let rect = request.bounds;
    let range = request.selection.anchor != request.selection.focus;
    let menu_below = range;
    let below = rect.max_y() + HANDLE_ROOM + GAP + if menu_below { MENU_ROOM } else { 0.0 };
    let above = rect.y - GAP - HEIGHT - if range { MENU_ROOM } else { 0.0 };
    let mut spots = vec![Spot {
        top: below,
        side: Side::Below,
    }];
    if let Some(menu) = request.menu {
        spots.push(Spot {
            top: below.max(menu.max_y() + GAP),
            side: Side::Below,
        });
    }
    spots.push(Spot {
        top: above,
        side: Side::Above,
    });
    if let Some(menu) = request.menu {
        spots.push(Spot {
            top: above.min(menu.y - GAP - HEIGHT),
            side: Side::Above,
        });
    }
    spots
}

fn clear_of_text(request: &Request, spot: Spot) -> Spot {
    let rect = request.bounds;
    let range = request.selection.anchor != request.selection.focus;
    let top = match spot.side {
        Side::Below => spot.top.max(rect.max_y() + if range { HANDLE_ROOM } else { 0.0 }),
        Side::Above => spot.top.min(rect.y - HEIGHT),
    };
    Spot { top, ..spot }
}

pub fn place(request: &Request, latch: Option<Latch>) -> (Pill, Latch) {
    let kept = latch.filter(|latch| latch.width == request.room.width && same_key(latch.selection, request.selection));
    let centre = kept.map_or(request.bounds.x + request.bounds.width / 2.0, |latch| latch.centre);
    let total = width();
    let left = (centre - total / 2.0).min(request.room.width - SIDE - total).max(SIDE);
    let fit = Fit {
        room: request.room,
        menu: request.menu,
        left,
    };
    let latched = kept
        .map(|latch| clear_of_text(request, Spot { top: latch.top, side: latch.side }))
        .filter(|spot| fit.fits(*spot));
    let spot = latched.unwrap_or_else(|| {
        let spots = candidates(request);
        let side = kept.map(|latch| latch.side);
        let fitting: Vec<Spot> = spots.iter().copied().filter(|spot| fit.fits(*spot)).collect();
        fitting
            .iter()
            .find(|spot| Some(spot.side) == side)
            .or(fitting.first())
            .copied()
            .unwrap_or(Spot {
                top: spots[0].top.min(request.room.bottom - GAP - HEIGHT).max(request.room.top + GAP),
                side: Side::Below,
            })
    });
    let pill = build(left, spot.top, spot.side);
    let latch = Latch {
        selection: request.selection,
        width: request.room.width,
        centre,
        top: spot.top,
        side: spot.side,
    };
    (pill, latch)
}

fn build(x: f64, y: f64, side: Side) -> Pill {
    let rect = Rect {
        x,
        y,
        width: width(),
        height: HEIGHT,
    };
    let mut slots = [Rect::default(); 4];
    let mut left = x + INSET;
    for (slot, slot_width) in slots.iter_mut().zip(SLOT_WIDTHS) {
        *slot = Rect {
            x: left,
            y: y + INSET,
            width: slot_width,
            height: HEIGHT - 2.0 * INSET,
        };
        left += slot_width;
    }
    Pill { rect, slots, side }
}

pub fn layer_pixels(scale: f64) -> (u32, u32) {
    let side = |points: f64| ((points + 2.0 * LAYER_MARGIN) * scale).ceil() as u32 + 1;
    (side(width()), side(HEIGHT))
}

pub fn layer_frame(rect: Rect, scale: f64) -> Rect {
    let (width, height) = layer_pixels(scale);
    Rect {
        x: ((rect.x - LAYER_MARGIN) * scale).floor() / scale,
        y: ((rect.y - LAYER_MARGIN) * scale).floor() / scale,
        width: f64::from(width) / scale,
        height: f64::from(height) / scale,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub offset: f64,
    pub height: f64,
    pub inset_top: f64,
    pub inset_bottom: f64,
    pub content: f64,
}

pub const REVEAL_MARGIN: f64 = 8.0;

pub fn reveal(caret: Rect, view: View) -> f64 {
    let visible_bottom = view.offset + view.height - view.inset_bottom;
    let visible_top = view.offset + view.inset_top;
    let target = if caret.max_y() + CARET_ROOM > visible_bottom {
        view.offset + caret.max_y() + CARET_ROOM - visible_bottom
    } else if caret.y - REVEAL_MARGIN < visible_top {
        view.offset - (visible_top - (caret.y - REVEAL_MARGIN))
    } else {
        return view.offset;
    };
    let lowest = -view.inset_top;
    let highest = (view.content - view.height + view.inset_bottom).max(lowest);
    target.clamp(lowest, highest)
}

#[cfg(test)]
mod tests;
