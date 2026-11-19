use std::collections::HashMap;
use std::time::Duration;

use geometry::{Point, Vector, pixels_from_whole, whole_pixels_at_most, whole_pixels_toward_zero};
use host_contract::HostTime;
use notebook_editing::{Edit, LiftedListItem, LoadedRun, lift_list_item};
use notebook_model::{BlockId, Indent};
use notebook_view::NotebookView;

use crate::drag_scrolling::DragScrolling;

/// How far outside a list item's list marker a press still takes the marker, in pixels, on every side.
pub const LIST_MARKER_REACH: f32 = 4.0;

/// How far the pointer moves from a press on a list marker before the list item lifts, in pixels.
pub const LIST_DRAG_THRESHOLD: f32 = 4.0;

/// How long a block of the list takes to slide to a new place while a list item is dragged, and to its place once it
/// drops or the drag is cancelled.
pub const LIST_DRAG_SLIDE: Duration = Duration::from_millis(200);

/// How near the top or bottom of the viewport the pointer scrolls it while a list item is dragged, in pixels.
///
/// The band is at most a quarter of the viewport's height. The viewport moves as [`DragScrolling`] moves it for a
/// pointer that far past the band's inner edge.
pub const LIST_DRAG_SCROLL_EDGE: f32 = 44.0;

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
    /// The slot it would land in: how many of the other blocks of its list come before it.
    pub slot: usize,
    /// The indent it would land at.
    pub indent: Indent,
    /// How far below its place the lifted item is drawn, in whole pixels: negative above it.
    pub lift: i64,
    /// How far each other block of the list slides down to open the gap at the slot, in order, in whole pixels:
    /// negative up.
    pub shifts: Vec<i64>,
}

/// Where `item` would land with the pointer at `pointer`, with its blocks and the other blocks of its list where
/// layout places them, `lifted` and `others`, in order.
///
/// The lifted blocks are drawn with their top at the pointer less the grab. The slot is the number of other blocks
/// whose middle is still above the lifted blocks' top, for those before the item's origin, or above their bottom, for
/// those after it. Every indent step the pointer moves sideways is one indent, rounded half away from zero, from the
/// item's own indent, down to 0 and up to the deepest the slot allows. The other blocks between the origin and the
/// slot slide by the item's pitch toward its place: the distance from its top to the top of the block after it, or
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
    let slot = others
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
            if (origin..slot).contains(&index) {
                -pitch
            } else if (slot..origin).contains(&index) {
                pitch
            } else {
                0
            }
        })
        .collect();
    ListDragPlace {
        slot,
        indent: landing_indent(item, slot, pointer),
        lift: top - home_top,
        shifts,
    }
}

fn landing_indent(item: &LiftedListItem, slot: usize, pointer: DragPointer) -> Indent {
    let steps = whole_pixels_toward_zero(
        (pointer.sideways / f32::from(pointer.indent_step.max(1))).round(),
    );
    let wanted = i32::from(item.indent().get()) + steps;
    let deepest = item.deepest_indent_at(slot);
    let depth = u8::try_from(wanted.max(0))
        .unwrap_or(u8::MAX)
        .min(deepest.get());
    Indent::new(depth).expect("an indent no deeper than the deepest allowed")
}

/// A block a frame draws away from the place layout gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovedBlock {
    /// The block.
    pub block: BlockId,
    /// How far right and down of its place it is drawn, in whole pixels.
    pub offset: Vector,
}

/// What a frame draws of a list drag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListDragFrame {
    /// The blocks drawn away from their places, in the order they are drawn: the other blocks of the list, then the
    /// lifted blocks over them.
    pub moved: Vec<MovedBlock>,
    /// The list item lifted, while one is.
    pub lifted_item: Option<BlockId>,
    /// Whether a later frame would draw anything else, so that another frame is wanted.
    pub goes_on: bool,
}

/// What releasing the pointer does to a list drag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListDragRelease {
    /// No list marker was pressed.
    NotPressed,
    /// The list marker of the item was pressed and released without lifting it.
    Clicked(BlockId),
    /// The lifted item dropped: the edit that moves it, or `None` where it lands where it started.
    Dropped(Option<Edit>),
}

/// The blocks and the view a list drag follows the pointer over.
#[derive(Debug)]
pub struct ListDragScene<'a> {
    /// The loaded blocks, which the list item lifts from.
    pub run: LoadedRun<'a>,
    /// The notebook view, which places the blocks and scrolls near its edges.
    pub view: &'a mut NotebookView,
    /// How far right one indent puts a block, in pixels.
    pub indent_step: u16,
}

/// A list item dragged with its child blocks, from a press on its list marker until its blocks have slid to their
/// places.
///
/// A press on a list marker arms it, and moving the pointer [`LIST_DRAG_THRESHOLD`] from there lifts the item with
/// its child blocks out of its list, unless the list reaches past the loaded blocks. The lifted blocks follow the
/// pointer, and the other blocks of the list slide over [`LIST_DRAG_SLIDE`] to open a gap where the item would land,
/// at the indent that moving sideways gives it ([`list_drag_place`]). Near the top or bottom of the viewport, the
/// viewport scrolls ([`LIST_DRAG_SCROLL_EDGE`]). Releasing drops it, as one edit, and cancelling puts it back; either
/// way every block moved then slides from where it was drawn to its place. All of it is timed on the host's clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListDragging {
    state: State,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Pressed {
        item: BlockId,
        at: Point,
        notebook_y: i64,
    },
    Lifted(Box<Lifted>),
    Settling(Settling),
}

#[derive(Clone, Debug, PartialEq)]
struct Lifted {
    item: LiftedListItem,
    grab: i64,
    press_x: f32,
    pointer: Point,
    indent_step: u16,
    place: ListDragPlace,
    slides: Vec<Slide>,
    scrolling: DragScrolling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slide {
    from: i64,
    to: i64,
    since: HostTime,
}

#[derive(Clone, Debug, PartialEq)]
struct Settling {
    drawn: Vec<(BlockId, i64, f32)>,
    keeps_sideways: bool,
    since: HostTime,
    starts: Option<Vec<MovedBlock>>,
}

impl ListDragging {
    /// Arms a drag of the list item `item`, whose list marker the pointer pressed at `point` of the viewport of
    /// `view`. Any blocks still sliding from an earlier drag go to their places.
    pub fn press(&mut self, item: BlockId, point: Point, view: &NotebookView) {
        self.state = State::Pressed {
            item,
            at: point,
            notebook_y: notebook_y(point, view),
        };
    }

    /// Whether a press on a list marker is down, lifted or not, so that the drag takes the pointer's moves and its
    /// release.
    #[must_use]
    pub const fn is_pressed(&self) -> bool {
        matches!(self.state, State::Pressed { .. } | State::Lifted(_))
    }

    /// Whether a list item is lifted.
    #[must_use]
    pub const fn is_lifted(&self) -> bool {
        matches!(self.state, State::Lifted(_))
    }

    /// Whether blocks are drawn away from their places: while an item is lifted, and while blocks slide to their
    /// places after it.
    #[must_use]
    pub const fn moves_blocks(&self) -> bool {
        matches!(self.state, State::Lifted(_) | State::Settling(_))
    }

    /// Follows the pointer moved to `point` of the viewport at `time`, lifting the pressed item once the pointer is
    /// [`LIST_DRAG_THRESHOLD`] from where it pressed. Gives whether the drag takes the move: while a press is down.
    pub fn move_pointer(
        &mut self,
        point: Point,
        scene: &mut ListDragScene<'_>,
        time: HostTime,
    ) -> bool {
        match &mut self.state {
            State::Pressed {
                item,
                at,
                notebook_y,
            } => {
                let moved = Vector::new(point.x - at.x, point.y - at.y);
                if moved.x.hypot(moved.y) >= LIST_DRAG_THRESHOLD {
                    let (item, press_x, press_y) = (*item, at.x, *notebook_y);
                    self.state = lifted(item, (press_x, press_y), scene)
                        .map_or(State::Idle, |lifted| State::Lifted(Box::new(lifted)));
                    self.follow(point, scene.view, time);
                }
                true
            }
            State::Lifted(_) => {
                self.follow(point, scene.view, time);
                true
            }
            State::Idle | State::Settling(_) => false,
        }
    }

    /// Ends the press at `time`, with the blocks where `view` places them: a press that never lifted is a click on its list marker, and a lifted item drops
    /// where it would land, its blocks sliding from where they were drawn to their places once the edit is made.
    pub fn release(&mut self, view: &NotebookView, time: HostTime) -> ListDragRelease {
        match std::mem::take(&mut self.state) {
            State::Pressed { item, .. } => ListDragRelease::Clicked(item),
            State::Lifted(lifted) => {
                let edit = lifted
                    .item
                    .landing_edit(lifted.place.slot, lifted.place.indent);
                self.state = State::Settling(settling(&lifted, view, edit.is_none(), time));
                ListDragRelease::Dropped(edit)
            }
            idle_or_settling => {
                self.state = idle_or_settling;
                ListDragRelease::NotPressed
            }
        }
    }

    /// Cancels the drag at `time`, with the blocks where `view` places them, as Escape does: a lifted item goes back, sliding to its place with the blocks of
    /// its list. Gives whether there was a press to cancel.
    pub fn cancel(&mut self, view: &NotebookView, time: HostTime) -> bool {
        match std::mem::take(&mut self.state) {
            State::Pressed { .. } => true,
            State::Lifted(lifted) => {
                self.state = State::Settling(settling(&lifted, view, true, time));
                true
            }
            idle_or_settling => {
                self.state = idle_or_settling;
                false
            }
        }
    }

    /// What the frame at `time` draws, after scrolling the viewport of `view` while the lifted item is near its top or
    /// bottom. A drag whose blocks are no longer laid out stops.
    pub fn frame(&mut self, view: &mut NotebookView, time: HostTime) -> ListDragFrame {
        match &mut self.state {
            State::Lifted(lifted) => {
                let pointer = lifted.pointer;
                let distance = distance_into_edge(pointer.y, view.viewport_height());
                lifted.scrolling.follow(view, distance, time);
                self.follow(pointer, view, time);
                let State::Lifted(lifted) = &self.state else {
                    return ListDragFrame::default();
                };
                ListDragFrame {
                    moved: lifted_moves(lifted, time),
                    lifted_item: lifted.item.lifted().first().copied(),
                    goes_on: DragScrolling::goes_on(view, distance)
                        || lifted.slides.iter().any(|slide| !slide.is_done(time)),
                }
            }
            State::Settling(settling) => {
                if settling.starts.is_none() {
                    settling.starts = Some(settling_starts(settling, view));
                }
                let starts = settling.starts.as_deref().unwrap_or_default();
                let progress = time.0.saturating_sub(settling.since.0);
                if progress >= LIST_DRAG_SLIDE || starts.is_empty() {
                    self.state = State::Idle;
                    return ListDragFrame::default();
                }
                ListDragFrame {
                    moved: starts
                        .iter()
                        .map(|start| MovedBlock {
                            block: start.block,
                            offset: Vector::new(
                                remaining(start.offset.x, progress),
                                remaining(start.offset.y, progress),
                            ),
                        })
                        .collect(),
                    lifted_item: None,
                    goes_on: true,
                }
            }
            State::Idle | State::Pressed { .. } => ListDragFrame::default(),
        }
    }

    fn follow(&mut self, point: Point, view: &NotebookView, time: HostTime) {
        let State::Lifted(lifted) = &mut self.state else {
            return;
        };
        lifted.pointer = point;
        let Some((lifted_extents, other_extents)) = extents(&lifted.item, view) else {
            self.state = State::Idle;
            return;
        };
        let pointer = DragPointer {
            y: notebook_y(point, view),
            grab: lifted.grab,
            sideways: point.x - lifted.press_x,
            indent_step: lifted.indent_step,
        };
        lifted.place = list_drag_place(&lifted.item, &lifted_extents, &other_extents, pointer);
        for (slide, shift) in lifted.slides.iter_mut().zip(&lifted.place.shifts) {
            if slide.to != *shift {
                *slide = Slide {
                    from: slide.at(time),
                    to: *shift,
                    since: time,
                };
            }
        }
    }
}

fn lifted(
    item: BlockId,
    (press_x, press_y): (f32, i64),
    scene: &ListDragScene<'_>,
) -> Option<Lifted> {
    let item = lift_list_item(scene.run, item)?;
    let (lifted_extents, _) = extents(&item, scene.view)?;
    let others = item.others().len();
    Some(Lifted {
        grab: press_y - lifted_extents.first()?.top,
        press_x,
        pointer: Point::default(),
        indent_step: scene.indent_step,
        place: ListDragPlace {
            slot: item.origin(),
            indent: item.indent(),
            lift: 0,
            shifts: vec![0; others],
        },
        slides: vec![
            Slide {
                from: 0,
                to: 0,
                since: HostTime::default(),
            };
            others
        ],
        scrolling: DragScrolling::default(),
        item,
    })
}

fn extents(
    item: &LiftedListItem,
    view: &NotebookView,
) -> Option<(Vec<BlockExtent>, Vec<BlockExtent>)> {
    let placed: HashMap<BlockId, BlockExtent> = view
        .laid_out_blocks()
        .iter()
        .filter_map(|placed| {
            let top = i64::try_from(placed.block_top).ok()?;
            Some((
                placed.block,
                BlockExtent {
                    top,
                    bottom: top + i64::from(placed.height),
                },
            ))
        })
        .collect();
    let lifted = item
        .lifted()
        .iter()
        .map(|block| placed.get(block).copied())
        .collect::<Option<Vec<_>>>()?;
    let others = item
        .others()
        .map(|block| placed.get(&block).copied())
        .collect::<Option<Vec<_>>>()?;
    Some((lifted, others))
}

fn lifted_moves(lifted: &Lifted, time: HostTime) -> Vec<MovedBlock> {
    all_offsets(lifted, time)
        .filter(|moved| moved.offset != Vector::new(0.0, 0.0))
        .collect()
}

fn all_offsets(lifted: &Lifted, time: HostTime) -> impl Iterator<Item = MovedBlock> + '_ {
    let others = lifted
        .item
        .others()
        .zip(&lifted.slides)
        .map(move |(block, slide)| MovedBlock {
            block,
            offset: Vector::new(0.0, whole(slide.at(time))),
        });
    let lifted_offset = Vector::new(sideways_offset(lifted), whole(lifted.place.lift));
    others.chain(lifted.item.lifted().iter().map(move |block| MovedBlock {
        block: *block,
        offset: lifted_offset,
    }))
}

fn sideways_offset(lifted: &Lifted) -> f32 {
    let steps = i32::from(lifted.place.indent.get()) - i32::from(lifted.item.indent().get());
    pixels_from_whole(steps * i32::from(lifted.indent_step))
}

fn settling(
    lifted: &Lifted,
    view: &NotebookView,
    keeps_sideways: bool,
    time: HostTime,
) -> Settling {
    let tops = block_tops(view);
    let drawn = all_offsets(lifted, time)
        .filter_map(|moved| {
            let top = tops.get(&moved.block)? + i64::from(whole_pixels_toward_zero(moved.offset.y));
            Some((moved.block, top, moved.offset.x))
        })
        .collect();
    Settling {
        drawn,
        keeps_sideways,
        since: time,
        starts: None,
    }
}

fn settling_starts(settling: &Settling, view: &NotebookView) -> Vec<MovedBlock> {
    let tops = block_tops(view);
    settling
        .drawn
        .iter()
        .filter_map(|(block, drawn_top, sideways)| {
            let offset = Vector::new(
                if settling.keeps_sideways {
                    *sideways
                } else {
                    0.0
                },
                whole(drawn_top - tops.get(block)?),
            );
            (offset != Vector::new(0.0, 0.0)).then_some(MovedBlock {
                block: *block,
                offset,
            })
        })
        .collect()
}

fn block_tops(view: &NotebookView) -> HashMap<BlockId, i64> {
    view.laid_out_blocks()
        .iter()
        .filter_map(|placed| Some((placed.block, i64::try_from(placed.block_top).ok()?)))
        .collect()
}

impl Slide {
    fn at(&self, time: HostTime) -> i64 {
        let elapsed = time.0.saturating_sub(self.since.0);
        if elapsed >= LIST_DRAG_SLIDE {
            return self.to;
        }
        let travelled = i128::from(self.to - self.from)
            * i128::try_from(elapsed.as_micros()).unwrap_or(0)
            / i128::try_from(LIST_DRAG_SLIDE.as_micros()).unwrap_or(1);
        self.from + i64::try_from(travelled).unwrap_or(0)
    }

    fn is_done(&self, time: HostTime) -> bool {
        self.from == self.to || time.0.saturating_sub(self.since.0) >= LIST_DRAG_SLIDE
    }
}

fn remaining(start: f32, progress: Duration) -> f32 {
    let left = LIST_DRAG_SLIDE.saturating_sub(progress).as_micros();
    let whole_start = i128::from(whole_pixels_toward_zero(start));
    let now = whole_start * i128::try_from(left).unwrap_or(0)
        / i128::try_from(LIST_DRAG_SLIDE.as_micros()).unwrap_or(1);
    pixels_from_whole(i32::try_from(now).unwrap_or(0))
}

fn notebook_y(point: Point, view: &NotebookView) -> i64 {
    i64::from(whole_pixels_at_most(point.y))
        + i64::try_from(view.viewport_offset()).unwrap_or(i64::MAX)
}

fn whole(pixels: i64) -> f32 {
    pixels_from_whole(i32::try_from(pixels).unwrap_or(0))
}

fn distance_into_edge(y: f32, viewport_height: u32) -> f32 {
    let height = pixels_from_whole(i32::try_from(viewport_height).unwrap_or(i32::MAX));
    let edge = LIST_DRAG_SCROLL_EDGE.min(height / 4.0);
    if y < edge {
        y - edge
    } else if y > height - edge {
        y - (height - edge)
    } else {
        0.0
    }
}
