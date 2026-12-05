use notebook_sync::{AccountRequest, RoundEnding, SyncPartWork};
use notebook_sync_contract::{KeyStoreRequest, SyncStatus};

/// Where a round the harness steps stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundEnd {
    /// When the engine rests.
    AtRest,
    /// When the engine would store the bases of a push the server saved: the device crashes there.
    CrashBeforeBasesAreStored,
    /// When the engine rests, the reply to its first push lost after the server did its work.
    AtRestLosingThePushReply,
    /// When the engine rests, each request it sent taking this many milliseconds of the device's clock.
    AtRestWithRequestsTaking(u64),
    /// When the engine would run the first piece of part work of this kind, as [`super::TimedPartWork`] names it:
    /// the device crashes there.
    CrashBeforePartWork(&'static str),
    /// Once storage has written this many remote changes: the device crashes there, before the engine hears of the
    /// last.
    CrashAfterRemoteChanges(usize),
}

/// What a round the harness stepped did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoundDone {
    /// How many items each remote change the engine sent held, in order.
    pub remote_changes: Vec<usize>,
    /// How many records the server saved or deleted.
    pub records_pushed: usize,
    /// How many pulls the engine sent.
    pub pulls: usize,
    /// How many pushes the engine sent.
    pub pushes: usize,
    /// Whether the device crashed where it was asked to.
    pub crashed: bool,
    /// Whether the reply to a push was lost, as it was asked to be.
    pub push_reply_lost: bool,
    /// Each sync status the engine told the app, in order.
    pub statuses: Vec<SyncStatus>,
    /// How each round the engine ran ended, in order.
    pub endings: Vec<RoundEnding>,
    /// How many records each piece of part work queued beside a record answered `tombstone`, in order.
    pub queued_beside_tombstones: Vec<usize>,
    /// Each request the engine sent the key store, in order.
    pub key_store_requests: Vec<KeyStoreRequest>,
    /// Each request of joining the engine sent the server, in order.
    pub account_requests: Vec<AccountRequest>,
    /// Each piece of part work the engine ran, in order.
    pub part_work: Vec<SyncPartWork>,
}

impl RoundDone {
    /// Whether the round changed anything on the device or the server.
    #[must_use]
    pub const fn changed_anything(&self) -> bool {
        !self.remote_changes.is_empty() || self.records_pushed > 0
    }
}
