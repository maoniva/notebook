use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HostRequest, HostTime,
    PLAIN_TEXT_FORMAT, RequestId, ServiceRequest, ServiceResult,
};
use notebook_editing::{
    Edit, FRAGMENT_FORMAT, FragmentPut, StepJoining, fragment_bytes, fragment_from_bytes,
    fragment_from_plain_text, fragment_plain_text, lift_fragment, selection_in_order,
};
use notebook_model::{Formats, Fragment};

use super::NotebookApp;

#[derive(Debug, Default)]
pub struct ClipboardRequests {
    next_id: u64,
    paste: Option<RequestId>,
}

impl ClipboardRequests {
    const fn new_id(&mut self) -> RequestId {
        self.next_id += 1;
        RequestId(self.next_id)
    }
}

impl NotebookApp {
    pub(super) fn copy_selection(&mut self, delete: bool, time: HostTime) -> EventOutcome {
        let Some(selection) = self.selection else {
            return EventOutcome::Ignored;
        };
        let Ok(fragment) = lift_fragment(self.library.loaded_run(), selection) else {
            return EventOutcome::Ignored;
        };
        let content = ClipboardContent {
            representations: vec![
                ClipboardRepresentation {
                    format: FRAGMENT_FORMAT.to_owned(),
                    bytes: fragment_bytes(&fragment),
                },
                ClipboardRepresentation::plain_text(&fragment_plain_text(&fragment)),
            ],
        };
        let id = self.clipboard.new_id();
        self.requests.push(HostRequest::Service {
            id,
            service: ServiceRequest::WriteClipboard(content),
        });
        if delete && self.delete_selection_alone() {
            self.show_selection_moved(time, true);
        }
        EventOutcome::Handled
    }

    fn delete_selection_alone(&mut self) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let Ok((start, end)) = selection_in_order(self.library.loaded_run(), selection) else {
            return false;
        };
        let edit = Edit::ReplaceAcross {
            start,
            end,
            text: String::new(),
            formats: Formats::NONE,
        };
        self.apply_edit_joining(&edit, StepJoining::Alone)
    }

    pub(super) fn ask_to_paste(&mut self) -> EventOutcome {
        if self.selection.is_none() {
            return EventOutcome::Ignored;
        }
        let id = self.clipboard.new_id();
        self.clipboard.paste = Some(id);
        self.requests.push(HostRequest::Service {
            id,
            service: ServiceRequest::ReadClipboard {
                formats: vec![FRAGMENT_FORMAT.to_owned(), PLAIN_TEXT_FORMAT.to_owned()],
            },
        });
        EventOutcome::Handled
    }

    pub(super) fn take_service_reply(
        &mut self,
        id: RequestId,
        result: ServiceResult,
        time: HostTime,
    ) -> EventOutcome {
        if self.clipboard.paste != Some(id) {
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
        self.held_typing_format = None;
        if self.put_fragment(fragment) {
            self.show_selection_moved(time, true);
        }
        EventOutcome::Handled
    }

    fn put_fragment(&mut self, fragment: Fragment) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        self.load_blocks_beside(selection.head);
        self.load_blocks_beside(selection.anchor);
        let Ok((start, end)) = selection_in_order(self.library.loaded_run(), selection) else {
            return false;
        };
        let new_blocks = (1..fragment.blocks().len())
            .map(|_| self.new_block_id())
            .collect();
        let edit = Edit::PutFragment(FragmentPut {
            start,
            end,
            fragment,
            new_blocks,
        });
        self.apply_edit_joining(&edit, StepJoining::Alone)
    }
}

fn pasted_fragment(content: &ClipboardContent) -> Option<Fragment> {
    content
        .representation(FRAGMENT_FORMAT)
        .and_then(|bytes| fragment_from_bytes(bytes).ok())
        .or_else(|| content.plain_text().and_then(fragment_from_plain_text))
}
