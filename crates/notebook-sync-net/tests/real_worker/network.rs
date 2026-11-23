use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

/// A network between a device and the Worker that a test cuts: it passes every connection through to the Worker
/// while it is up, and drops each one, and every connection made while it is down.
pub struct CuttableNetwork {
    port: u16,
    shared: Arc<Shared>,
}

struct Shared {
    up: AtomicBool,
    cut_after_push: AtomicBool,
    connections: Mutex<Vec<TcpStream>>,
}

impl Shared {
    fn cut(&self) {
        self.up.store(false, Ordering::SeqCst);
        let connections = std::mem::take(
            &mut *self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for connection in connections {
            let _gone = connection.shutdown(Shutdown::Both);
        }
    }
}

impl CuttableNetwork {
    /// A network to the Worker at `worker`, given as `host:port`, that is up.
    pub fn to(worker: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port for the network");
        let port = listener.local_addr().expect("the network's port").port();
        let shared = Arc::new(Shared {
            up: AtomicBool::new(true),
            cut_after_push: AtomicBool::new(false),
            connections: Mutex::new(Vec::new()),
        });
        let accepting = Arc::clone(&shared);
        let worker = worker.to_owned();
        thread::spawn(move || {
            for device_side in listener.incoming().flatten() {
                if !accepting.up.load(Ordering::SeqCst) {
                    continue;
                }
                let Ok(worker_side) = TcpStream::connect(&worker) else {
                    continue;
                };
                pass_through(&accepting, device_side, worker_side);
            }
        });
        Self { port, shared }
    }

    /// The address a device reaches the Worker at through this network.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Cuts the network once the Worker has answered the next push, before its reply reaches the device.
    pub fn cut_after_next_push(&self) {
        self.shared.cut_after_push.store(true, Ordering::SeqCst);
    }

    /// Whether the network is up.
    pub fn is_up(&self) -> bool {
        self.shared.up.load(Ordering::SeqCst)
    }

    /// Brings the network back.
    pub fn bring_back(&self) {
        self.shared.up.store(true, Ordering::SeqCst);
    }
}

fn pass_through(shared: &Arc<Shared>, device_side: TcpStream, worker_side: TcpStream) {
    let clones = (
        device_side.try_clone(),
        worker_side.try_clone(),
        device_side.try_clone(),
        worker_side.try_clone(),
    );
    let (Ok(device_reader), Ok(worker_writer), Ok(device_kept), Ok(worker_kept)) = clones else {
        return;
    };
    {
        let mut connections = shared
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connections.push(device_kept);
        connections.push(worker_kept);
    };
    let pushing = Arc::new(AtomicBool::new(false));
    let upward = (Arc::clone(shared), Arc::clone(&pushing));
    thread::spawn(move || {
        let (shared, pushing) = upward;
        copy(device_reader, worker_writer, |bytes| {
            if shared.cut_after_push.load(Ordering::SeqCst)
                && bytes.windows(14).any(|window| window == b"/push HTTP/1.1")
            {
                shared.cut_after_push.store(false, Ordering::SeqCst);
                pushing.store(true, Ordering::SeqCst);
            }
            true
        });
    });
    let downward = Arc::clone(shared);
    thread::spawn(move || {
        copy(worker_side, device_side, |_bytes| {
            if pushing.load(Ordering::SeqCst) {
                downward.cut();
                return false;
            }
            true
        });
    });
}

fn copy(mut from: TcpStream, mut to: TcpStream, mut passes: impl FnMut(&[u8]) -> bool) {
    let mut buffer = [0; 16 * 1024];
    while let Ok(read) = from.read(&mut buffer) {
        if read == 0 || !passes(&buffer[..read]) || to.write_all(&buffer[..read]).is_err() {
            break;
        }
    }
    let _gone = to.shutdown(Shutdown::Both);
    let _gone = from.shutdown(Shutdown::Both);
}
