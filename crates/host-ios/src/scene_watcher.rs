#[cfg(target_os = "ios")]
use std::cell::RefCell;

#[cfg(target_os = "ios")]
use host_apple::{Utf16Document, Utf16Range};
#[cfg(target_os = "ios")]
use host_contract::{EventOutcome, Frame, HitKind, PointerEvent, ScrollerName};
#[cfg(target_os = "ios")]
use objc2::MainThreadMarker;
#[cfg(target_os = "ios")]
use objc2::rc::{Retained, Weak};
#[cfg(target_os = "ios")]
use objc2_core_foundation::{CGPoint, CGRect};
#[cfg(target_os = "ios")]
use objc2_foundation::NSString;
#[cfg(target_os = "ios")]
use objc2_ui_kit::{UIKeyInput, UIResponder, UIScrollView, UIView};

#[cfg(target_os = "ios")]
use super::scroll_view::HostScrollView;

/// What a program outside the host is told of the app's scene on iOS.
///
/// It is for a tool, such as one that drives a scenario through the app's text input; it says nothing on any other
/// platform, where the host runs no scene. Each call comes on the main thread, once, when the scene connects.
pub trait SceneWatcher {
    /// The scene is about to show the app, `frame` large. Returning a view shows it in the scene in place of the
    /// app, which then never starts.
    #[cfg(target_os = "ios")]
    fn root_in_place_of_app(
        &mut self,
        mtm: MainThreadMarker,
        frame: CGRect,
    ) -> Option<Retained<UIView>>;
    /// The scene shows the app in `scene`, in its window, which is the key window and visible.
    #[cfg(target_os = "ios")]
    fn app_shown(&mut self, scene: AppScene);
}

/// The app's scene as the host shows it: its scroll view and the text input view inside it.
///
/// A scene watcher reads and acts on it as the platform would. It holds them weakly, so each call does nothing once
/// they are gone.
#[cfg(target_os = "ios")]
#[derive(Clone, Debug)]
pub struct AppScene {
    scroll_view: Weak<HostScrollView>,
}

#[cfg(target_os = "ios")]
type HitKindsDownTheMiddle = (f64, Vec<(HitKind, f64, f64)>);

#[cfg(target_os = "ios")]
impl AppScene {
    /// Prototype: shows `app` in a sheet `height` points tall.
    pub fn present_sheet(&self, app: Box<dyn host_contract::App>, height: f64, mode: &str) {
        if let Some(notebook) = self.scroll_view.load() {
            let _ = super::sheet_prototype::present(&notebook, app, height, mode);
        }
    }

    /// Prototype: closes the sheet.
    pub fn close_sheet(&self) {
        super::sheet_prototype::close();
    }

    /// Prototype: the sheet's scene, while it is open.
    #[must_use]
    pub fn sheet_scene(&self) -> Option<Self> {
        super::sheet_prototype::sheet_scroll_view().map(|sheet| Self {
            scroll_view: Weak::from(&*sheet),
        })
    }

    /// Prototype: records the notebook and the sheet at each refresh.
    pub fn record_sheet(&self, seconds: f64, file: std::path::PathBuf) {
        if let Some(notebook) = self.scroll_view.load() {
            super::sheet_prototype::record(&notebook, seconds, file);
        }
    }

    /// The scroll view the app's notebook scrolls in.
    #[must_use]
    pub fn scroll_view(&self) -> Option<Retained<UIScrollView>> {
        self.scroll_view.load().map(Retained::into_super)
    }

    /// Calls `call` with the app's text input document, as the platform's text input reads it.
    pub fn with_document<R>(&self, call: impl FnOnce(&mut Utf16Document<'_>) -> R) -> Option<R> {
        let scroll_view = self.scroll_view.load()?;
        scroll_view.text_input_view()?.with_document(call)
    }

    /// Makes the text input view the first responder, as a tap on the text does.
    pub fn focus(&self) {
        if let Some(scroll_view) = self.scroll_view.load()
            && let Some(view) = scroll_view.text_input_view()
        {
            let responder: &UIResponder = view.as_ref();
            responder.becomeFirstResponder();
        }
    }

    /// Selects `range` and tells the platform's text input, as a selection gesture does.
    pub fn select(&self, range: Utf16Range) {
        if let Some(scroll_view) = self.scroll_view.load()
            && let Some(view) = scroll_view.text_input_view()
        {
            view.select_and_tell(range);
        }
    }

    /// The caret's rectangle at `units` UTF-16 code units into the text, in the window's points.
    #[must_use]
    pub fn caret_rect_on_screen(&self, units: usize) -> Option<CGRect> {
        let scroll_view = self.scroll_view.load()?;
        Some(scroll_view.text_input_view()?.caret_rect_on_screen(units))
    }

    /// The text offset, in UTF-16 code units, closest to `point` of the window.
    #[must_use]
    pub fn units_at_screen_point(&self, point: CGPoint) -> Option<usize> {
        let scroll_view = self.scroll_view.load()?;
        scroll_view.text_input_view()?.units_at_screen_point(point)
    }

    /// Undoes the last edit, or with `undo` false redoes the last one undone, as the platform's commands do.
    pub fn undo_or_redo(&self, undo: bool) {
        if let Some(scroll_view) = self.scroll_view.load()
            && let Some(view) = scroll_view.text_input_view()
        {
            view.undo_or_redo(undo);
        }
    }

    /// What the app says each point down the middle of the window is: the middle's x, and each run of one kind with
    /// its top and bottom, in the window's points.
    #[must_use]
    pub fn hit_kinds_down_the_middle(&self) -> Option<HitKindsDownTheMiddle> {
        let scroll_view = self.scroll_view.load()?;
        Some(scroll_view.text_input_view()?.hit_kinds_down_the_middle())
    }

    /// Each child scroll view's scroller, with how far it is moved from its start.
    #[must_use]
    pub fn child_offsets(&self) -> Vec<(ScrollerName, f64)> {
        self.scroll_view
            .load()
            .map(|scroll_view| scroll_view.child_offsets())
            .unwrap_or_default()
    }

    /// Asks for the host's layout pass, as a change the app shows does.
    pub fn ask_for_layout_pass(&self) {
        if let Some(scroll_view) = self.scroll_view.load() {
            scroll_view.need_layout();
        }
    }

    /// The frame on screen, as the app last drew it.
    #[must_use]
    pub fn frame_on_screen(&self) -> Option<Frame> {
        self.scroll_view.load()?.frame_on_screen()
    }

    /// The scroll view of each child scroller that scrolls up and down, with its height in points.
    #[must_use]
    pub fn vertical_child_scroll_views(&self) -> Vec<(Retained<UIScrollView>, f64)> {
        self.scroll_view
            .load()
            .map(|scroll_view| scroll_view.vertical_child_scroll_views())
            .unwrap_or_default()
    }

    /// Passes the app `pointer`, as a touch the host took would be, and gives what the app did with it.
    #[must_use]
    pub fn send_pointer(&self, pointer: PointerEvent) -> Option<EventOutcome> {
        self.scroll_view
            .load()?
            .with_host(|host, now| host.send_pointer(pointer, now))
    }

    /// Types `text`, as the platform's keyboard inserts it, and says whether the text input view took it.
    #[must_use]
    pub fn insert_text(&self, text: &str) -> bool {
        let Some(scroll_view) = self.scroll_view.load() else {
            return false;
        };
        let Some(view) = scroll_view.text_input_view() else {
            return false;
        };
        view.insertText(&NSString::from_str(text));
        true
    }

    /// Presses the key that deletes the character before the caret, and says whether the text input view took it.
    #[must_use]
    pub fn delete_backward(&self) -> bool {
        let Some(scroll_view) = self.scroll_view.load() else {
            return false;
        };
        let Some(view) = scroll_view.text_input_view() else {
            return false;
        };
        view.deleteBackward();
        true
    }

    /// Makes the text input view give up being the first responder, as the keyboard's dismissal does.
    pub fn unfocus(&self) {
        if let Some(scroll_view) = self.scroll_view.load()
            && let Some(view) = scroll_view.text_input_view()
        {
            let responder: &UIResponder = view.as_ref();
            responder.resignFirstResponder();
        }
    }

    /// Tells the frame watcher, if there is one, what the graphics card reported of the frames presented.
    pub fn tell_watcher_of_finished_frames(&self) {
        if let Some(scroll_view) = self.scroll_view.load() {
            scroll_view.tell_watcher_of_finished_frames();
        }
    }

    /// The bounds of the window the app is shown in.
    #[must_use]
    pub fn window_bounds(&self) -> Option<CGRect> {
        let scroll_view = self.scroll_view.load()?;
        let view: &UIView = scroll_view.text_input_view()?.as_ref();
        view.window().map(|window| window.bounds())
    }
}

#[cfg(target_os = "ios")]
thread_local! {
    static WATCHER: RefCell<Option<Box<dyn SceneWatcher>>> = const { RefCell::new(None) };
}

/// Keeps `watcher` until the scene connects.
#[cfg(target_os = "ios")]
pub fn keep_watcher(watcher: Option<Box<dyn SceneWatcher>>) {
    WATCHER.with_borrow_mut(|slot| *slot = watcher);
}

/// The view the watcher shows in place of the app, if there is a watcher and it shows one.
#[cfg(target_os = "ios")]
pub fn root_in_place_of_app(mtm: MainThreadMarker, frame: CGRect) -> Option<Retained<UIView>> {
    WATCHER.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|watcher| watcher.root_in_place_of_app(mtm, frame))
    })
}

/// Tells the watcher, if there is one, that the scene shows the app in `scroll_view`.
#[cfg(target_os = "ios")]
pub fn tell_app_shown(scroll_view: &HostScrollView) {
    WATCHER.with_borrow_mut(|slot| {
        if let Some(watcher) = slot.as_mut() {
            watcher.app_shown(AppScene {
                scroll_view: Weak::from(scroll_view),
            });
        }
    });
}
