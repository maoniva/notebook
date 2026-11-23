//! The sync contract: what passes between `notebook-app` and the sync engine that stands behind it, whichever engine
//! that is. The app holds [`SyncEngine`], its end of a [`SyncEngineLink`], sends it [`ToEngine`] and takes [`ToApp`]
//! back when the interface thread is woken. Content from another device enters only as storage's
//! [`RemoteChange`](notebook_store::RemoteChange). `docs/design/sync.md`, "The sync contract", gives the rules every
//! engine keeps.

mod key_store;
mod messages;
mod sync_engine;

pub use key_store::{KeyStore, KeyStoreAnswer, KeyStoreRequest, SecretBytes};
pub use messages::{RemoteChangeNumber, SyncStatus, ToApp, ToEngine};
pub use sync_engine::{EngineWake, SyncEngine, SyncEngineEnded, SyncEngineLink};
