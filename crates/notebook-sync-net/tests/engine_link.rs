use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use notebook_sync_contract::{
    EngineWake, SyncEngineEnded, SyncEngineLink, SyncStatus, ToApp, ToEngine,
};
use notebook_sync_net::{AppOutbox, Arrival, ThreadLink};

#[test]
fn the_link_wakes_the_app_once_at_once_and_once_for_each_message_and_sends_without_waiting() {
    let (arrivals, received) = mpsc::channel();
    let outbox = Arc::new(AppOutbox::default());
    let link = ThreadLink::new(arrivals, Arc::clone(&outbox));
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    let mut wakes_seen = Vec::new();

    link.wake_on_message(EngineWake::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    wakes_seen.push(wakes.load(Ordering::SeqCst));
    outbox.put(ToApp::Status(SyncStatus::Syncing));
    wakes_seen.push(wakes.load(Ordering::SeqCst));
    outbox.put(ToApp::Status(SyncStatus::UpToDate));
    wakes_seen.push(wakes.load(Ordering::SeqCst));
    let sent_unread = link.send(ToEngine::Foreground);
    let taken = [link.try_receive(), link.try_receive(), link.try_receive()];
    let arrived = matches!(
        received.try_recv(),
        Ok(Arrival::FromApp(ToEngine::Foreground))
    );
    drop(received);
    let sent_after_the_end = link.send(ToEngine::Saved);

    assert_eq!(
        (
            wakes_seen,
            sent_unread,
            taken.map(|message| match message {
                Some(ToApp::Status(SyncStatus::Syncing)) => "syncing",
                Some(ToApp::Status(SyncStatus::UpToDate)) => "up to date",
                Some(_) => "another message",
                None => "none",
            }),
            arrived,
            sent_after_the_end,
        ),
        (
            vec![1, 2, 3],
            Ok(()),
            ["syncing", "up to date", "none"],
            true,
            Err(SyncEngineEnded)
        )
    );
}
