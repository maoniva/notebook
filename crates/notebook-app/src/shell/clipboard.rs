use host_contract::{
    ClipboardContent, EventOutcome, HostTime, PLAIN_TEXT_FORMAT, RequestId, ServiceRequest,
    ServiceResult,
};
use notebook_editing::{
    FRAGMENT_FORMAT, TEXT_WITHOUT_NOTE_DATES_FORMAT, fragment_from_bytes, fragment_from_plain_text,
};
use notebook_editor::{Action, PasteStyle, Pasted};
use notebook_model::{Fragment, TextSelection};

use super::NotebookShell;

#[derive(Debug, Default)]
pub struct ClipboardRequests {
    paste: Option<(RequestId, PasteStyle)>,
    cut: Option<(RequestId, TextSelection)>,
}

impl NotebookShell {
    pub(super) fn write_clipboard(
        &mut self,
        content: ClipboardContent,
        cut: Option<TextSelection>,
    ) {
        let id = self.ask_for_service(ServiceRequest::WriteClipboard(content));
        self.count_own_copy_for_toolbar();
        if let Some(cut) = cut {
            self.clipboard.cut = Some((id, cut));
        }
    }

    pub(super) fn read_clipboard(&mut self, style: PasteStyle) {
        let id = self.ask_for_service(ServiceRequest::ReadClipboard {
            formats: formats_to_read(style),
        });
        self.clipboard.paste = Some((id, style));
    }

    fn finish_cut(&mut self, id: RequestId, result: &ServiceResult, time: HostTime) -> bool {
        let Some((_, selection)) = self.clipboard.cut.filter(|(cut, _)| *cut == id) else {
            return false;
        };
        self.clipboard.cut = None;
        let still_selected = self.model.text_selection() == Some(selection);
        if *result == ServiceResult::ClipboardWritten && still_selected {
            self.end_composition_for_own_change();
            self.apply_action(Action::CutWritten(selection), time);
        }
        true
    }

    pub(super) fn take_service_reply(
        &mut self,
        id: RequestId,
        result: ServiceResult,
        time: HostTime,
    ) -> EventOutcome {
        if self.take_key_store_reply(id, &result) {
            return EventOutcome::Handled;
        }
        if self.take_misspelled_words(id, &result)
            || self.take_suggested_spellings(id, &result)
            || self.take_typed_text_replacements(id, &result)
        {
            return EventOutcome::Handled;
        }
        if self.take_clipboard_check(id, &result)
            || self.take_clipboard_check_for_context_menu(id, &result)
            || self.finish_cut(id, &result, time)
        {
            return EventOutcome::Handled;
        }
        let Some((_, style)) = self.clipboard.paste.take_if(|(paste, _)| *paste == id) else {
            return EventOutcome::Handled;
        };
        let ServiceResult::ClipboardRead(content) = result else {
            return EventOutcome::Handled;
        };
        let Some(pasted) = pasted_in(&content, style) else {
            return EventOutcome::Handled;
        };
        self.bring_view_up_to_date();
        self.end_composition_for_own_change();
        self.apply_action(Action::PasteArrived(pasted), time);
        EventOutcome::Handled
    }
}

/// The formats of which a clipboard holds one when a paste in `style` can use it, most wanted first.
pub fn formats_that_allow_paste(style: PasteStyle) -> Vec<String> {
    match style {
        PasteStyle::Copied => vec![FRAGMENT_FORMAT.to_owned(), PLAIN_TEXT_FORMAT.to_owned()],
        PasteStyle::AtTheCaret => vec![PLAIN_TEXT_FORMAT.to_owned()],
    }
}

fn formats_to_read(style: PasteStyle) -> Vec<String> {
    let own_text_format = match style {
        PasteStyle::Copied => None,
        PasteStyle::AtTheCaret => Some(TEXT_WITHOUT_NOTE_DATES_FORMAT.to_owned()),
    };
    own_text_format
        .into_iter()
        .chain(formats_that_allow_paste(style))
        .collect()
}

fn pasted_in(content: &ClipboardContent, style: PasteStyle) -> Option<Pasted> {
    match style {
        PasteStyle::Copied => pasted_fragment(content).map(Pasted::Fragment),
        PasteStyle::AtTheCaret => content
            .representation(TEXT_WITHOUT_NOTE_DATES_FORMAT)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .or_else(|| content.plain_text())
            .map(|text| Pasted::Text(text.to_owned())),
    }
}

fn pasted_fragment(content: &ClipboardContent) -> Option<Fragment> {
    content
        .representation(FRAGMENT_FORMAT)
        .and_then(|bytes| fragment_from_bytes(bytes).ok())
        .or_else(|| content.plain_text().and_then(fragment_from_plain_text))
}
