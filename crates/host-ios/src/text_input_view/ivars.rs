use std::cell::{Cell, OnceCell, RefCell};

use host_contract::{HitKind, InputContentType};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2_ui_kit::{UIEditMenuInteraction, UITextInputDelegate};

use super::edge_scrolling::HandleDrag;
use super::floating::FloatingCaretState;
use super::tap_watch::TapWatch;
use super::undo_manager::AppUndoManager;
use crate::key_presses::KeysAppTook;
use crate::line_tokenizer::LineTokenizer;
use crate::platform_sheet::SheetView;
use crate::scroll_view::HostScrollView;

/// A touch that went to the platform and that the app watches, and what lay under it as it went down, which decides
/// whose tap it is.
#[derive(Clone, Copy, Debug)]
pub struct WatchedTouch {
    pub(super) id: usize,
    pub(super) went_down_on: HitKind,
}

/// A touch the app took, and whether a scroll view's pan may still take it from the app.
#[derive(Clone, Copy, Debug)]
pub struct AppTouch {
    pub(super) id: usize,
    pub(super) lets_pans_begin: bool,
}

/// What the text input view keeps between UIKit's calls.
pub struct TextInputIvars {
    pub(super) scroll_view: Weak<HostScrollView>,
    pub(super) sheet: Option<Weak<SheetView>>,
    pub(super) input_delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    pub(super) tokenizer: OnceCell<Retained<LineTokenizer>>,
    pub(super) content_type: Cell<Option<InputContentType>>,
    pub(super) app_touches: RefCell<Vec<AppTouch>>,
    pub(super) toolbar_touches: RefCell<Vec<usize>>,
    pub(super) watched_touches: RefCell<Vec<WatchedTouch>>,
    pub(super) app_keys: KeysAppTook,
    pub(super) edit_menu: OnceCell<Retained<UIEditMenuInteraction>>,
    pub(super) tap_watch: OnceCell<Retained<TapWatch>>,
    pub(super) handle_drag: HandleDrag,
    pub(super) floating: FloatingCaretState,
    pub(super) telling_of_app_selection: Cell<bool>,
    pub(super) undo_manager: OnceCell<Retained<AppUndoManager>>,
}
