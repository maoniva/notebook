use host_contract::{
    ClipboardContent, EventOutcome, HostTime, PLAIN_TEXT_FORMAT, RequestId, ServiceRequest,
    ServiceResult,
};
use notebook_editing::{FRAGMENT_FORMAT, fragment_from_bytes, fragment_from_plain_text};
use notebook_editor::Action;
use notebook_model::{Fragment, Selection};

use super::NotebookShell;

#[derive(Debug, Default)]
pub struct ClipboardRequests {
    paste: Option<RequestId>,
    pub(super) field_paste: Option<RequestId>,
    cut: Option<(RequestId, Selection)>,
}

impl NotebookShell {
    pub(super) fn write_clipboard(&mut self, content: ClipboardContent, cut: Option<Selection>) {
        let id = self.ask_for_service(ServiceRequest::WriteClipboard(content));
        self.count_own_copy_for_toolbar();
        if let Some(cut) = cut {
            self.clipboard.cut = Some((id, cut));
        }
    }

    pub(super) fn read_clipboard(&mut self) {
        let id = self.ask_for_service(ServiceRequest::ReadClipboard {
            formats: vec![FRAGMENT_FORMAT.to_owned(), PLAIN_TEXT_FORMAT.to_owned()],
        });
        self.clipboard.paste = Some(id);
    }

    fn finish_cut(&mut self, id: RequestId, result: &ServiceResult, time: HostTime) -> bool {
        let Some((_, selection)) = self.clipboard.cut.filter(|(cut, _)| *cut == id) else {
            return false;
        };
        self.clipboard.cut = None;
        let still_selected = self.model.selection() == Some(selection);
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
        if self.clipboard.field_paste == Some(id) {
            self.clipboard.field_paste = None;
            if let ServiceResult::ClipboardRead(content) = &result
                && let Some(text) = content.plain_text()
            {
                if self.dialog_shows() {
                    self.paste_into_dialog(text);
                } else {
                    self.paste_into_search_field(text);
                }
            }
            return EventOutcome::Handled;
        }
        if self.take_clipboard_check(id, &result)
            || self.finish_cut(id, &result, time)
            || self.clipboard.paste != Some(id)
        {
            return EventOutcome::Handled;
        }
        self.clipboard.paste = None;
        let ServiceResult::ClipboardRead(content) = result else {
            return EventOutcome::Handled;
        };
        let Some(fragment) = pasted_fragment(&content) else {
            return EventOutcome::Handled;
        };
        self.bring_view_up_to_date();
        self.end_composition_for_own_change();
        self.apply_action(Action::PasteArrived(fragment), time);
        EventOutcome::Handled
    }
}

fn pasted_fragment(content: &ClipboardContent) -> Option<Fragment> {
    content
        .representation(FRAGMENT_FORMAT)
        .and_then(|bytes| fragment_from_bytes(bytes).ok())
        .or_else(|| content.plain_text().and_then(fragment_from_plain_text))
}
