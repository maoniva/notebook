use std::collections::VecDeque;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use notebook_model::{Block, BlockId, NoteBlock};
use notebook_store::{
    Content, ContentId, PartTransaction, PartWork, PartWorkSender, RemoteChange,
    RemoteChangeReceipt, RemoteItem, StoreError, StoredContent,
};
use notebook_sync_contract::{
    EngineWake, RemoteChangeNumber, SyncEngine, SyncEngineEnded, SyncEngineLink, ToApp, ToEngine,
};

/// A sync engine the script plays, with no engine and no server behind it: it sends the app what the script's steps
/// say, each remote change read from the library file as another device would have read it, and takes every message
/// the app sends.
#[derive(Debug)]
pub struct ScriptedSync {
    part_work: PartWorkSender,
    link: Arc<Mutex<LinkQueues>>,
    changes_sent: u64,
}

#[derive(Debug, Default)]
struct LinkQueues {
    to_app: VecDeque<ToApp>,
    wake: Option<EngineWake>,
}

#[derive(Debug)]
struct ScriptedLink(Arc<Mutex<LinkQueues>>);

impl SyncEngineLink for ScriptedLink {
    fn send(&self, _message: ToEngine) -> Result<(), SyncEngineEnded> {
        Ok(())
    }

    fn try_receive(&self) -> Option<ToApp> {
        lock(&self.0).to_app.pop_front()
    }

    fn wake_on_message(&self, wake: EngineWake) {
        lock(&self.0).wake = Some(wake.clone());
        wake.wake();
    }
}

fn lock(queues: &Mutex<LinkQueues>) -> MutexGuard<'_, LinkQueues> {
    queues.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ScriptedSync {
    /// A scripted engine reading through `part_work`, and the app's end of its link.
    pub fn new(part_work: PartWorkSender) -> (Self, SyncEngine) {
        let link = Arc::new(Mutex::new(LinkQueues::default()));
        let engine = SyncEngine::over(ScriptedLink(Arc::clone(&link)));
        let scripted = Self {
            part_work,
            link,
            changes_sent: 0,
        };
        (scripted, engine)
    }

    /// Sends the app a remote change that puts `text` in `block`, keeping the rest of the block as stored, against
    /// the change number the change queue holds for it now, and wakes the app.
    pub fn put_block_text(&mut self, block: BlockId, text: &str) -> Result<(), String> {
        let stored = self.read_stored(ContentId::Block(block))?;
        let Some(Content::Block(note_block)) = stored.content else {
            return Err(format!("the library file holds no block {block:?}"));
        };
        let mut parts = note_block.block.into_parts();
        text.clone_into(&mut parts.text);
        parts.spans = Vec::new();
        let block = Block::new(parts).map_err(|error| error.to_string())?;
        let item = RemoteItem {
            id: ContentId::Block(block.id()),
            value: Some(Content::Block(NoteBlock {
                note: note_block.note,
                block,
            })),
            read_change_number: stored.change_number,
            stays_queued: false,
            written_with_next: false,
        };
        self.changes_sent += 1;
        let message = ToApp::RemoteChange {
            change: RemoteChangeNumber(self.changes_sent),
            remote_change: RemoteChange {
                items: vec![item],
                receipt: Box::new(NoReceipt),
            },
        };
        self.send(message);
        Ok(())
    }

    /// Sends the app `message` and wakes it, as an engine's thread does.
    pub fn send(&self, message: ToApp) {
        let wake = {
            let mut queues = lock(&self.link);
            queues.to_app.push_back(message);
            queues.wake.clone()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn read_stored(&self, content: ContentId) -> Result<StoredContent, String> {
        let (answer, answered) = mpsc::channel();
        self.part_work
            .send(Box::new(ReadContent {
                content,
                stored: None,
                answer,
            }))
            .map_err(|ended| format!("the library file cannot be read: {ended}"))?;
        answered
            .recv()
            .map_err(|unanswered| format!("the library file cannot be read: {unanswered}"))?
            .map_err(|error| format!("the library file cannot be read: {error}"))
    }
}

struct ReadContent {
    content: ContentId,
    stored: Option<StoredContent>,
    answer: Sender<Result<StoredContent, StoreError>>,
}

impl PartWork for ReadContent {
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError> {
        self.stored = Some(transaction.read_content(self.content)?);
        Ok(())
    }

    fn finish(self: Box<Self>, outcome: Result<(), StoreError>) {
        let Self { stored, answer, .. } = *self;
        let read = outcome.and_then(|()| {
            stored.ok_or_else(|| StoreError::BadRow("the read did not run".to_owned()))
        });
        let _sent_unless_the_step_stopped_waiting = answer.send(read);
    }
}

struct NoReceipt;

impl RemoteChangeReceipt for NoReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        _written: &[ContentId],
    ) -> Result<(), StoreError> {
        Ok(())
    }
}
