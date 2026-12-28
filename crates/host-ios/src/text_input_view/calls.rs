use std::cell::{Cell, OnceCell, RefCell};

use host_contract::TextCommand;
use objc2::DefinedClass;
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_ui_kit::{UIColor, UIResponder, UITextInteraction, UITextInteractionMode};
use objc2_ui_kit::{UITextInputDelegate, UITextInputTokenizer};

use super::TextInputView;
use super::edge_scrolling::HandleDrag;
use super::floating::FloatingCaretState;
use super::ivars::TextInputIvars;
use super::tap_watch::TapWatch;
use crate::line_tokenizer::LineTokenizer;
use crate::scroll_view::HostScrollView;
use crate::text_positions::TextRange;
use host_apple::{ScrollerHost, Utf16Document, Utf16Range};

impl TextInputView {
    /// A view for the text in `scroll_view`'s content, with `UITextInteraction` on it.
    pub fn new(mtm: MainThreadMarker, scroll_view: &HostScrollView) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextInputIvars {
            scroll_view: Weak::from(scroll_view),
            input_delegate: RefCell::new(None),
            tokenizer: OnceCell::new(),
            content_type: Cell::new(None),
            app_touches: RefCell::new(Vec::new()),
            toolbar_touches: RefCell::new(Vec::new()),
            watched_touches: RefCell::new(Vec::new()),
            app_keys: RefCell::new(Vec::new()),
            edit_menu: OnceCell::new(),
            tap_watch: OnceCell::new(),
            handle_drag: HandleDrag::default(),
            floating: FloatingCaretState::default(),
            telling_of_app_selection: Cell::new(false),
            undo_manager: OnceCell::new(),
        });
        // SAFETY: `init` is UIView's initialiser that takes no arguments, and gives a view with an empty frame.
        let view: Retained<Self> = unsafe { msg_send![super(this), init] };
        view.setBackgroundColor(Some(&UIColor::clearColor()));
        let interaction =
            UITextInteraction::textInteractionForMode(UITextInteractionMode::Editable, mtm);
        let responder: &UIResponder = view.as_ref();
        // SAFETY: the interaction holds its text input weakly; the view holds the interaction, so it lives as long.
        unsafe { interaction.setTextInput(Some(responder)) };
        view.addInteraction(ProtocolObject::from_ref(&*interaction));
        view.take_edit_menu_and_paste();
        let tap_watch = TapWatch::new(mtm);
        view.addGestureRecognizer(&tap_watch);
        let _ = view.ivars().tap_watch.set(tap_watch);
        view
    }

    /// Lets the app's text input document answer, counted in UTF-16 code units, unless the host is busy or nothing
    /// takes text.
    pub fn with_document<R>(&self, call: impl FnOnce(&mut Utf16Document<'_>) -> R) -> Option<R> {
        self.with_document_at(|document, _| call(document))
    }

    pub(super) fn with_document_at<R>(
        &self,
        call: impl FnOnce(&mut Utf16Document<'_>, f64) -> R,
    ) -> Option<R> {
        let scroll_view = self.ivars().scroll_view.load()?;
        scroll_view
            .with_host(|host, now| {
                let offset = scroll_view.text_input_view_offset(host);
                host.with_text_input_at(now, |document| call(document, offset))
            })
            .flatten()
    }

    pub(super) fn input_delegate(
        &self,
    ) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars()
            .input_delegate
            .borrow()
            .as_ref()
            .and_then(Weak::load)
    }

    pub(super) fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
        let tokenizer = self
            .ivars()
            .tokenizer
            .get_or_init(|| LineTokenizer::new(self));
        ProtocolObject::from_retained(tokenizer.clone())
    }

    pub(super) fn send_command(&self, command: TextCommand) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(|host, now| host.send_text_command(command, now));
        }
    }

    pub(super) fn take_platform_selection(&self, range: Utf16Range) {
        if self.ivars().telling_of_app_selection.get() {
            return;
        }
        if self
            .ivars()
            .tap_watch
            .get()
            .is_some_and(|watch| watch.keeps_caret())
        {
            self.keep_selection_for_caret_tap(range);
            return;
        }
        self.note_selection_set(range);
        self.note_selection_changed_unless(range);
        self.select_and_tell(range);
    }

    pub(super) fn app_stopped_text_input(&self) -> bool {
        self.ivars().content_type.get().is_none()
    }

    pub(super) fn tell_text_input_ended(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("text input ended", "");
            scroll_view.with_host(ScrollerHost::send_text_input_ended);
        }
    }

    fn note_selection_set(&self, range: Utf16Range) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening(
                "selection set by the platform",
                &format!("start={} end={}", range.start, range.end),
            );
        }
    }

    fn note_selection_changed_unless(&self, range: Utf16Range) {
        let unchanged = self
            .selected()
            .and_then(|selected| TextRange::units_of(&selected))
            == Some(range);
        if let (false, Some(watch)) = (unchanged, self.ivars().tap_watch.get()) {
            watch.note_selection_changed();
        }
    }

    pub(super) fn note_typed(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("text typed", "");
            scroll_view.note_typing();
        }
    }

    pub(super) fn note_composing(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_typing();
        }
    }

    pub(super) fn send_typed_command(&self, command: TextCommand) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(|host, now| host.send_typed_command(command, now));
        }
    }
}
