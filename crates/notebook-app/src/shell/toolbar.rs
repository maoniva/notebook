use geometry::{Point, Rect, Size, whole_pixels_covering};
use host_contract::{
    Appearance, EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime,
    PLAIN_TEXT_FORMAT, PointerEvent, PointerKind, RequestId, ScrollerMotion, ServiceRequest,
    ServiceResult,
};
use interface_kit::{BarComing, BarLook, BarMotion, PlacedRow, Theme};
use notebook_editing::FRAGMENT_FORMAT;
use notebook_editor::{Action, NamedAction, TextUnitsAt, ToolbarShowing, formats_throughout};
use notebook_model::{BlockId, Selection, TextPosition};
use notebook_toolbar::{
    SelectionHolds, SelectionOnScreen, Toolbar, ToolbarGrowth, ToolbarPlacement, ToolbarRoom,
    ToolbarState, placement_input, toolbar_grows_from, toolbar_reach_below_caret,
    width_for_toolbar,
};

use super::NotebookShell;
use crate::caret_placing::NotesShift;

pub(super) fn toolbar_width(state: HostState) -> f32 {
    width_for_toolbar(&input_room(state), state.abilities.primary_pointer)
}

#[derive(Debug, Default)]
pub struct ShownToolbar {
    pub(super) toolbar: Option<Toolbar>,
    placement: ToolbarPlacement,
    pub(super) placed: bool,
    pub(super) coming_and_going: ComingAndGoing,
    clipboard_check: Option<RequestId>,
    clipboard_holds_paste: bool,
    hidden_over: Option<Selection>,
}

/// How the toolbar comes and goes, as the last frame drew it.
#[derive(Debug, Default)]
pub struct ComingAndGoing {
    coming: Option<BarComing>,
    motion: Option<BarMotion>,
    pub(super) look: BarLook,
    pub(super) come_wholly: bool,
    pub(super) grows_from: Point,
    hidden_since_last_frame: bool,
}

/// A toolbar control as the last frame drew it: the name of its action and the state it showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnToolbarControl {
    /// The name of its action in the action table.
    pub action_name: &'static str,
    /// It was shown on, such as bold while the selection is bold.
    pub on: bool,
    /// It could be pressed.
    pub enabled: bool,
}

impl NotebookShell {
    /// Keeps `coming`, the toolbar's coming and going, made with the root's values, which the toolbar's views read.
    pub const fn keep_toolbar_coming(&mut self, coming: BarComing) {
        self.toolbar.coming_and_going.coming = Some(coming);
    }

    /// The toolbar's bar as its view draws it, while the toolbar is drawn.
    #[must_use]
    pub fn toolbar_bar_look(&self) -> Option<PlacedRow> {
        self.drawn_toolbar_parts().map(Toolbar::placed_bar)
    }

    /// The toolbar's open menu as its view draws it, while the toolbar is drawn.
    #[must_use]
    pub fn toolbar_menu_look(&self) -> Option<PlacedRow> {
        self.drawn_toolbar_parts().and_then(Toolbar::placed_menu)
    }

    /// How the toolbar comes and goes, and the point it grows from.
    #[must_use]
    pub fn toolbar_growth(&self) -> ToolbarGrowth {
        let coming = &self.toolbar.coming_and_going;
        ToolbarGrowth {
            motion: coming.motion.unwrap_or(Theme::LIGHT.bar_motion),
            grows_from: coming.grows_from,
        }
    }

    fn drawn_toolbar_parts(&self) -> Option<&Toolbar> {
        self.toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.coming_and_going.look.opacity > 0)
    }

    pub(super) fn open_toolbar(&mut self, state: HostState) {
        self.toolbar.toolbar = Some(Toolbar::new(
            &mut self.fonts,
            theme_for(state),
            state.abilities,
        ));
    }

    pub(super) fn follow_toolbar_shown(&mut self) {
        self.check_clipboard_for_toolbar();
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn come_to_foreground(&mut self) {
        if self.model.toolbar() == ToolbarShowing::Shown {
            self.check_clipboard_for_toolbar();
        }
        self.requests.push(HostRequest::Frame);
    }

    pub(super) const fn count_own_copy_for_toolbar(&mut self) {
        self.toolbar.clipboard_holds_paste = true;
    }

    fn check_clipboard_for_toolbar(&mut self) {
        let finger = self
            .host_state
            .is_some_and(|state| state.abilities.primary_pointer == PointerKind::Finger);
        if !finger || self.toolbar.clipboard_check.is_some() {
            return;
        }
        let id = self.service_ids.next_id();
        self.toolbar.clipboard_check = Some(id);
        self.requests.push(HostRequest::Service {
            id,
            service: ServiceRequest::CheckClipboard {
                formats: vec![FRAGMENT_FORMAT.to_owned(), PLAIN_TEXT_FORMAT.to_owned()],
            },
        });
    }

    pub(super) fn take_clipboard_check(&mut self, id: RequestId, result: &ServiceResult) -> bool {
        if self.toolbar.clipboard_check != Some(id) {
            return false;
        }
        self.toolbar.clipboard_check = None;
        self.toolbar.clipboard_holds_paste = *result == ServiceResult::ClipboardChecked(true);
        if self.model.toolbar() == ToolbarShowing::Shown {
            self.requests.push(HostRequest::Frame);
        }
        true
    }

    pub(super) fn take_edit_menu_wanted(
        &mut self,
        after_tap_in_place: bool,
        time: HostTime,
    ) -> EventOutcome {
        self.apply_action(Action::EditMenuWanted { after_tap_in_place }, time)
    }

    pub(super) fn take_platform_selection_drag(
        &mut self,
        started: bool,
        time: HostTime,
    ) -> EventOutcome {
        if !self.platform_runs_selection_gestures() {
            return EventOutcome::Ignored;
        }
        let action = if started {
            Action::StartPlatformSelectionDrag
        } else {
            Action::EndPlatformSelectionDrag
        };
        self.apply_action(action, time)
    }

    pub(super) fn take_keyboard_caret_float(
        &mut self,
        started: bool,
        time: HostTime,
    ) -> EventOutcome {
        if !self.platform_runs_selection_gestures() {
            return EventOutcome::Ignored;
        }
        let action = if started {
            Action::StartKeyboardCaretFloat
        } else {
            Action::EndKeyboardCaretFloat
        };
        let outcome = self.apply_action(action, time);
        if let Some(selection) = self.model.selection() {
            self.toolbar.placement.carry_to(selection);
        }
        outcome
    }

    pub(super) fn hide_toolbar(&mut self) {
        if self.model.toolbar() == ToolbarShowing::Shown {
            self.apply_action(Action::HideToolbar, self.last_event_time);
        }
    }

    pub(super) fn follow_toolbar_hidden(&mut self, by_cancel: bool) {
        self.toolbar.hidden_over = self.model.selection().filter(|_| by_cancel);
        self.toolbar.placement.forget();
        self.toolbar.coming_and_going.hidden_since_last_frame = true;
        if self.toolbar.coming_and_going.look.opacity > 0 {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn selection_holds_characters(&self) -> bool {
        self.model
            .selection()
            .is_some_and(|selection| !selection.is_caret())
    }

    pub(super) fn show_toolbar_for_mouse_move(&mut self, time: HostTime) {
        if self.model.toolbar() == ToolbarShowing::Hidden
            && self.selection_holds_characters()
            && self.model.selection() != self.toolbar.hidden_over
        {
            self.apply_action(Action::ShowToolbar, time);
        }
    }

    pub(super) fn hide_toolbar_for_scroller(&mut self, motion: ScrollerMotion) {
        if matches!(
            motion,
            ScrollerMotion::Dragging | ScrollerMotion::Decelerating
        ) {
            self.hide_toolbar();
        }
    }

    pub(super) fn toolbar_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if !self.toolbar.placed {
            return None;
        }
        let response = self.toolbar.toolbar.as_mut()?.handle_pointer(pointer, time);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if response.edit_menu_asked {
            return Some(self.apply_action(Action::Named(NamedAction::ShowEditMenu), time));
        }
        if let Some(action) = response.action {
            return Some(self.run_action(action, time));
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn toolbar_contains(&self, point: Point) -> bool {
        self.toolbar.placed
            && self
                .toolbar
                .toolbar
                .as_ref()
                .is_some_and(|toolbar| toolbar.contains(point))
    }

    pub(super) fn place_toolbar_for_frame(
        &mut self,
        state: HostState,
        time: HostTime,
        shift: NotesShift,
    ) {
        let mut shown = std::mem::take(&mut self.toolbar);
        let wanted = self.model.toolbar() == ToolbarShowing::Shown;
        if let Some(toolbar) = shown.toolbar.as_mut() {
            let coming = &shown.coming_and_going;
            let gone = coming.coming.is_none_or(|bar| !bar.is_shown());
            if wanted && gone && coming.look.opacity == 0 {
                toolbar.hide();
            }
            toolbar.advance(time);
        }
        shown.placed = wanted && self.place_toolbar(state, &mut shown, shift).is_some();
        if let Some(toolbar) = shown.toolbar.as_mut().filter(|_| !shown.placed) {
            toolbar.stop_scrolling();
        }
        let motion = bar_motion_for(state);
        let coming = &mut shown.coming_and_going;
        let hidden_between_frames = std::mem::take(&mut coming.hidden_since_last_frame);
        coming.motion = Some(motion);
        if let Some(bar) = coming.coming {
            if shown.placed && hidden_between_frames {
                bar.start_afresh();
            }
            bar.show(shown.placed, motion);
            coming.look = bar.look(motion);
            coming.come_wholly = bar.is_whole();
        }
        let sliding = shown
            .toolbar
            .as_ref()
            .is_some_and(|toolbar| coming.look.opacity > 0 && !toolbar.is_still());
        if sliding {
            self.requests.push(HostRequest::Frame);
        }
        self.toolbar = shown;
    }

    pub(super) const fn stop_toolbar_scrolling(&mut self) {
        if let Some(toolbar) = self.toolbar.toolbar.as_mut() {
            toolbar.stop_scrolling();
        }
    }

    pub(super) fn drain_scroll_requests(&mut self) {
        self.notebook_view_scrolling
            .scroll_view_mut()
            .drain_requests(&mut self.requests);
        let toolbar = self.toolbar.toolbar.as_mut();
        let toolbar_wake = toolbar.as_ref().and_then(|toolbar| toolbar.wake_at());
        if let Some(toolbar) = toolbar {
            toolbar.drain_requests(&mut self.requests);
        }
        self.wakes.momentum = [
            self.notebook_view_scrolling.scroll_view().wake_at(),
            toolbar_wake,
        ]
        .into_iter()
        .flatten()
        .min();
    }

    pub(super) fn wake_scroll_views(&mut self, time: HostTime) -> bool {
        let wake = HostEvent {
            time,
            kind: HostEventKind::Wake,
        };
        let toolbar_woken = self.toolbar_takes_scroll(&wake);
        let notebook_woken = self
            .notebook_view_scrolling
            .scroll_view_mut()
            .handle_event(&wake)
            .taken;
        toolbar_woken || notebook_woken
    }

    pub(super) fn toolbar_takes_scroll(&mut self, event: &HostEvent) -> bool {
        let Some(toolbar) = self
            .toolbar
            .toolbar
            .as_mut()
            .filter(|_| self.toolbar.placed)
        else {
            return false;
        };
        let response = toolbar.handle_scroll_event(event);
        if response.moved {
            self.requests.push(HostRequest::Frame);
        }
        response.taken
    }

    pub(super) fn toolbar_reach_below_caret(&mut self, state: HostState) -> u32 {
        let Some(toolbar) = self.toolbar.toolbar.as_mut() else {
            return 0;
        };
        toolbar.arrange_within(toolbar_width(state));
        whole_pixels_covering(toolbar_reach_below_caret(
            toolbar.size(),
            state.abilities.primary_pointer,
        ))
    }

    pub(super) fn toolbar_shown(&self) -> bool {
        self.model.toolbar() == ToolbarShowing::Shown && self.model.selection().is_some()
    }

    fn place_toolbar(
        &mut self,
        state: HostState,
        shown: &mut ShownToolbar,
        shift: NotesShift,
    ) -> Option<()> {
        let selection = self.model.selection()?;
        let toolbar_state = ToolbarState {
            clipboard_holds_paste: shown.clipboard_holds_paste,
            ..self.toolbar_state(selection)
        };
        let toolbar = shown.toolbar.as_mut()?;
        let placement = &mut shown.placement;
        if self.model.keyboard_floats_caret() {
            placement.carry_to(selection);
        }
        toolbar.set_theme(theme_for(state));
        toolbar.show_state(&mut self.fonts, toolbar_state);
        toolbar.arrange_within(toolbar_width(state));
        let placing = self.placing_caret_shifted(shift)?;
        let rect = self.selection_rect(selection)?;
        let block_top = |block: BlockId| self.block_top_on_screen(block);
        let comes_before =
            |one: TextPosition, other: TextPosition| placing.comes_before(one, other);
        let input = placement_input(
            state.abilities.primary_pointer,
            SelectionOnScreen {
                selection,
                rect,
                block_top: &block_top,
                comes_before: &comes_before,
            },
            input_room(state),
            toolbar.size(),
        );
        let top_left = placement.place(&input)?;
        let room = input_room(state).uncovered();
        toolbar.place_at(top_left, room);
        shown.coming_and_going.grows_from = toolbar_grows_from(toolbar.rect(), rect);
        Some(())
    }

    fn toolbar_state(&self, selection: Selection) -> ToolbarState {
        let touched = self.blocks_touched_by(selection);
        let first_kind = touched
            .first()
            .map(|note_block| note_block.block.kind().unchecked());
        let kind = first_kind.filter(|kind| {
            touched
                .iter()
                .all(|note_block| note_block.block.kind().unchecked() == *kind)
        });
        ToolbarState {
            formats: formats_throughout(self.library.loaded_blocks(), selection),
            kind,
            can_undo: self.library.has_step_to_undo(),
            can_redo: self.library.has_step_to_redo(),
            selection: if selection.is_caret() {
                SelectionHolds::Caret
            } else if self.whole_note_selected(selection) {
                SelectionHolds::WholeNote
            } else {
                SelectionHolds::Characters
            },
            clipboard_holds_paste: false,
        }
    }

    fn whole_note_selected(&self, selection: Selection) -> bool {
        let Some(placing) = self.placing_caret() else {
            return false;
        };
        let (start, end) = if placing.comes_before(selection.head, selection.anchor) {
            (selection.head, selection.anchor)
        } else {
            (selection.anchor, selection.head)
        };
        let run = self.library.loaded_run();
        let Some(note) = run.note_of(start.block) else {
            return false;
        };
        let (Some(first), Some(last)) =
            (run.blocks_of(note).next(), run.blocks_of(note).next_back())
        else {
            return false;
        };
        start == TextPosition::start_of(first.block.id())
            && Some(end) == placing.end_of(last.block.id())
    }

    fn block_top_on_screen(&self, block: BlockId) -> Option<f32> {
        let view = self.view.as_ref()?;
        let placed = view.placed(block)?;
        let shift = self.host_state.map_or_else(NotesShift::default, |state| {
            NotesShift::of(self.bounced_picture(state))
        });
        Some(shift.on_screen(view.distance_below_viewport_top(placed.block_top)))
    }

    fn caret_rect_on_screen(&self, position: TextPosition) -> Option<Rect> {
        let block_top = self.block_top_on_screen(position.block)?;
        let rect = self.layouts.get(&position.block)?.caret_rect(position);
        let text_left = geometry::pixels_from_whole(self.picture(self.host_state?).text_left);
        Some(Rect::new(
            Point::new(rect.origin.x + text_left, rect.origin.y + block_top),
            rect.size,
        ))
    }

    fn selection_rect(&self, selection: Selection) -> Option<Rect> {
        let placing = self.placing_caret()?;
        let (start, end) = if placing.comes_before(selection.head, selection.anchor) {
            (selection.head, selection.anchor)
        } else {
            (selection.anchor, selection.head)
        };
        let start = self.caret_rect_on_screen(start)?;
        let end = self.caret_rect_on_screen(end)?;
        let bottom = end.origin.y + end.size.height;
        if (start.origin.y - end.origin.y).abs() < 0.5 {
            let right = (end.origin.x + end.size.width).max(start.origin.x + start.size.width);
            return Some(Rect::new(
                start.origin,
                Size::new(right - start.origin.x, bottom - start.origin.y),
            ));
        }
        let picture = self.picture(self.host_state?);
        Some(Rect::new(
            Point::new(
                geometry::pixels_from_whole(picture.text_left),
                start.origin.y,
            ),
            Size::new(f32::from(picture.text_width), bottom - start.origin.y),
        ))
    }
}

const fn bar_motion_for(state: HostState) -> BarMotion {
    theme_for(state)
        .for_pointer(state.abilities.primary_pointer)
        .bar_motion
}

pub(super) const fn theme_for(state: HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}

const fn input_room(state: HostState) -> ToolbarRoom {
    ToolbarRoom {
        area: state.area.size,
        covered: state.area.covered,
        keyboard: state.area.keyboard,
    }
}
