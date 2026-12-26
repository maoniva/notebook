use std::time::Duration;

use drawing_skia::{Image, MemoryLimit};
use geometry::{Insets, Point, Rect, Scale, Size, Vector};
use host_contract::{
    Appearance, EventOutcome, Frame, HostRequest, HostState, InputOffset, InputSelection, KeyEvent,
    Lifecycle, Modifiers, PointerId, PointerPhase, RequestId, ScrollEvent, Scroller,
    ScrollerMotion, ScrollerName, ServiceResult, WindowPlace,
};
use notebook_app::NotebookApp;
use stored_images::DrawnOn;

use crate::script::input_method_steps::InputMethodInput;
use crate::script::mouse_leave_and_cancel_steps::MouseLeaveOrCancel;
use crate::script::mouse_phase::MousePhase;

mod selection_rects;
mod test_host;

use selection_rects::selection_rects;

/// A host a script runs against: the test host, or a real host's window driven by a program.
///
/// The runner takes every step of a script through these calls, so a step means the same on each host
/// (`docs/design/driving-a-host.md`). An error is a failure of the host itself, such as a window system that stops
/// answering, and fails the step that met it.
pub trait ScriptHost {
    /// The app, to read.
    fn app(&self) -> &NotebookApp;

    /// The caret rectangle at `offset` that the text input document the app lends answers, as a host that draws the
    /// caret or places an input method's window asks it, or `None` when the app lends none.
    fn caret_rect_answered(&mut self, offset: InputOffset) -> Option<Rect>;

    /// The rectangles of the selection's lines that the text input document the app lends answers, as a host that
    /// draws the selection asks it, or `None` when the app lends none. A host that cannot ask for the lent document
    /// answers from the app's own.
    fn selection_rects_answered(&mut self) -> Option<Vec<Rect>> {
        Some(selection_rects(self.app()))
    }

    /// The state last sent to the app.
    fn state(&self) -> &HostState;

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

    /// Turns a wheel, or moves fingers on a trackpad, on a host that owns its scrollers, as the platform's scrollers
    /// take it: the scroller under it moves, or its parent when the input is across the scroller's axis, and the app
    /// takes what no scroller does.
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

    /// Sends the mouse leaving the window, or the platform taking it away, at the place given, with no button held.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, as for a driven window, which passes neither.
    fn send_mouse_leave_or_cancel(
        &mut self,
        _leave_or_cancel: MouseLeaveOrCancel,
        _position: Point,
    ) -> Result<EventOutcome, String> {
        Err("only the test host sends a mouse's leave of the window or its cancel".to_owned())
    }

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

    /// The last frame the app gave the host to draw, display list and all, which the expectations of what was drawn
    /// read; `None` before the first.
    fn last_frame(&self) -> Option<&Frame>;

    /// An image of the last frame, at one image pixel per pixel, to compare with a stored image.
    ///
    /// # Errors
    ///
    /// Returns why the host has no such image, such as frames presented at another scale.
    fn last_frame_image(&self) -> Result<Option<Image>, String>;

    /// An image of what the last frame gave to go over the selection, clear everywhere else, at one image pixel per
    /// pixel, to compare with a stored image.
    ///
    /// # Errors
    ///
    /// Returns why the host has no such image, such as a host that draws its frames on one layer.
    fn last_over_selection_image(&self) -> Result<Option<Image>, String> {
        Err("this host draws its frames on one layer".to_owned())
    }

    /// An image of the last frame as a screen of the frame's scale shows it, at one image pixel per device pixel,
    /// to measure what it drew.
    ///
    /// # Errors
    ///
    /// Returns why the host has no such image.
    fn last_frame_device_image(&self) -> Result<Option<Image>, String>;

    /// Which renderer draws the host's frames, which says how far a frame may differ from its stored image
    /// (`docs/design/scripts.md`, "Stored images").
    fn frames_drawn_on(&self) -> DrawnOn {
        DrawnOn::Processor
    }

    /// Draws the host's frames from kept images, held to `memory_limit`, as the scene line `frames drawn from kept
    /// images` asks.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window, whose own program sets how it draws.
    fn draw_from_kept_images(&mut self, _memory_limit: MemoryLimit) -> Result<(), String> {
        Err("only the test host draws its frames from kept images for a script".to_owned())
    }

    /// Warns the app that memory is short, letting go of the kept images the last frame did not show.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose platform warns by itself or never.
    fn send_memory_warning(&mut self) -> Result<EventOutcome, String> {
        Err("this host cannot have its platform warn that memory is short".to_owned())
    }

    /// Whether the runner checks the layer groups of each frame the host's app draws, drawing the frame both straight
    /// through and from kept images (`docs/design/scripts.md`, "The layer checks"), as it does on the test host alone:
    /// a real window's frames are drawn by its own renderer.
    fn checks_layers(&self) -> bool {
        false
    }

    /// Whether the host skips comparing its last frame with the stored image `name`, as a host whose platform draws
    /// glyphs with its own font machinery does, since a stored image holds `FreeType`'s glyphs
    /// (`docs/design/scripts.md`, "Stored images"). A host that skips one counts it in its report.
    fn skip_stored_image(&mut self, name: &str) -> bool {
        let _ = name;
        false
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

    /// Changes the scale of the screen the window is on, as when it moves to another screen.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose screen is the platform's.
    fn change_screen_scale(&mut self, scale: Scale) -> Result<EventOutcome, String> {
        Err(format!(
            "this host cannot change its screen's scale to {}",
            scale.0
        ))
    }

    /// Turns the platform's switch for correcting misspelled words as they are typed on or off.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose switch is the platform's.
    fn switch_corrected_words(&mut self, on: bool) -> Result<EventOutcome, String> {
        let _ = on;
        Err("this host cannot turn the platform's switch for corrected words".to_owned())
    }

    /// Changes the platform's time zone to the one `time_zone` gives, as when the person travels or sets another.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose time zone is the platform's.
    fn change_time_zone(
        &mut self,
        time_zone: &host_contract::TimeZoneOffsets,
    ) -> Result<EventOutcome, String> {
        let _ = time_zone;
        Err("this host cannot change the platform's time zone".to_owned())
    }

    /// Reports that the host can grow its window on these sides from now on, as when the window is maximised.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose abilities are the platform's.
    fn set_window_growth(
        &mut self,
        growth: host_contract::WindowGrowth,
    ) -> Result<EventOutcome, String> {
        Err(format!(
            "this host cannot report that its window grows {growth:?}"
        ))
    }

    /// Puts the window into full screen, at the size it has.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one whose window has no buttons over the app area to take away.
    fn enter_full_screen(&mut self) -> Result<EventOutcome, String> {
        Err("only the test host's Mac goes into full screen".to_owned())
    }

    /// Takes the window out of full screen.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a window that is not in full screen.
    fn leave_full_screen(&mut self) -> Result<EventOutcome, String> {
        Err("only the test host's Mac comes out of full screen".to_owned())
    }

    /// Chooses the item of the menu bar that reads `label`, as the person does.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one with no menu bar, or none of whose items reads `label`.
    fn choose_menu_bar_item(&mut self, label: &str) -> Result<EventOutcome, String> {
        Err(format!(
            "this host has no menu bar to choose \"{label}\" from"
        ))
    }

    /// Sets the widest the app area may grow to when the app asks, as a screen's width bounds a window's.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a real window whose screen is the platform's.
    fn set_widest_area(&mut self, widest: f32) -> Result<(), String> {
        Err(format!("this host cannot bound its app area at {widest}"))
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

    /// The platform sends its command to select everything.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a driven window, whose platform sends its commands itself.
    fn select_all_by_platform(&mut self) -> Result<EventOutcome, String> {
        Err("only the test host sends the platform's command to select everything".to_owned())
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

    /// The keyboard begins floating the caret when `started`, as the person holds its space bar and drags, or the
    /// finger lifts.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as a platform whose selection gestures the app runs itself.
    fn float_caret_by_keyboard(&mut self, started: bool) -> Result<EventOutcome, String> {
        let _ = started;
        Err("this host's keyboard floats no caret".to_owned())
    }

    /// The platform view slots of the last frame, each in the app area, and how many surfaces the host draws it onto,
    /// as the host recorded them.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot tell.
    fn slots_laid(&self) -> Result<crate::script::LaidSlots, String> {
        Err("this host cannot tell where the last frame's platform view slots sit".to_owned())
    }

    /// The platform's paste control as the last frame's slot for it lays it, if it has one, or an error for a host
    /// that cannot tell.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot tell.
    fn last_paste_control(&self) -> Result<Option<host_contract::PlatformPasteControl>, String> {
        Err("this host cannot tell where the app lays the platform's paste control".to_owned())
    }

    /// Presses the platform's own paste control the last frame's slot laid, which comes to the app as the platform's paste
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

    /// Answers the app's key store requests from `key_store` from now on, and after each launch again.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, as for a host that answers from the platform's own key store.
    fn use_key_store(&mut self, key_store: host_test::TestKeyStore) -> Result<(), String> {
        let _ = key_store;
        Err("only the test host answers from a test key store".to_owned())
    }

    /// The test key store the host answers from, if it was given one.
    fn key_store(&mut self) -> Option<&mut host_test::TestKeyStore> {
        None
    }

    /// Answers every key store request the app made that has no reply yet.
    fn answer_key_store_requests(&mut self) {}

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
