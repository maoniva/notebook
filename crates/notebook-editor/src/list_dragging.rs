use std::time::Duration;

use geometry::{Point, Vector, pixels_from_whole, pixels_from_whole_i64, whole_pixels_toward_zero};
use host_contract::HostTime;
use notebook_editing::{LiftedListItem, LoadedRun, lift_list_item};
use notebook_model::{BlockId, Kind, NoteBlock};
use notebook_view::{NotebookView, ViewportAnchor};

use crate::drag_scrolling::{DragScrolling, LIST_DRAG_SCROLL_SPEED};
use crate::interface_model::Action;
use crate::list_drag_lift::{LIST_DRAG_HOLD, LIST_DRAG_HOLD_SLOP, ListDragLift, ListDragPress};
use crate::list_drag_outcomes::{ListDragFrame, ListDragMove, ListDragRelease, MovedBlock};
use crate::list_drag_place::{DragPointer, ListDragPlace, list_drag_place};
use crate::list_drag_scene::ListDragScene;
use crate::list_drag_slides::{
    Slide, block_tops, distance_into_edge, extents, notebook_y, remaining,
};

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

/// A list item dragged with its child blocks, from a press on its list marker until its blocks have slid to their
/// places.
///
/// A press on a list marker arms it, and moving the pointer [`LIST_DRAG_THRESHOLD`] from there lifts the item with
/// its child blocks out of its list, unless the list reaches past the loaded blocks. The lifted blocks follow the
/// pointer, and the other blocks of the list slide over [`LIST_DRAG_SLIDE`] to open a gap where the item would land, or at once
/// where the platform asks for reduced motion,
/// at the indent that moving sideways gives it ([`list_drag_place`]). Near the top or bottom of the viewport, the
/// viewport scrolls ([`LIST_DRAG_SCROLL_EDGE`]). Releasing drops it, as one edit, and cancelling puts it back; either
/// way every block moved then slides from where it was drawn to its place. All of it is timed on the host's clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListDragging {
    state: State,
    reduces_motion: bool,
    seen_height: Option<u32>,
    place_changes: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Pressed {
        item: BlockId,
        at: Point,
        notebook_y: i64,
        lift: ListDragLift,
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
    slide_time: Duration,
    scrolling: DragScrolling,
}

#[derive(Clone, Debug, PartialEq)]
struct Settling {
    drawn: Vec<(BlockId, i64, f32)>,
    keeps_sideways: bool,
    since: HostTime,
    slide_time: Duration,
    starts: Option<Vec<MovedBlock>>,
}

impl ListDragging {
    /// Makes the blocks go to their places at once instead of sliding, when `reduces` is true, as the platform's
    /// preference for reduced motion asks.
    pub const fn reduce_motion(&mut self, reduces: bool) {
        self.reduces_motion = reduces;
    }

    /// Scrolls the viewport near the bottom of the part of it the person sees, `seen_height` from its top, such as
    /// above an on-screen keyboard, in place of near its bottom; `None` sees all of it.
    pub const fn see_viewport_down_to(&mut self, seen_height: Option<u32>) {
        self.seen_height = seen_height;
    }

    const fn slide_time(&self) -> Duration {
        if self.reduces_motion {
            Duration::ZERO
        } else {
            LIST_DRAG_SLIDE
        }
    }

    /// Arms a drag of the list item `press` names, whose list marker the pointer pressed in the viewport of `view`.
    /// Any blocks still sliding from an earlier drag go to their places.
    pub fn press(&mut self, press: ListDragPress, view: &NotebookView) {
        self.state = State::Pressed {
            item: press.item,
            at: press.at,
            notebook_y: notebook_y(press.at, view),
            lift: press.lift,
        };
    }

    /// When a press held on a list marker lifts its item, or `None` while no such hold is down.
    #[must_use]
    pub fn hold_ends_at(&self) -> Option<HostTime> {
        match self.state {
            State::Pressed {
                lift: ListDragLift::ByHolding(since),
                ..
            } => Some(HostTime(since.0 + LIST_DRAG_HOLD)),
            _ => None,
        }
    }

    /// Lifts the item of a press held on its list marker once [`LIST_DRAG_HOLD`] is up at `time`, where it was
    /// pressed. Gives [`Action::LiftListItem`] when it lifted now.
    pub fn lift_when_held(
        &mut self,
        scene: &mut ListDragScene<'_>,
        time: HostTime,
    ) -> Option<Action> {
        let State::Pressed {
            item,
            at,
            notebook_y,
            ..
        } = self.state
        else {
            return None;
        };
        if self.hold_ends_at().is_none_or(|ends_at| time < ends_at) {
            return None;
        }
        self.state = lifted(item, (at.x, notebook_y), scene, self.slide_time())
            .map_or(State::Idle, |lifted| State::Lifted(Box::new(lifted)));
        self.follow(at, scene.view, time);
        self.place_changes = 0;
        self.lifted_item().map(Action::LiftListItem)
    }

    /// How many times the place the lifted item would land at, its gap or its indent, has changed since this was last
    /// asked, or since the item lifted, and starts the count again. A step that changes both, or several gaps at once,
    /// is one change.
    pub const fn take_place_changes(&mut self) -> u32 {
        std::mem::replace(&mut self.place_changes, 0)
    }

    /// The list item lifted, while one is.
    #[must_use]
    pub fn lifted_item(&self) -> Option<BlockId> {
        match &self.state {
            State::Lifted(lifted) => lifted.item.lifted().first().copied(),
            _ => None,
        }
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

    /// Follows the pointer moved to `point` of the viewport at `time`, lifting the pressed item once a press that
    /// lifts by moving is [`LIST_DRAG_THRESHOLD`] from where it pressed. A hold that moves [`LIST_DRAG_HOLD_SLOP`]
    /// before it is up lets go of the press. The drag takes the move while a press is down.
    pub fn move_pointer(
        &mut self,
        point: Point,
        scene: &mut ListDragScene<'_>,
        time: HostTime,
    ) -> ListDragMove {
        match &mut self.state {
            State::Pressed {
                item,
                at,
                notebook_y,
                lift,
            } => {
                let moved = (point.x - at.x).hypot(point.y - at.y);
                if matches!(lift, ListDragLift::ByHolding(_)) {
                    if moved >= LIST_DRAG_HOLD_SLOP {
                        self.state = State::Idle;
                        return ListDragMove::NotTaken;
                    }
                } else if moved >= LIST_DRAG_THRESHOLD {
                    let (item, press_x, press_y) = (*item, at.x, *notebook_y);
                    self.state = lifted(item, (press_x, press_y), scene, self.slide_time())
                        .map_or(State::Idle, |lifted| State::Lifted(Box::new(lifted)));
                    self.follow(point, scene.view, time);
                    self.place_changes = 0;
                    if let Some(item) = self.lifted_item() {
                        return ListDragMove::Lifted(Action::LiftListItem(item));
                    }
                }
                ListDragMove::Taken
            }
            State::Lifted(_) => {
                self.follow(point, scene.view, time);
                ListDragMove::Taken
            }
            State::Idle | State::Settling(_) => ListDragMove::NotTaken,
        }
    }

    /// A viewport anchor where `view` has it now, on a block that dropping the lifted item leaves where it is: the
    /// last laid out block before its list, or else the first after it. Keeping it while the drop is laid out keeps
    /// what is on screen still, but for the blocks of the list. It is `None` while no item is lifted.
    #[must_use]
    pub fn steady_viewport_anchor(&self, view: &NotebookView) -> Option<ViewportAnchor> {
        let State::Lifted(lifted) = &self.state else {
            return None;
        };
        let in_list = |block: BlockId| {
            lifted.item.lifted().contains(&block)
                || lifted.item.others().any(|other| other == block)
        };
        let placed = view.laid_out_blocks();
        let first = placed.iter().position(|placed| in_list(placed.block))?;
        let last = placed.iter().rposition(|placed| in_list(placed.block))?;
        let steady = first
            .checked_sub(1)
            .and_then(|before| placed.get(before))
            .or_else(|| placed.get(last + 1))?;
        view.viewport_anchor_on(steady.block)
    }

    /// Ends the press at `time`, with the blocks of `run` where `view` places them: a press that never lifted is a
    /// click on its list marker, and a lifted item drops where it would land, its blocks sliding from where they were
    /// drawn to their places once the edit is made.
    pub fn release(
        &mut self,
        view: &NotebookView,
        run: LoadedRun<'_>,
        time: HostTime,
    ) -> ListDragRelease {
        match std::mem::take(&mut self.state) {
            State::Pressed { item, .. } => {
                let is_checkbox = NoteBlock::place_in(run.blocks, item).is_some_and(|place| {
                    matches!(run.blocks[place].block.kind(), Kind::Checkbox { .. })
                });
                if is_checkbox {
                    ListDragRelease::Acts(Action::ToggleCheckedAt(item))
                } else {
                    ListDragRelease::ClickedMarker(item)
                }
            }
            State::Lifted(lifted) => {
                let lands_where_it_started = lifted
                    .item
                    .landing_edit(lifted.place.gap, lifted.place.indent)
                    .is_none();
                self.state = State::Settling(settling(&lifted, view, lands_where_it_started, time));
                ListDragRelease::Acts(Action::DropListItem {
                    gap: lifted.place.gap,
                    indent: lifted.place.indent,
                })
            }
            idle_or_settling => {
                self.state = idle_or_settling;
                ListDragRelease::NotPressed
            }
        }
    }

    /// Cancels the drag at `time`, with the blocks where `view` places them, as Escape does: a lifted item goes back, sliding to its place with the blocks of
    /// its list. Gives [`Action::PutBackListItem`] when there was a press to cancel.
    pub fn cancel(&mut self, view: &NotebookView, time: HostTime) -> Option<Action> {
        match std::mem::take(&mut self.state) {
            State::Pressed { .. } => Some(Action::PutBackListItem),
            State::Lifted(lifted) => {
                self.state = State::Settling(settling(&lifted, view, true, time));
                Some(Action::PutBackListItem)
            }
            idle_or_settling => {
                self.state = idle_or_settling;
                None
            }
        }
    }

    /// What the frame at `time` draws, after scrolling the viewport of `view` while the lifted item is near its top or
    /// bottom. A drag whose blocks are no longer laid out stops.
    pub fn frame(&mut self, view: &mut NotebookView, time: HostTime) -> ListDragFrame {
        let viewport_height = view.viewport_height();
        let seen_height = self
            .seen_height
            .map_or(viewport_height, |seen| seen.min(viewport_height));
        match &mut self.state {
            State::Lifted(lifted) => {
                let pointer = lifted.pointer;
                let distance = distance_into_edge(pointer.y, seen_height);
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
                if progress >= settling.slide_time || starts.is_empty() {
                    self.state = State::Idle;
                    return ListDragFrame::default();
                }
                ListDragFrame {
                    moved: starts
                        .iter()
                        .map(|start| MovedBlock {
                            block: start.block,
                            moved_by: Vector::new(
                                remaining(start.moved_by.x, progress, settling.slide_time),
                                remaining(start.moved_by.y, progress, settling.slide_time),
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
        let place = list_drag_place(&lifted.item, &lifted_extents, &other_extents, pointer);
        if (place.gap, place.indent) != (lifted.place.gap, lifted.place.indent) {
            self.place_changes += 1;
        }
        lifted.place = place;
        for (slide, shift) in lifted.slides.iter_mut().zip(&lifted.place.shifts) {
            if slide.to != *shift {
                *slide = Slide {
                    from: slide.at(time),
                    to: *shift,
                    since: time,
                    duration: lifted.slide_time,
                };
            }
        }
    }
}

fn lifted(
    item: BlockId,
    (press_x, press_y): (f32, i64),
    scene: &ListDragScene<'_>,
    slide_time: Duration,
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
            gap: item.origin(),
            indent: item.indent(),
            lift: 0,
            shifts: vec![0; others],
        },
        slides: vec![
            Slide {
                from: 0,
                to: 0,
                since: HostTime::default(),
                duration: slide_time,
            };
            others
        ],
        slide_time,
        scrolling: DragScrolling::new(LIST_DRAG_SCROLL_SPEED),
        item,
    })
}

fn lifted_moves(lifted: &Lifted, time: HostTime) -> Vec<MovedBlock> {
    all_offsets(lifted, time)
        .filter(|moved| moved.moved_by != Vector::new(0.0, 0.0))
        .collect()
}

fn all_offsets(lifted: &Lifted, time: HostTime) -> impl Iterator<Item = MovedBlock> + '_ {
    let others = lifted
        .item
        .others()
        .zip(&lifted.slides)
        .map(move |(block, slide)| MovedBlock {
            block,
            moved_by: Vector::new(0.0, pixels_from_whole_i64(slide.at(time))),
        });
    let lifted_by = Vector::new(
        sideways_move(lifted),
        pixels_from_whole_i64(lifted.place.lift),
    );
    others.chain(lifted.item.lifted().iter().map(move |block| MovedBlock {
        block: *block,
        moved_by: lifted_by,
    }))
}

fn sideways_move(lifted: &Lifted) -> f32 {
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
            let top =
                tops.get(&moved.block)? + i64::from(whole_pixels_toward_zero(moved.moved_by.y));
            Some((moved.block, top, moved.moved_by.x))
        })
        .collect();
    Settling {
        drawn,
        keeps_sideways,
        since: time,
        slide_time: lifted.slide_time,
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
                pixels_from_whole_i64(drawn_top - tops.get(block)?),
            );
            (offset != Vector::new(0.0, 0.0)).then_some(MovedBlock {
                block: *block,
                moved_by: offset,
            })
        })
        .collect()
}
