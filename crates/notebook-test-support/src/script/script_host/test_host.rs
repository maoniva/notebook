use std::time::Duration;

use drawing_skia::{Image, MemoryLimit};
use geometry::{Insets, Point, Rect, Scale, Size, Vector};
use host_contract::{
    Appearance, EventOutcome, Frame, HostRequest, HostState, InputOffset, InputRange,
    InputSelection, KeyEvent, Lifecycle, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, RequestId, ScrollEvent, Scroller, ScrollerMotion, ScrollerName,
    ServiceResult, TextCommand, WindowPlace,
};
use host_test::{TestHost, TestKeyStore};
use notebook_app::NotebookApp;

use crate::script::input_method_steps::InputMethodInput;
use crate::script::mouse_leave_and_cancel_steps::MouseLeaveOrCancel;
use crate::script::mouse_phase::MousePhase;
use crate::script::platform_steps::{
    change_appearance, change_screen_scale, change_time_zone, press_platform_paste_control,
};

use super::{AnswersKeyStore, ScriptHost};

impl AnswersKeyStore for TestHost<NotebookApp> {
    fn use_key_store(&mut self, key_store: TestKeyStore) -> Result<(), String> {
        Self::use_key_store(self, key_store);
        Ok(())
    }

    fn key_store(&mut self) -> Option<&mut TestKeyStore> {
        self.key_store_mut()
    }

    fn answer_key_store_requests(&mut self) {
        Self::answer_key_store_requests(self);
    }
}

impl ScriptHost for TestHost<NotebookApp> {
    fn app(&self) -> &NotebookApp {
        Self::app(self)
    }

    fn caret_rect_answered(&mut self, offset: InputOffset) -> Option<Rect> {
        Self::text_input(self).map(|document| document.caret_rect(offset))
    }

    fn selection_rects_answered(&mut self) -> Option<Vec<Rect>> {
        Self::text_input(self).map(|document| {
            let selection = document.selection();
            let range = InputRange {
                start: selection.anchor.min(selection.head),
                end: selection.anchor.max(selection.head),
            };
            document
                .line_rects(range)
                .into_iter()
                .map(|line| line.rect)
                .collect()
        })
    }

    fn checks_layers(&self) -> bool {
        true
    }

    fn draw_from_kept_images(&mut self, memory_limit: MemoryLimit) -> Result<(), String> {
        Self::set_memory_limit(self, memory_limit);
        Self::draw_from_kept_images(self);
        Ok(())
    }

    fn send_memory_warning(&mut self) -> Result<EventOutcome, String> {
        Ok(Self::send_memory_warning(self))
    }

    fn state(&self) -> &HostState {
        Self::state(self)
    }

    fn refresh(&mut self) -> Result<bool, String> {
        Ok(Self::refresh(self).is_some())
    }

    fn finish(&mut self) -> Result<(), String> {
        let on_screen = self.last_frame().cloned();
        match Self::refresh(self) {
            Some(frame)
                if !on_screen
                    .as_ref()
                    .is_some_and(|shown| crate::frames_show_the_same(frame, shown)) =>
            {
                Err(
                    "the app asked for a frame that differs from the one on screen, which a \
                     driven host presents while nothing happens"
                        .to_owned(),
                )
            }
            _ => Ok(()),
        }
    }

    fn force_frame(&mut self) -> Result<(), String> {
        Self::force_frame(self);
        Ok(())
    }

    fn pass_thread_wakes(&mut self) {
        Self::pass_thread_wakes(self);
    }

    fn advance_time(&mut self, duration: Duration) {
        Self::advance_time(self, duration);
    }

    fn send_scroll(&mut self, scroll: ScrollEvent) -> EventOutcome {
        Self::send_scroll(self, scroll)
    }

    fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        Self::move_scroller(self, name, scroller_offset, motion)
    }

    fn scrollers(&self) -> Vec<Scroller> {
        Self::scrollers(self).to_vec()
    }

    fn turn_platform_wheel(&mut self, scroll: ScrollEvent) -> Result<EventOutcome, String> {
        Ok(Self::turn_platform_wheel(self, scroll))
    }

    fn pan_platform_finger(
        &mut self,
        start: Point,
        movement: Vector,
    ) -> Result<EventOutcome, String> {
        Ok(Self::pan_platform_finger(self, start, movement))
    }

    fn resize_app_area(&mut self, size: Size) -> Result<EventOutcome, String> {
        let mut state = Self::state(self).clone();
        state.area.size = size;
        Ok(self.set_state(state))
    }

    fn place_window(&mut self, place: WindowPlace) -> Result<EventOutcome, String> {
        if !place.maximised && Self::state(self).area.size != place.size {
            self.resize_app_area(place.size)?;
        }
        Ok(Self::place_window(self, place))
    }

    fn window_place_at_open(&self) -> Option<WindowPlace> {
        Self::window_place_at_open(self)
    }

    fn send_mouse(
        &mut self,
        phase: MousePhase,
        position: Point,
        modifiers: Modifiers,
    ) -> EventOutcome {
        let (phase, button) = phase.pointer_phase_and_button();
        self.send_pointer(mouse_event(phase, position, button, modifiers))
    }

    fn send_mouse_leave_or_cancel(
        &mut self,
        leave_or_cancel: MouseLeaveOrCancel,
        position: Point,
    ) -> Result<EventOutcome, String> {
        let phase = match leave_or_cancel {
            MouseLeaveOrCancel::Leave => PointerPhase::Leave,
            MouseLeaveOrCancel::Cancel => PointerPhase::Cancel,
        };
        Ok(self.send_pointer(mouse_event(phase, position, None, Modifiers::NONE)))
    }

    fn send_finger(
        &mut self,
        pointer: PointerId,
        phase: PointerPhase,
        position: Point,
    ) -> Result<EventOutcome, String> {
        let button = matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary);
        Ok(self.send_pointer(PointerEvent {
            pointer,
            kind: PointerKind::Finger,
            phase,
            position,
            button,
            modifiers: Modifiers::NONE,
        }))
    }

    fn send_key(&mut self, key: KeyEvent) -> EventOutcome {
        Self::send_key(self, key).unwrap_or(EventOutcome::Ignored)
    }

    fn set_window_focus(&mut self, focused: bool) -> EventOutcome {
        Self::set_window_focus(self, focused)
    }

    fn send_lifecycle(&mut self, lifecycle: Lifecycle) {
        Self::send_lifecycle(self, lifecycle);
    }

    fn commit_text(&mut self, text: &str) -> EventOutcome {
        Self::commit_text(self, text);
        EventOutcome::Handled
    }

    fn use_input_method(&mut self, input: &InputMethodInput) -> Result<EventOutcome, String> {
        match input {
            InputMethodInput::Composes {
                text,
                selection_in_text,
                clauses,
            } => self.compose(text, *selection_in_text, clauses.clone()),
            InputMethodInput::EndsComposing => self.end_composing(),
            InputMethodInput::DeletesAroundSelection {
                before_bytes,
                after_bytes,
            } => self.delete_surrounding(*before_bytes, *after_bytes),
            InputMethodInput::Replaces { range, text } => self.replace_text(*range, text),
            InputMethodInput::Corrects { range, text } => {
                self.replace_text_as_own_step(*range, text);
            }
            InputMethodInput::PutsSuggestionOverSelection(text) => {
                self.replace_selection_as_own_step(text);
            }
        }
        Ok(EventOutcome::Handled)
    }

    fn cover_app_area(
        &mut self,
        covered: Insets,
        keyboard: Option<Rect>,
    ) -> Result<EventOutcome, String> {
        let mut state = Self::state(self).clone();
        state.area.covered = covered;
        state.area.keyboard = keyboard;
        Ok(self.set_state(state))
    }

    fn change_appearance(&mut self, appearance: Appearance) -> Result<EventOutcome, String> {
        Ok(change_appearance(self, appearance))
    }

    fn change_screen_scale(&mut self, scale: Scale) -> Result<EventOutcome, String> {
        Ok(change_screen_scale(self, scale))
    }

    fn change_time_zone(
        &mut self,
        time_zone: &host_contract::TimeZoneOffsets,
    ) -> Result<EventOutcome, String> {
        Ok(change_time_zone(self, time_zone))
    }

    fn switch_corrected_words(&mut self, on: bool) -> Result<EventOutcome, String> {
        let mut state = Self::state(self).clone();
        state.preferences.replaces_misspelled_words = on;
        Ok(self.set_state(state))
    }

    fn set_window_growth(
        &mut self,
        growth: host_contract::WindowGrowth,
    ) -> Result<EventOutcome, String> {
        let mut state = Self::state(self).clone();
        state.abilities.window_growth = growth;
        Ok(self.set_state(state))
    }

    fn enter_full_screen(&mut self) -> Result<EventOutcome, String> {
        Self::enter_full_screen(self).ok_or_else(|| {
            "only a window with its own buttons over the app area, as the Mac's, goes into full screen"
                .to_owned()
        })
    }

    fn leave_full_screen(&mut self) -> Result<EventOutcome, String> {
        Self::leave_full_screen(self).ok_or_else(|| "the window is not in full screen".to_owned())
    }

    fn choose_menu_bar_item(&mut self, label: &str) -> Result<EventOutcome, String> {
        Self::choose_menu_bar_item(self, label)
            .ok_or_else(|| format!("no item of the menu bar reads \"{label}\""))
    }

    fn set_widest_area(&mut self, widest: f32) -> Result<(), String> {
        Self::set_widest_area(self, Some(widest));
        Ok(())
    }

    fn select_by_platform(&mut self, selection: InputSelection) -> Result<EventOutcome, String> {
        self.set_selection(selection);
        Ok(EventOutcome::Handled)
    }

    fn select_all_by_platform(&mut self) -> Result<EventOutcome, String> {
        Ok(self.send_text_command(TextCommand::SelectAll))
    }

    fn edit_menus_shown(&self) -> Option<usize> {
        Some(Self::edit_menus_shown(self))
    }

    fn ask_for_edit_menu(&mut self, after_tap_in_place: bool) -> Result<EventOutcome, String> {
        Ok(self.send_edit_menu_wanted(after_tap_in_place))
    }

    fn drag_selection_by_platform(&mut self, started: bool) -> Result<EventOutcome, String> {
        Ok(self.send_platform_selection_drag(started))
    }

    fn float_caret_by_keyboard(&mut self, started: bool) -> Result<EventOutcome, String> {
        Ok(self.send_keyboard_caret_float(started))
    }

    fn slots_laid(&self) -> Result<crate::script::LaidSlots, String> {
        if self.last_frame().is_none() {
            return Err("no frame has been drawn".to_owned());
        }
        Ok(crate::script::LaidSlots {
            slots: self.last_slots().to_vec(),
            surfaces: self.last_surfaces_drawn(),
        })
    }

    fn last_paste_control(&self) -> Result<Option<host_contract::PlatformPasteControl>, String> {
        Ok(self.last_paste_control_slot())
    }

    fn press_platform_paste_control(&mut self) -> Result<EventOutcome, String> {
        press_platform_paste_control(self)
    }

    fn launch_again(&mut self, app: NotebookApp) -> Result<(), String> {
        let state = Self::state(self).clone();
        let key_store = self.take_key_store();
        let from_kept_images = self.draws_from_kept_images();
        let memory_limit = self.memory_limit();
        *self = Self::new(app, state);
        Self::set_memory_limit(self, memory_limit);
        if from_kept_images {
            Self::draw_from_kept_images(self);
        }
        if let Some(key_store) = key_store {
            Self::use_key_store(self, key_store);
        }
        Ok(())
    }

    fn take_requests(&mut self) -> Vec<HostRequest> {
        Self::take_requests(self)
    }

    fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
    ) -> Result<EventOutcome, String> {
        Ok(Self::answer_service(self, id, result))
    }

    fn has_drawn_frame(&self) -> bool {
        self.last_frame().is_some()
    }

    fn last_frame(&self) -> Option<&Frame> {
        Self::last_frame(self)
    }

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        Ok(self.last_image())
    }

    fn last_over_selection_image(&self) -> Result<Option<Image>, String> {
        Ok(Self::last_over_selection_image(self))
    }

    fn last_frame_device_image(&self) -> Result<Option<Image>, String> {
        Ok(self.last_device_image())
    }
}

const fn mouse_event(
    phase: PointerPhase,
    position: Point,
    button: Option<PointerButton>,
    modifiers: Modifiers,
) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position,
        button,
        modifiers,
    }
}
