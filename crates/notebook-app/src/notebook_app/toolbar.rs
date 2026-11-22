use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size, whole_pixels_covering};
use host_contract::{
    Appearance, EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime,
    PLAIN_TEXT_FORMAT, PlatformPasteControl, PointerEvent, PointerKind, RequestId, ScrollerMotion,
    ServiceRequest, ServiceResult,
};
use interface_kit::{Fade, Theme};
use notebook_editing::FRAGMENT_FORMAT;
use notebook_editor::{Action, NamedAction, TextUnitsAt, ToolbarShowing, formats_throughout};
use notebook_model::{BlockId, Selection, TextPosition};
use notebook_toolbar::{
    SelectionHolds, SelectionOnScreen, Toolbar, ToolbarPlacement, ToolbarRoom, ToolbarState,
    placement_input, toolbar_reach_below_caret, width_for_toolbar,
};

use super::NotebookApp;
use crate::caret_placing::NotesShift;

fn toolbar_width(state: HostState) -> f32 {
    width_for_toolbar(&input_room(state), state.abilities.primary_pointer)
}

#[derive(Debug, Default)]
pub struct ShownToolbar {
    toolbar: Option<Toolbar>,
    placement: ToolbarPlacement,
    placed: bool,
    fade: Fade,
    opacity: u8,
    clipboard_check: Option<RequestId>,
    clipboard_holds_paste: bool,
    hidden_over: Option<Selection>,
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

impl NotebookApp {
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

    pub(super) fn hide_toolbar(&mut self) {
        if self.model.toolbar() == ToolbarShowing::Shown {
            self.apply_action(Action::HideToolbar, self.last_event_time);
        }
    }

    pub(super) fn follow_toolbar_hidden(&mut self, by_cancel: bool) {
        self.toolbar.hidden_over = self.model.selection().filter(|_| by_cancel);
        self.toolbar.placement.forget();
        if self.toolbar.opacity > 0 {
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
            if wanted && shown.opacity == 0 {
                toolbar.hide();
            }
            toolbar.advance(time);
        }
        shown.placed = wanted && self.place_toolbar(state, &mut shown, shift).is_some();
        if let Some(toolbar) = shown.toolbar.as_mut().filter(|_| !shown.placed) {
            toolbar.stop_scrolling();
        }
        let fade_times = theme_for(state).bar_fade;
        shown.fade.show(shown.placed, time, fade_times);
        shown.opacity = shown.fade.opacity(time, fade_times);
        if !shown.fade.is_still(time, fade_times) {
            self.requests.push(HostRequest::Frame);
        }
        self.toolbar = shown;
    }

    pub(super) fn draw_toolbar(&self, display_list: &mut DisplayList) {
        if let Some(toolbar) = self.toolbar.toolbar.as_ref() {
            toolbar.draw(self.toolbar.opacity, display_list);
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
        let Some(toolbar) = self.toolbar.toolbar.as_mut().filter(|_| self.toolbar.placed) else {
            return false;
        };
        let response = toolbar.handle_scroll_event(event);
        if response.moved {
            self.requests.push(HostRequest::Frame);
        }
        response.taken
    }

    /// The toolbar the last frame drew shown, taking presses, with where it was and each control of its row, from the
    /// leading end, or `None` when it drew none or drew it fading out.
    ///
    /// A frame holds the toolbar as shapes and glyphs, so this is how a script sees where it floated and what its
    /// controls showed.
    #[must_use]
    pub fn drawn_toolbar(&self) -> Option<(Rect, Vec<DrawnToolbarControl>)> {
        let toolbar = self
            .toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.placed)?;
        let controls = toolbar
            .control_looks()
            .into_iter()
            .map(|(action_name, look)| DrawnToolbarControl {
                action_name,
                on: look.on,
                enabled: look.enabled,
            })
            .collect();
        Some((toolbar.rect(), controls))
    }

    /// How opaque the last frame drew the toolbar, from 0 for not drawn to 255 for drawn whole, as it fades in and out.
    ///
    /// A frame holds the fading toolbar as one faded picture, so this is how a script sees how far it has faded.
    #[must_use]
    pub const fn drawn_toolbar_opacity(&self) -> u8 {
        self.toolbar.opacity
    }

    /// The controls the last frame drew, the toolbar's and the new note control, each by the name of its action,
    /// with where it is.
    ///
    /// A frame holds the controls as shapes and glyphs, so this is how a script finds a control to press.
    #[must_use]
    pub fn drawn_controls(&self) -> Vec<(&'static str, Rect)> {
        let mut controls = match &self.toolbar.toolbar {
            Some(toolbar) if self.toolbar.placed => toolbar.control_rects(),
            _ => Vec::new(),
        };
        controls.extend(self.drawn_new_note_control());
        controls
    }

    pub(super) fn drawn_paste_control(&self, paper: Colour) -> Option<PlatformPasteControl> {
        let toolbar = self.toolbar.toolbar.as_ref()?;
        let control = toolbar.platform_paste_control(paper)?;
        (self.toolbar.opacity > 0).then_some(PlatformPasteControl {
            opacity: self.toolbar.opacity,
            takes_presses: self.toolbar.placed,
            ..control
        })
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
        toolbar.set_theme(theme_for(state));
        toolbar.show_state(&mut self.fonts, toolbar_state);
        toolbar.arrange_within(toolbar_width(state));
        let placing = self.placing_caret_shifted(shift)?;
        let rect = self.selection_rect(selection)?;
        let line_above_top = self.line_above_top(selection, shift);
        let block_top = |block: BlockId| self.block_top_on_screen(block);
        let comes_before =
            |one: TextPosition, other: TextPosition| placing.comes_before(one, other);
        let input = placement_input(
            state.abilities.primary_pointer,
            SelectionOnScreen {
                selection,
                rect,
                line_above_top,
                block_top: &block_top,
                comes_before: &comes_before,
            },
            input_room(state),
            toolbar.size(),
        );
        let top_left = placement.place(&input)?;
        let room = input_room(state).uncovered();
        toolbar.place_at(top_left, room);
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

    fn line_above_top(&self, selection: Selection, shift: NotesShift) -> Option<f32> {
        let placing = self.placing_caret_shifted(shift)?;
        let start = if placing.comes_before(selection.head, selection.anchor) {
            selection.head
        } else {
            selection.anchor
        };
        let caret = self.caret_rect_on_screen(start)?;
        let above = placing.text_position_at(Point::new(
            caret.origin.x,
            caret.origin.y - caret.size.height / 2.0,
        ))?;
        let line = self.caret_rect_on_screen(above)?;
        let adjacent = line.origin.y < caret.origin.y - 1.0
            && line.origin.y + line.size.height >= caret.origin.y - caret.size.height;
        adjacent.then_some(line.origin.y)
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
        let text_left = f32::from(crate::environment::picture(self.host_state?).text_left);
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
        let picture = crate::environment::picture(self.host_state?);
        Some(Rect::new(
            Point::new(f32::from(picture.text_left), start.origin.y),
            Size::new(f32::from(picture.text_width), bottom - start.origin.y),
        ))
    }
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
