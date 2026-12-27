use notebook_model::NotebookId;
use notebook_store::{ChangeNumber, ContentId, RemoteChange, RemoteItem};
use notebook_sync_contract::{RemoteChangeNumber, ToApp};
use sync_protocol::Cursor;

use super::{AfterApplying, RoundState, RoundStep, SyncRounds};
use crate::part_work::{ReceiptRecord, SyncPartWork, SyncReceipt};
use crate::pulling::PulledRecord;

/// The page of a pull that waits for the starter notebook to be dropped before it is applied.
#[derive(Debug)]
pub struct PageAfterDrop {
    records: Vec<PulledRecord>,
    cursor: Cursor,
    then: AfterApplying,
}

impl SyncRounds {
    pub(super) fn apply_page(
        &mut self,
        records: Vec<PulledRecord>,
        cursor: Cursor,
        then: AfterApplying,
    ) {
        let brings_a_notebook = |starter: &NotebookId| {
            records.iter().any(|record| {
                record.copy.is_some()
                    && matches!(record.id, ContentId::Notebook(notebook) if notebook != *starter)
            })
        };
        match self.starter.filter(brings_a_notebook) {
            Some(starter) => {
                self.starter = None;
                self.state = RoundState::DroppingStarter {
                    change: None,
                    page: PageAfterDrop {
                        records,
                        cursor,
                        then,
                    },
                };
                self.steps
                    .push_back(RoundStep::RunPartWork(SyncPartWork::ReadStarterToDrop(
                        starter,
                    )));
            }
            None => self.start_applying(records, Some(cursor), then),
        }
    }

    pub(super) fn drop_starter(
        &mut self,
        removed: Vec<(ContentId, Option<ChangeNumber>)>,
        page: PageAfterDrop,
    ) {
        if removed.is_empty() {
            self.applied_starter_drop(page);
            return;
        }
        let records = removed
            .iter()
            .map(|(id, _)| (*id, ReceiptRecord::Gone))
            .collect();
        let last = removed.len() - 1;
        let items = (removed.into_iter().enumerate())
            .map(|(place, (id, read_change_number))| RemoteItem {
                written_with_next: place < last,
                ..RemoteItem::alone(id, None, read_change_number, false)
            })
            .collect();
        let change = RemoteChangeNumber(self.next_change);
        self.next_change += 1;
        self.state = RoundState::DroppingStarter {
            change: Some(change),
            page,
        };
        self.steps.push_back(RoundStep::Tell(ToApp::RemoteChange {
            change,
            remote_change: RemoteChange {
                items,
                receipt: Box::new(SyncReceipt {
                    records,
                    cursor: None,
                }),
            },
        }));
    }

    pub(super) fn applied_starter_drop(&mut self, page: PageAfterDrop) {
        self.start_applying(page.records, Some(page.cursor), page.then);
    }
}
