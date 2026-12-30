use geometry::{Point, Rect, Size, pixels_from_f64, whole_pixels_covering};
use host_contract::{
    Appearance, EventOutcome, HostRequest, HostState, HostTime, PointerKind, RequestId,
    ScrollerMotion, ServiceRequest, ServiceResult,
};
use interface_kit::{BarMotion, Theme};
use notebook_drawing::NotesShift;
use notebook_editor::{Action, PasteStyle, TextUnitsAt, ToolbarShowing, formats_throughout};
use notebook_model::{BlockId, Selection, SelectionEnd, TextPosition, TextSelection};
use notebook_toolbar::{
    BarToPlace, PlacedBar, SelectionHolds, SelectionOnScreen, Toolbar, ToolbarPlacement,
    ToolbarRoom, ToolbarState, placement_input, toolbar_reach_below_caret, width_for_toolbar,
};
use reactive_values::{Reactive, Readable};

mod coming_and_going;
mod control_presses;
mod more_menu;

use super::NotebookShell;
use super::clipboard::formats_that_allow_paste;
use coming_and_going::ComingAndGoing;

pub(super) fn toolbar_width(state: &HostState) -> f32 {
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
    pub(super) row_offset: Option<Reactive<f64>>,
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
    pub(super) fn open_toolbar(&mut self, state: &HostState) {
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
        if !self.primary_pointer_is_a_finger() || self.toolbar.clipboard_check.is_some() {
            return;
        }
        let id = self.service_ids.next_id();
        self.toolbar.clipboard_check = Some(id);
        self.requests.push(HostRequest::Service {
            id,
            service: ServiceRequest::CheckClipboard {
                formats: formats_that_allow_paste(PasteStyle::Copied),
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
        if self.a_menu_over_text_holds_toolbar_back() {
            return EventOutcome::Ignored;
        }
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
            self.pointers_down.finger_in_margin = None;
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
        if let Some(selection) = self.model.text_selection() {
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
        self.toolbar.hidden_over = self.selection().filter(|_| by_cancel);
        self.toolbar.placement.forget();
        self.toolbar.coming_and_going.hidden_since_last_frame = true;
        if self.toolbar.coming_and_going.look.opacity > 0 {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn hold_toolbar_back_over_selection(&mut self) {
        self.toolbar.hidden_over = self.selection();
    }

    pub(super) const fn let_toolbar_show_over_changed_selection(&mut self) {
        self.toolbar.hidden_over = None;
    }

    pub(super) fn toolbar_is_held_back_over_selection(&self) -> bool {
        self.toolbar.hidden_over.is_some() && self.toolbar.hidden_over == self.selection()
    }

    pub(super) fn selection_holds_characters(&self) -> bool {
        self.selection()
            .is_some_and(|selection| !selection.text().is_caret())
    }

    pub(super) fn show_toolbar_for_mouse_move(&mut self, time: HostTime) {
        if self.model.toolbar() == ToolbarShowing::Hidden
            && !self.model.settings_pane_open()
            && !self.a_menu_over_text_holds_toolbar_back()
            && self.selection_holds_characters()
            && self.selection() != self.toolbar.hidden_over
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

    pub(super) fn toolbar_contains(&self, point: Point) -> bool {
        self.toolbar.placed
            && self
                .toolbar
                .toolbar
                .as_ref()
                .is_some_and(|toolbar| toolbar.contains(point))
    }

    pub(super) fn place_toolbar_for_frame(&mut self, state: &HostState, shift: NotesShift) {
        let mut shown = std::mem::take(&mut self.toolbar);
        let wanted = self.model.toolbar() == ToolbarShowing::Shown;
        if let Some(toolbar) = shown.toolbar.as_mut() {
            let hidden = shown.coming_and_going.hidden_since_last_frame;
            if wanted && (!shown.placed || hidden) {
                toolbar.close_menu();
            }
        }
        shown.placed = wanted && self.place_toolbar(state, &mut shown, shift).is_some();
        let motion = bar_motion_for(state);
        let coming = &mut shown.coming_and_going;
        let hidden_between_frames = std::mem::take(&mut coming.hidden_since_last_frame);
        coming.motion = Some(motion);
        let bar = coming.bar();
        if shown.placed && hidden_between_frames {
            bar.start_afresh();
            if let Some(toolbar) = shown.toolbar.as_mut() {
                toolbar.put_heading_fill_in_place();
            }
        }
        bar.show(shown.placed, motion);
        coming.look = bar.look(motion);
        coming.come_wholly = bar.is_whole();
        self.toolbar = shown;
    }

    pub(super) const fn put_toolbar_out_of_reach(&mut self) {
        self.toolbar.placed = false;
    }

    pub(super) fn toolbar_reach_below_caret(&mut self, state: &HostState) -> u32 {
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
        self.model.toolbar() == ToolbarShowing::Shown && self.model.text_selection().is_some()
    }

    fn place_toolbar(
        &mut self,
        state: &HostState,
        shown: &mut ShownToolbar,
        shift: NotesShift,
    ) -> Option<()> {
        let selection = self.selection()?;
        let pointer = state.abilities.primary_pointer;
        if selection.holds_a_note_date_alone() && pointer != PointerKind::Finger {
            return None;
        }
        let toolbar_state = ToolbarState {
            clipboard_holds_paste: shown.clipboard_holds_paste,
            ..self.toolbar_state(selection)
        };
        let toolbar = shown.toolbar.as_mut()?;
        let placement = &mut shown.placement;
        if self.model.keyboard_floats_caret() {
            placement.carry_to(selection.text());
        }
        toolbar.set_theme(theme_for(state));
        toolbar.show_state(&mut self.fonts, toolbar_state);
        toolbar.arrange_within(toolbar_width(state));
        let bar = BarToPlace {
            selection,
            size: toolbar.size(),
        };
        let placed = self.place_bar_beside(state, shift, &bar, placement)?;
        let room = input_room(state).uncovered();
        let row_offset = shown.row_offset.map_or(0.0, |offset| offset.get());
        toolbar.place_at(placed.top_left, room, pixels_from_f64(row_offset));
        shown.coming_and_going.grows_from = placed.grows_from;
        Some(())
    }

    pub(super) fn place_bar_beside(
        &self,
        state: &HostState,
        shift: NotesShift,
        bar: &BarToPlace,
        placement: &mut ToolbarPlacement,
    ) -> Option<PlacedBar> {
        let placing = self.placing_caret_shifted(shift)?;
        let rect = self.selection_rect(bar.selection)?;
        let block_top = |block: BlockId| self.block_top_on_screen(block);
        let comes_before = |one: TextPosition, other: TextPosition| {
            placing.comes_before(SelectionEnd::Text(one), SelectionEnd::Text(other))
        };
        let input = placement_input(
            state.abilities.primary_pointer,
            SelectionOnScreen {
                selection: bar.selection.text(),
                rect,
                block_top: &block_top,
                comes_before: &comes_before,
            },
            input_room(state),
            bar.size,
        );
        placement.place_bar(&input)
    }

    fn toolbar_state(&self, selection: Selection) -> ToolbarState {
        let text = selection.text();
        let touched = self.blocks_touched_by(text);
        let first_kind = touched
            .first()
            .map(|note_block| note_block.block.kind().unchecked());
        let kind = first_kind.filter(|kind| {
            touched
                .iter()
                .all(|note_block| note_block.block.kind().unchecked() == *kind)
        });
        ToolbarState {
            formats: formats_throughout(self.library.loaded_blocks(), text),
            kind,
            can_undo: self.library.has_step_to_undo(),
            can_redo: self.library.has_step_to_redo(),
            selection: if selection.holds_a_note_date_alone() {
                SelectionHolds::NoteDate
            } else if text.is_caret() {
                SelectionHolds::Caret
            } else if self.whole_note_selected(text) {
                SelectionHolds::WholeNote
            } else {
                SelectionHolds::Characters
            },
            clipboard_holds_paste: false,
        }
    }

    fn whole_note_selected(&self, selection: TextSelection) -> bool {
        let Some(placing) = self.placing_caret() else {
            return false;
        };
        let (start, end) = self.text_ends_in_order(Selection::of_text(selection));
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
        let shift = self
            .host_state
            .as_ref()
            .map_or_else(NotesShift::default, |state| {
                NotesShift::of(self.bounced_picture(state))
            });
        Some(shift.on_screen(view.distance_below_viewport_top(placed.block_top)))
    }

    pub(super) fn caret_rect_on_screen(&self, position: TextPosition) -> Option<Rect> {
        let block_top = self.block_top_on_screen(position.block)?;
        let rect = self.layouts.get(&position.block)?.caret_rect(position);
        let text_left =
            geometry::pixels_from_whole(self.picture(self.host_state.as_ref()?).text_left);
        Some(Rect::new(
            Point::new(rect.origin.x + text_left, rect.origin.y + block_top),
            rect.size,
        ))
    }

    pub(super) fn text_ends_in_order(&self, selection: Selection) -> (TextPosition, TextPosition) {
        let (start, end) = selection.in_order(|block| self.library.place_of(block));
        (start.text_position(), end.text_position())
    }

    fn selection_rect(&self, selection: Selection) -> Option<Rect> {
        let (start_end, _) = selection.in_order(|block| self.library.place_of(block));
        let note_date = match start_end {
            SelectionEnd::NoteDateStart(first_block) => self.note_date_rect_above(first_block),
            SelectionEnd::Text(_) => None,
        };
        if note_date.is_some() && selection.holds_a_note_date_alone() {
            return note_date;
        }
        let (start, end) = self.text_ends_in_order(selection);
        let start = note_date.or_else(|| self.caret_rect_on_screen(start))?;
        let end = self.caret_rect_on_screen(end)?;
        let bottom = end.origin.y + end.size.height;
        if (start.origin.y - end.origin.y).abs() < 0.5 {
            let right = (end.origin.x + end.size.width).max(start.origin.x + start.size.width);
            return Some(Rect::new(
                start.origin,
                Size::new(right - start.origin.x, bottom - start.origin.y),
            ));
        }
        let picture = self.picture(self.host_state.as_ref()?);
        Some(Rect::new(
            Point::new(
                geometry::pixels_from_whole(picture.text_left),
                start.origin.y,
            ),
            Size::new(f32::from(picture.text_width), bottom - start.origin.y),
        ))
    }
}

const fn bar_motion_for(state: &HostState) -> BarMotion {
    theme_for(state)
        .for_pointer(state.abilities.primary_pointer)
        .bar_motion
}

pub(super) const fn theme_for(state: &HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}

const fn input_room(state: &HostState) -> ToolbarRoom {
    ToolbarRoom {
        area: state.area.size,
        covered: state.area.covered,
        keyboard: state.area.keyboard,
    }
}
