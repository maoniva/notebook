use geometry::{Point, Vector, whole_pixels_covering};
use host_contract::{
    EventOutcome, HostRequest, HostTime, Modifiers, PointerButton, PointerEvent, PointerKind,
    PointerPhase, PointerShape, ScrollReason,
};
use notebook_drawing::Typography;
use notebook_editing::StepJoining;
use notebook_editor::{
    LIST_MARKER_REACH, ListDragFrame, ListDragRelease, ListDragScene, ListDragging,
    list_marker_hit_area,
};
use notebook_model::{Block, BlockId, Kind};

use super::NotebookApp;

#[derive(Clone, Debug, Default)]
pub(super) struct ListDrag {
    pub(super) dragging: ListDragging,
    drawn_lifted_item: Option<Point>,
    blocks_drawn_at: Vec<(BlockId, Point)>,
}

impl NotebookApp {
    pub(super) fn list_drag_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind != PointerKind::Mouse {
            return None;
        }
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Down if primary => {
                let item = self.list_marker_at(pointer.position, pointer.kind)?;
                self.end_composition_for_own_change();
                self.list_drag
                    .dragging
                    .press(item, pointer.position, self.view.as_ref()?);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Enter | PointerPhase::Move if self.list_drag.dragging.is_pressed() => {
                self.move_list_drag(pointer.position, time);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Enter | PointerPhase::Move
                if self.pointer_selecting.is_none()
                    && self.list_marker_at(pointer.position, pointer.kind).is_some() =>
            {
                self.ask_for_pointer_shape(PointerShape::Grab);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Up if primary && self.list_drag.dragging.is_pressed() => {
                self.release_list_drag(pointer.position, time);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Cancel if self.list_drag.dragging.is_pressed() => {
                self.cancel_list_drag(time);
                Some(EventOutcome::Handled)
            }
            _ => None,
        }
    }

    pub(super) fn cancel_list_drag(&mut self, time: HostTime) -> EventOutcome {
        let Some(view) = self.view.as_ref() else {
            return EventOutcome::Ignored;
        };
        if !self.list_drag.dragging.cancel(view, time) {
            return EventOutcome::Ignored;
        }
        self.ask_for_pointer_shape(PointerShape::Arrow);
        self.requests.push(HostRequest::Frame);
        EventOutcome::Handled
    }

    pub(super) fn list_drag_frame(&mut self, time: HostTime) -> ListDragFrame {
        self.list_drag.dragging.reduce_motion(
            self.host_state
                .is_some_and(|state| state.preferences.reduce_motion),
        );
        let Some(view) = self.view.as_mut() else {
            return ListDragFrame::default();
        };
        let viewport_offset = view.viewport_offset();
        let frame = self.list_drag.dragging.frame(view, time);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move_reason = Some(ScrollReason::Reveal);
        }
        if frame.goes_on {
            self.requests.push(HostRequest::Frame);
        }
        frame
    }

    /// Where the frame drew the list item lifted by a list drag, as the top left corner of its first block in the app
    /// area, or `None` when no list item is lifted.
    ///
    /// A frame holds the lifted blocks as glyphs, so this is how a script sees where the lifted item is drawn.
    #[must_use]
    pub const fn lifted_item_drawn_at(&self) -> Option<Point> {
        self.list_drag.drawn_lifted_item
    }

    /// Where the last frame drew each block it drew, as its top left corner in the app area, in notebook order.
    ///
    /// A list drag draws blocks away from their block tops, so this is how a script sees where they were drawn.
    #[must_use]
    pub fn blocks_drawn_at(&self) -> &[(BlockId, Point)] {
        &self.list_drag.blocks_drawn_at
    }

    pub(super) fn note_list_drag_drawn(
        &mut self,
        frame: &ListDragFrame,
        places: Vec<(BlockId, Point)>,
    ) {
        let lifted = frame.lifted_item.and_then(|item| {
            places
                .iter()
                .find(|(block, _)| *block == item)
                .map(|(_, at)| *at)
        });
        self.list_drag.drawn_lifted_item = lifted;
        self.list_drag.blocks_drawn_at = places;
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
                let within = |start: f32, length: f32, at: f32| (start..=start + length).contains(&at);
                (within(area.origin.x, area.size.width, in_block.x)
                    && within(area.origin.y, area.size.height, in_block.y))
                .then_some(placed.block)
            })
    }

    fn move_list_drag(&mut self, point: Point, time: HostTime) {
        let was_lifted = self.list_drag.dragging.is_lifted();
        self.list_drag.dragging.reduce_motion(
            self.host_state
                .is_some_and(|state| state.preferences.reduce_motion),
        );
        let indent_step = Typography::at_text_size(self.text_size).indent_step;
        let run = self.library.loaded_run();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let mut scene = ListDragScene {
            run,
            view,
            indent_step,
        };
        self.list_drag
            .dragging
            .move_pointer(point, &mut scene, time);
        if self.list_drag.dragging.is_lifted() {
            if !was_lifted {
                self.ask_for_pointer_shape(PointerShape::Grabbing);
            }
            self.requests.push(HostRequest::Frame);
        }
    }

    fn release_list_drag(&mut self, point: Point, time: HostTime) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let steady_anchor = self.list_drag.dragging.steady_viewport_anchor(view);
        match self.list_drag.dragging.release(view, time) {
            ListDragRelease::NotPressed => {}
            ListDragRelease::Clicked(item) => self.click_list_marker(item, point, time),
            ListDragRelease::Dropped(edit) => {
                self.library.end_undo_step();
                if edit.is_some_and(|edit| self.apply_edit_joining(&edit, StepJoining::Alone)) {
                    if let (Some(view), Some(anchor)) = (self.view.as_mut(), steady_anchor) {
                        view.set_viewport_anchor(anchor);
                    }
                    self.report_own_change(true);
                }
                self.ask_for_pointer_shape(PointerShape::Grab);
                self.requests.push(HostRequest::Frame);
            }
        }
    }

    fn click_list_marker(&mut self, item: BlockId, point: Point, time: HostTime) {
        if matches!(
            self.loaded_block(item).map(Block::kind),
            Some(Kind::Checkbox { .. })
        ) {
            self.check_by_press(item, time);
        } else {
            self.start_selecting(point, Modifiers::NONE, time);
            self.stop_selecting();
        }
    }

    fn ask_for_pointer_shape(&mut self, shape: PointerShape) {
        if self.pointer_shape.replace(shape) != Some(shape) {
            self.requests.push(HostRequest::PointerShape(shape));
        }
    }
}

pub(super) fn moved_offsets(frame: &ListDragFrame) -> Vec<(BlockId, Vector)> {
    frame
        .moved
        .iter()
        .map(|moved| (moved.block, moved.offset))
        .collect()
}
