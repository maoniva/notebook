use geometry::{Point, Vector, whole_pixels_at_most, whole_pixels_covering};
use host_contract::{
    EventOutcome, Haptic, HostRequest, HostTime, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, PointerShape, ScrollerMove,
};
use notebook_drawing::Typography;
use notebook_editor::{
    Action, LIST_MARKER_REACH, ListDragFrame, ListDragLift, ListDragMove, ListDragPress,
    ListDragRelease, ListDragScene, ListDragging, list_marker_hit_area,
};
use notebook_model::BlockId;

use super::NotebookShell;

#[derive(Clone, Debug, Default)]
pub(super) struct ListDrag {
    pub(super) dragging: ListDragging,
    pointer: Option<PointerId>,
    pub(super) frame: ListDragFrame,
}

impl NotebookShell {
    pub(super) fn list_drag_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        let primary = pointer.button == Some(PointerButton::Primary);
        let pressed = self.list_drag.dragging.is_pressed();
        let own = pressed && self.list_drag.pointer == Some(pointer.pointer);
        match pointer.phase {
            PointerPhase::Down if primary && pressed && !own => Some(self.cancel_list_drag(time)),
            PointerPhase::Down if primary => {
                let item = self.list_marker_at(pointer.position, pointer.kind)?;
                self.press_list_marker(item, pointer, time);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Enter | PointerPhase::Move if own => {
                if self.move_list_drag(pointer.position, time) {
                    Some(EventOutcome::Handled)
                } else {
                    self.wakes.list_drag_hold = None;
                    Some(EventOutcome::Ignored)
                }
            }
            PointerPhase::Enter | PointerPhase::Move
                if pointer.kind == PointerKind::Mouse
                    && !self.pointer_selecting.is_pressed()
                    && self
                        .list_marker_at(pointer.position, pointer.kind)
                        .is_some() =>
            {
                self.ask_for_pointer_shape(PointerShape::Grab);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Up if primary && own => {
                self.wakes.list_drag_hold = None;
                self.release_list_drag(pointer.position, time);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Cancel if own => Some(self.cancel_list_drag(time)),
            _ => None,
        }
    }

    fn press_list_marker(&mut self, item: BlockId, pointer: &PointerEvent, time: HostTime) {
        self.end_composition_for_own_change();
        let Some(view) = self.view.as_ref() else {
            return;
        };
        let lift = ListDragLift::for_pointer(pointer.kind, time);
        self.list_drag.dragging.press(
            ListDragPress {
                item,
                at: pointer.position,
                lift,
            },
            view,
        );
        self.list_drag.pointer = Some(pointer.pointer);
        self.wakes.list_drag_hold = self.list_drag.dragging.hold_ends_at();
    }

    pub(super) fn lift_held_list_item(&mut self, time: HostTime) -> bool {
        let indent_step = Typography::at_text_size(self.text_size.in_effect).indent_step;
        let run = self.library.loaded_run();
        let Some(view) = self.view.as_mut() else {
            return false;
        };
        let mut scene = ListDragScene {
            run,
            view,
            indent_step,
        };
        let Some(lifted) = self.list_drag.dragging.lift_when_held(&mut scene, time) else {
            return false;
        };
        self.apply_action(lifted, time);
        self.play_lift_haptic();
        self.requests.push(HostRequest::Frame);
        true
    }

    fn play_lift_haptic(&mut self) {
        self.list_drag.dragging.take_place_changes();
        self.play_haptic(Haptic::Lifted);
    }

    fn play_list_drag_place_changes(&mut self) {
        for _ in 0..self.list_drag.dragging.take_place_changes() {
            self.play_haptic(Haptic::PlaceChanged);
        }
    }

    pub(super) fn cancel_list_drag(&mut self, time: HostTime) -> EventOutcome {
        self.wakes.list_drag_hold = None;
        let Some(view) = self.view.as_ref() else {
            return EventOutcome::Ignored;
        };
        let Some(put_back) = self.list_drag.dragging.cancel(view, time) else {
            return EventOutcome::Ignored;
        };
        self.apply_action(put_back, time);
        self.ask_for_pointer_shape(PointerShape::Arrow);
        self.requests.push(HostRequest::Frame);
        EventOutcome::Handled
    }

    pub(super) fn advance_list_drag(&mut self, time: HostTime) {
        self.list_drag.dragging.reduce_motion(
            self.host_state
                .as_ref()
                .is_some_and(|state| state.preferences.reduce_motion),
        );
        let keyboard_top = self
            .host_state
            .as_ref()
            .and_then(|state| state.area.keyboard)
            .map(|keyboard| u32::try_from(whole_pixels_at_most(keyboard.origin.y)).unwrap_or(0));
        self.list_drag.dragging.see_viewport_down_to(keyboard_top);
        let Some(view) = self.view.as_mut() else {
            self.list_drag.frame = ListDragFrame::default();
            return;
        };
        let viewport_offset = view.viewport_offset();
        let frame = self.list_drag.dragging.frame(view, time);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move = Some(ScrollerMove::Animate);
        }
        self.play_list_drag_place_changes();
        self.put_back_list_item_the_drag_let_go_of(time);
        if frame.goes_on {
            self.requests.push(HostRequest::Frame);
        }
        self.list_drag.frame = frame;
    }

    /// Where the frame drew the list item lifted by a list drag, as the top left corner of its first block in the app
    /// area, or `None` when no list item is lifted.
    ///
    /// A frame holds the lifted blocks as glyphs, so this is how a script sees where the lifted item is drawn.
    #[must_use]
    pub const fn lifted_item_drawn_at(&self) -> Option<Point> {
        self.last_frame.lifted_item
    }

    /// Where the last frame drew each block it drew, as its top left corner in the app area, in notebook order.
    ///
    /// A list drag draws blocks away from their block tops, so this is how a script sees where they were drawn.
    #[must_use]
    pub fn blocks_drawn_at(&self) -> &[(BlockId, Point)] {
        &self.last_frame.blocks_at
    }

    pub(super) fn list_marker_at(&self, point: Point, pointer: PointerKind) -> Option<BlockId> {
        let placing = self.placing_caret()?;
        let notebook_y = placing.notebook_y(point);
        let reach = u64::from(whole_pixels_covering(LIST_MARKER_REACH));
        [notebook_y, notebook_y + reach]
            .into_iter()
            .filter_map(|y| placing.block_at(y))
            .find_map(|placed| {
                let layout = self.layouts.get(&placed.block)?;
                let area = list_marker_hit_area(
                    layout.list_marker_rect()?,
                    f32::from(layout.text_left()),
                    pointer,
                );
                let in_block = placing.point_in_block(placed, point);
                let within =
                    |start: f32, length: f32, at: f32| (start..=start + length).contains(&at);
                (within(area.origin.x, area.size.width, in_block.x)
                    && within(area.origin.y, area.size.height, in_block.y))
                .then_some(placed.block)
            })
    }

    fn move_list_drag(&mut self, point: Point, time: HostTime) -> bool {
        let was_lifted = self.list_drag.dragging.is_lifted();
        self.list_drag.dragging.reduce_motion(
            self.host_state
                .as_ref()
                .is_some_and(|state| state.preferences.reduce_motion),
        );
        let indent_step = Typography::at_text_size(self.text_size.in_effect).indent_step;
        let run = self.library.loaded_run();
        let Some(view) = self.view.as_mut() else {
            return false;
        };
        let mut scene = ListDragScene {
            run,
            view,
            indent_step,
        };
        let moved = self
            .list_drag
            .dragging
            .move_pointer(point, &mut scene, time);
        let taken = moved != ListDragMove::NotTaken;
        if let ListDragMove::Lifted(lifted) = moved {
            self.apply_action(lifted, time);
            self.play_lift_haptic();
        }
        self.play_list_drag_place_changes();
        self.put_back_list_item_the_drag_let_go_of(time);
        if self.list_drag.dragging.is_lifted() {
            if !was_lifted {
                self.ask_for_pointer_shape(PointerShape::Grabbing);
            }
            self.requests.push(HostRequest::Frame);
        }
        taken
    }

    fn put_back_list_item_the_drag_let_go_of(&mut self, time: HostTime) {
        if self.model.dragged_list_item().is_some() && !self.list_drag.dragging.is_lifted() {
            self.apply_action(Action::PutBackListItem, time);
        }
    }

    fn release_list_drag(&mut self, point: Point, time: HostTime) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let steady_anchor = self.list_drag.dragging.steady_viewport_anchor(view);
        let run = self.library.loaded_run();
        match self.list_drag.dragging.release(view, run, time) {
            ListDragRelease::NotPressed => {}
            ListDragRelease::ClickedMarker(_) => {
                self.start_selecting(point, Modifiers::NONE, time);
                self.stop_selecting(time);
            }
            ListDragRelease::Acts(checked @ Action::ToggleCheckedAt(_)) => {
                self.apply_action(checked, time);
            }
            ListDragRelease::Acts(dropped) => {
                let moved = self.apply_action(dropped, time) == EventOutcome::Handled;
                if moved && let (Some(view), Some(anchor)) = (self.view.as_mut(), steady_anchor) {
                    view.set_viewport_anchor(anchor);
                }
                self.ask_for_pointer_shape(PointerShape::Grab);
                self.requests.push(HostRequest::Frame);
            }
        }
    }
}

pub(super) fn block_moves(frame: &ListDragFrame) -> Vec<(BlockId, Vector)> {
    frame
        .moved
        .iter()
        .map(|moved| (moved.block, moved.moved_by))
        .collect()
}
