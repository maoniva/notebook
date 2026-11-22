use std::time::Duration;

use drawing_vello::Image;
use geometry::{Insets, Point, Rect, Size, Vector};
use host_contract::{
    Appearance, EventOutcome, HostRequest, HostState, InputSelection, KeyEvent, Lifecycle,
    Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId,
    ScrollEvent, Scroller, ScrollerMotion, ScrollerName, ServiceResult, WindowPlace,
};
use host_test::{TestHost, draw_image};
use notebook_app::NotebookApp;

use crate::script::input_method_steps::InputMethodInput;
use crate::script::mouse_phase::MousePhase;
use crate::script::platform_steps::{change_appearance, press_platform_paste_control};

/// A host a script runs against: the test host, or a real host's window driven by a program.
///
/// The runner takes every step of a script through these calls, so a step means the same on each host
/// (`docs/design/driving-a-host.md`). An error is a failure of the host itself, such as a window system that stops
/// answering, and fails the step that met it.
pub trait ScriptHost {
    /// The app, to read.
    fn app(&self) -> &NotebookApp;

    /// The state last sent to the app.
    fn state(&self) -> HostState;

    /// The screen refreshes: draws and presents a frame if the app asked for one since the last, and says whether
    /// it did.
    ///
    /// # Errors
    ///
    /// Returns what went wrong when the frame cannot be presented.
    fn refresh(&mut self) -> Result<bool, String>;

    /// Draws and presents a frame whether or not the app asked for one, as when the platform needs the window's
    /// content again.
    ///
    /// # Errors
    ///
    /// Returns what went wrong when the frame cannot be presented.
    fn force_frame(&mut self) -> Result<(), String>;

    /// Moves the host's clock on by `duration`, waking the app at each time it asked for on the way.
    fn advance_time(&mut self, duration: Duration);

    /// Sends scrolling input to a host that does not own its scroller.
    fn send_scroll(&mut self, scroll: ScrollEvent) -> EventOutcome;

    /// Turns a wheel with no gesture around it, on a host that owns its scrollers, as the platform's scrollers take
    /// it: the scroller under it moves, or its parent when the wheel turns across the scroller's axis.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that cannot play the platform's scrollers.
    fn turn_platform_wheel(&mut self, scroll: ScrollEvent) -> Result<EventOutcome, String> {
        let _ = scroll;
        Err("this host turns no wheel of the platform's".to_owned())
    }

    /// Pans a finger from `start` by `movement`, on a host that owns its scrollers, as the platform's scrollers take
    /// the pan: the scroller under it moves, or its parent when the pan is across the scroller's axis, and none for a
    /// pan that starts on the toolbar but the row's along its axis.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that cannot play the platform's scrollers.
    fn pan_platform_finger(
        &mut self,
        start: Point,
        movement: Vector,
    ) -> Result<EventOutcome, String> {
        let _ = (start, movement);
        Err("this host pans no finger of the platform's".to_owned())
    }

    /// Sends a move of the scroller named `name`, one of [`Self::scrollers`], of a host that owns its scrollers.
    fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome;

    /// The scrollers that live on a host that owns its scrollers, each as the platform holds it, or none for a host
    /// that owns none.
    fn scrollers(&self) -> Vec<Scroller> {
        Vec::new()
    }

    /// Gives the app area a new size, as when the window is resized.
    ///
    /// # Errors
    ///
    /// Returns what went wrong when the host cannot take the new size.
    fn resize_app_area(&mut self, size: Size) -> Result<EventOutcome, String>;

    /// Reports the window's place to the app, giving the app area the place's size first unless it is maximised.
    ///
    /// # Errors
    ///
    /// Returns what went wrong when the host cannot move or resize its window.
    fn place_window(&mut self, place: WindowPlace) -> Result<EventOutcome, String>;

    /// What the app answered when the host last asked where to open the window, at launch or launch again.
    fn window_place_at_open(&self) -> Option<WindowPlace>;

    /// Sends the mouse moving to `position`, or its primary button going down or up there, as `phase` says, with
    /// `modifiers` held down.
    fn send_mouse(
        &mut self,
        phase: MousePhase,
        position: Point,
        modifiers: Modifiers,
    ) -> EventOutcome;

    /// Sends a finger, the pointer `pointer`, touching down at `position`, moving there, lifting there or taken
    /// away by the platform, as `phase` says.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a platform whose host passes no touches.
    fn send_finger(
        &mut self,
        pointer: PointerId,
        phase: PointerPhase,
        position: Point,
    ) -> Result<EventOutcome, String> {
        let _ = (pointer, phase, position);
        Err("this host passes no touches".to_owned())
    }

    /// Sends a key going down or up, as the platform reports it.
    fn send_key(&mut self, key: KeyEvent) -> EventOutcome;

    /// Commits text from an input method, over the composing text if there is any and the selection otherwise.
    fn commit_text(&mut self, text: &str) -> EventOutcome;

    /// Composes, ends composing, deletes around the selection or replaces a range, as an input method does.
    ///
    /// # Errors
    ///
    /// Returns why the host's platform cannot do it, such as clauses on a platform whose input methods send none.
    fn use_input_method(&mut self, input: &InputMethodInput) -> Result<EventOutcome, String>;

    /// Gives the window the keyboard's focus, or takes it away.
    fn set_window_focus(&mut self, focused: bool) -> EventOutcome;

    /// Tells the app it is leaving the screen, coming back, or being asked to close.
    fn send_lifecycle(&mut self, lifecycle: Lifecycle);

    /// Starts `app` in place of the app running, as when the program is quit and launched again.
    ///
    /// # Errors
    ///
    /// Returns what went wrong when the host cannot start the app.
    fn launch_again(&mut self, app: NotebookApp) -> Result<(), String>;

    /// Every request the app made since the last call, in order.
    fn take_requests(&mut self) -> Vec<HostRequest>;

    /// Answers the host service request `id` with `result`, as the platform's service would.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot pass the answer on.
    fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
    ) -> Result<EventOutcome, String>;

    /// Whether any frame has been drawn yet.
    fn has_drawn_frame(&self) -> bool;

    /// An image of the last frame, at one image pixel per pixel, to compare with a stored image.
    ///
    /// # Errors
    ///
    /// Returns why the host has no such image, such as frames presented at another scale.
    fn last_frame_image(&self) -> Result<Option<Image>, String>;

    /// How far each channel of each pixel of the host's frames may differ from the processor renderer the stored
    /// images were drawn with: none for a host that draws on the processor, and 2 for one that draws on the graphics
    /// card (`docs/design/scripts.md`).
    fn frame_channel_tolerance(&self) -> u8 {
        0
    }

    /// Gives the app area new covered parts and a new on-screen keyboard, as a phone's host reports them.
    ///
    /// # Errors
    ///
    /// Returns why the host's platform cannot, such as a desktop with no on-screen keyboard.
    fn cover_app_area(
        &mut self,
        covered: Insets,
        keyboard: Option<Rect>,
    ) -> Result<EventOutcome, String> {
        let _ = (covered, keyboard);
        Err("this host's platform reports no covered parts and no on-screen keyboard".to_owned())
    }

    /// Changes the platform's appearance to `appearance`, as the person does in the platform's settings.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose appearance is the platform's.
    fn change_appearance(&mut self, appearance: Appearance) -> Result<EventOutcome, String> {
        Err(format!(
            "this host cannot change the platform's appearance to {appearance:?}"
        ))
    }

    /// Moves the selection through the text input document, as the platform's selection gestures do.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a platform whose selection gestures the app runs itself.
    fn select_by_platform(&mut self, selection: InputSelection) -> Result<EventOutcome, String> {
        let _ = selection;
        Err("this host's platform moves no selection through the text input document".to_owned())
    }

    /// The platform asks for its own edit menu, as it does when the person selects text or taps the caret where it
    /// already is; `after_tap_in_place` says a short tap left the selection as it was.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a host whose platform shows no edit menu of its own.
    fn ask_for_edit_menu(&mut self, after_tap_in_place: bool) -> Result<EventOutcome, String> {
        let _ = after_tap_in_place;
        Err("this host's platform asks for no edit menu of its own".to_owned())
    }

    /// A finger begins dragging the selection by a gesture of the platform's when `started`, or ends it.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a platform whose selection gestures the app runs itself.
    fn drag_selection_by_platform(&mut self, started: bool) -> Result<EventOutcome, String> {
        let _ = started;
        Err("this host's platform runs no selection gestures of its own".to_owned())
    }

    /// Where the last frame named the platform's paste control, or an error for a host that cannot tell.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot tell.
    fn last_paste_control(&self) -> Result<Option<host_contract::PlatformPasteControl>, String> {
        Err("this host cannot tell where the app lays the platform's paste control".to_owned())
    }

    /// Presses the platform's own paste control the last frame named, which comes to the app as the platform's paste
    /// command.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a host whose platform has no such control.
    fn press_platform_paste_control(&mut self) -> Result<EventOutcome, String> {
        Err("this host lays no paste control of the platform's".to_owned())
    }

    /// How many times the app asked to show the platform's edit menu, or `None` for a host that cannot tell.
    fn edit_menus_shown(&self) -> Option<usize> {
        None
    }

    /// Delivers the wakes from another thread made since the last call to the app, as the host's main thread does
    /// when its platform wakes it.
    fn pass_thread_wakes(&mut self);

    /// Tells the host the step on `line` of the script, whose words are `text`, is about to be taken.
    fn step_starting(&mut self, line: usize, text: &str) {
        let _ = (line, text);
    }

    /// Ends the run once every step has passed.
    ///
    /// # Errors
    ///
    /// Returns what went wrong after the last step, such as a frame presented while nothing happened.
    fn finish(&mut self) -> Result<(), String> {
        Ok(())
    }
}

impl ScriptHost for TestHost<NotebookApp> {
    fn app(&self) -> &NotebookApp {
        Self::app(self)
    }

    fn state(&self) -> HostState {
        Self::state(self)
    }

    fn refresh(&mut self) -> Result<bool, String> {
        Ok(Self::refresh(self).is_some())
    }

    fn finish(&mut self) -> Result<(), String> {
        let on_screen = self.last_frame().cloned();
        match Self::refresh(self) {
            Some(frame) if Some(frame) != on_screen.as_ref() => Err(
                "the app asked for a frame that differs from the one on screen, which a \
                     driven host presents while nothing happens"
                    .to_owned(),
            ),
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
        let mut state = Self::state(self);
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
        let (phase, button) = match phase {
            MousePhase::Move => (PointerPhase::Move, None),
            MousePhase::Press => (PointerPhase::Down, Some(PointerButton::Primary)),
            MousePhase::Release => (PointerPhase::Up, Some(PointerButton::Primary)),
            MousePhase::SecondaryPress => (PointerPhase::Down, Some(PointerButton::Secondary)),
            MousePhase::SecondaryRelease => (PointerPhase::Up, Some(PointerButton::Secondary)),
        };
        self.send_pointer(PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position,
            button,
            modifiers,
        })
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
        }
        Ok(EventOutcome::Handled)
    }

    fn cover_app_area(
        &mut self,
        covered: Insets,
        keyboard: Option<Rect>,
    ) -> Result<EventOutcome, String> {
        let mut state = Self::state(self);
        state.area.covered = covered;
        state.area.keyboard = keyboard;
        Ok(self.set_state(state))
    }

    fn change_appearance(&mut self, appearance: Appearance) -> Result<EventOutcome, String> {
        Ok(change_appearance(self, appearance))
    }

    fn select_by_platform(&mut self, selection: InputSelection) -> Result<EventOutcome, String> {
        self.set_selection(selection);
        Ok(EventOutcome::Handled)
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

    fn last_paste_control(&self) -> Result<Option<host_contract::PlatformPasteControl>, String> {
        Ok(self.last_frame().and_then(|frame| frame.paste_control))
    }

    fn press_platform_paste_control(&mut self) -> Result<EventOutcome, String> {
        press_platform_paste_control(self)
    }

    fn launch_again(&mut self, app: NotebookApp) -> Result<(), String> {
        let state = Self::state(self);
        *self = Self::new(app, state);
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

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        Ok(self.last_frame().map(draw_image))
    }
}
