use std::cell::{Cell, OnceCell, RefCell};

use host_contract::{App, TextCommand};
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
use crate::key_presses::KeysAppTook;
use crate::line_tokenizer::LineTokenizer;
use crate::platform_sheet::SheetView;
use crate::scroll_view::HostScrollView;
use crate::text_input_place::{TextInputPlace, ViewOffset};
use crate::text_positions::TextRange;
use host_apple::{ScrollerHost, Utf16Document, Utf16Range};

fn follow_drag_away(sheet: &SheetView, scroll_view: &HostScrollView) {
    let weak_scroll_view = Weak::new(scroll_view);
    let is_followed = sheet.follow_drag_away(move || {
        if let Some(scroll_view) = weak_scroll_view.load() {
            scroll_view.end_text_input_if_the_sheet_kept_no_keyboard();
        }
    });
    if !is_followed {
        scroll_view.note_happening("end of the sheet's drag is not told", "");
    }
}

impl TextInputView {
    /// A view for the text in `scroll_view`'s content, with `UITextInteraction` on it.
    pub fn new(mtm: MainThreadMarker, scroll_view: &HostScrollView) -> Retained<Self> {
        Self::lying_in(mtm, scroll_view, None)
    }

    /// A view for the text in the sheet area, which is to cover `sheet`, with `UITextInteraction` on it. It takes the
    /// fingers that go down on text alone, and leaves the others to `sheet`.
    pub fn in_sheet(
        mtm: MainThreadMarker,
        scroll_view: &HostScrollView,
        sheet: &SheetView,
    ) -> Retained<Self> {
        Self::lying_in(mtm, scroll_view, Some(Weak::from(sheet)))
    }

    fn lying_in(
        mtm: MainThreadMarker,
        scroll_view: &HostScrollView,
        sheet: Option<Weak<SheetView>>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextInputIvars {
            scroll_view: Weak::from(scroll_view),
            sheet,
            input_delegate: RefCell::new(None),
            tokenizer: OnceCell::new(),
            content_type: Cell::new(None),
            app_touches: RefCell::new(Vec::new()),
            toolbar_touches: RefCell::new(Vec::new()),
            watched_touches: RefCell::new(Vec::new()),
            app_keys: KeysAppTook::default(),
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

    /// Where the text lies that this view answers for.
    pub fn place(&self) -> TextInputPlace {
        if self.ivars().sheet.is_some() {
            TextInputPlace::SheetArea
        } else {
            TextInputPlace::AppArea
        }
    }

    pub(super) fn view_offset(
        &self,
        scroll_view: &HostScrollView,
        host: &ScrollerHost<Box<dyn App>>,
    ) -> ViewOffset {
        self.place()
            .view_offset(scroll_view.text_input_view_offset(host))
    }

    /// Lets the app's text input document answer, counted in UTF-16 code units, unless the host is busy, nothing takes
    /// text or the text lies where the host's other text input view does.
    pub fn with_document<R>(&self, call: impl FnOnce(&mut Utf16Document<'_>) -> R) -> Option<R> {
        self.with_document_at(|document, _| call(document))
    }

    pub(super) fn with_document_at<R>(
        &self,
        call: impl FnOnce(&mut Utf16Document<'_>, ViewOffset) -> R,
    ) -> Option<R> {
        let scroll_view = self.ivars().scroll_view.load()?;
        if scroll_view.text_input_place() != self.place() {
            return None;
        }
        scroll_view
            .with_host(|host, now| {
                let offset = self.view_offset(&scroll_view, host);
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

    pub(super) fn tell_text_input_ended_unless_the_sheet_moves_away(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            if let Some(sheet) = self.sheet()
                && (sheet.is_gone_or_closed() || sheet.is_dragged_away())
            {
                scroll_view.note_happening("keyboard left with the sheet", "");
                scroll_view.note_keyboard_left_with_the_sheet();
                if !sheet.is_gone_or_closed() {
                    follow_drag_away(&sheet, &scroll_view);
                }
                return;
            }
            scroll_view.tell_text_input_ended();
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
