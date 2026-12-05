//! Tests of `notebook-sync-contract`: the app's end passes messages through its link, in order, and a secret's bytes
//! print as their count alone.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use notebook_sync_contract::{
    EngineWake, KeyStore, KeyStoreAnswer, KeyStoreRequest, SecretBytes, SyncEngine,
    SyncEngineEnded, SyncEngineLink, SyncStatus, ToApp, ToEngine,
};

#[derive(Debug, Default)]
struct ScriptedLink {
    sent: Arc<Mutex<Vec<ToEngine>>>,
    ready: Mutex<VecDeque<ToApp>>,
}

impl SyncEngineLink for ScriptedLink {
    fn send(&self, message: ToEngine) -> Result<(), SyncEngineEnded> {
        self.sent.lock().expect("the sent messages").push(message);
        Ok(())
    }

    fn try_receive(&self) -> Option<ToApp> {
        self.ready.lock().expect("the ready messages").pop_front()
    }

    fn wake_on_message(&self, wake: EngineWake) {
        wake.wake();
    }
}

#[test]
fn the_apps_end_sends_through_its_link_and_takes_what_is_ready_in_order() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let link = ScriptedLink {
        sent: Arc::clone(&sent),
        ready: Mutex::new(VecDeque::from([
            ToApp::Status(SyncStatus::Syncing),
            ToApp::Status(SyncStatus::UpToDate),
        ])),
    };
    let engine = SyncEngine::over(link);
    engine
        .send(ToEngine::Foreground)
        .expect("the engine takes it");
    engine.send(ToEngine::Saved).expect("the engine takes it");
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    engine.wake_on_message(EngineWake::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    assert_eq!(
        *sent.lock().expect("the sent messages"),
        [ToEngine::Foreground, ToEngine::Saved]
    );
    assert!(matches!(
        engine.try_receive(),
        Some(ToApp::Status(SyncStatus::Syncing))
    ));
    assert!(matches!(
        engine.try_receive(),
        Some(ToApp::Status(SyncStatus::UpToDate))
    ));
    assert!(engine.try_receive().is_none());
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
}

#[test]
fn secret_bytes_print_as_their_count_alone() {
    assert_eq!(
        [
            format!(
                "{:?}",
                KeyStoreRequest::Write {
                    store: KeyStore::LibraryKeys,
                    account: "a".into(),
                    value: SecretBytes(vec![1, 2, 3]),
                }
            ),
            format!(
                "{:?}",
                KeyStoreAnswer::Read(vec![("a".into(), SecretBytes(vec![1, 2, 3]))])
            ),
            format!(
                "{:?}",
                KeyStoreAnswer::AlreadyThere(SecretBytes(vec![1, 2, 3]))
            ),
        ],
        [
            r#"Write { store: LibraryKeys, account: "a", value: SecretBytes(3 bytes) }"#,
            r#"Read([("a", SecretBytes(3 bytes))])"#,
            "AlreadyThere(SecretBytes(3 bytes))",
        ]
    );
}
