//! Verifies that observers can register additional observers and dispatch events
//! during notification without blocking on the store's locks.
#![cfg(not(target_arch = "wasm32"))]

use aid_mvvm_bindings_spike::{Event, Snapshot, SpikeStore, StateObserver};
use std::error::Error;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::Duration;

struct Counter {
    calls: Arc<AtomicU32>,
}

impl StateObserver for Counter {
    fn on_snapshot(&self, _snapshot: Snapshot) {
        self.calls.fetch_add(1, Ordering::SeqCst);
    }
}

struct ReentrantObserver {
    store: Weak<SpikeStore>,
    seen: Arc<Mutex<Vec<u32>>>,
    additional_calls: Arc<AtomicU32>,
}

impl StateObserver for ReentrantObserver {
    fn on_snapshot(&self, snapshot: Snapshot) {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(snapshot.revision);
        }
        if snapshot.revision == 1
            && let Some(store) = self.store.upgrade()
        {
            store.add_observer(Box::new(Counter {
                calls: Arc::clone(&self.additional_calls),
            }));
            let _ = store.dispatch_event(Event::GoBack);
        }
    }
}

#[test]
fn observer_registering_and_dispatching_during_notification_completes() -> Result<(), Box<dyn Error>>
{
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let store = Arc::new(SpikeStore::new_initial());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let additional_calls = Arc::new(AtomicU32::new(0));
        store.add_observer(Box::new(ReentrantObserver {
            store: Arc::downgrade(&store),
            seen: Arc::clone(&seen),
            additional_calls: Arc::clone(&additional_calls),
        }));
        let result = store.dispatch_event(Event::OpenSettings).map(|_| ());
        let revisions = seen.lock().map(|v| v.clone()).unwrap_or_default();
        let _ = store.dispatch_event(Event::OpenSettings);
        let _ = sender.send((
            result.is_ok(),
            revisions,
            additional_calls.load(Ordering::SeqCst),
            store.current_snapshot().revision,
        ));
    });
    let (ok, revisions, additional_calls, final_revision) =
        receiver.recv_timeout(Duration::from_secs(5))?;
    assert!(ok);
    assert_eq!(revisions, vec![1, 2]);
    assert_eq!(additional_calls, 2);
    assert_eq!(final_revision, 3);
    Ok(())
}
