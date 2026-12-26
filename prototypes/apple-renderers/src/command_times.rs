//! Notes every command buffer the process commits, whoever commits it, so that the graphics card's own times can be
//! read for Skia's engines as for the small renderer.
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, ProtocolObject, Sel};
use objc2::sel;
use objc2_metal::{MTLCommandBuffer, MTLCommandQueue};

struct Committed(Retained<ProtocolObject<dyn MTLCommandBuffer>>);
// SAFETY: Metal's command buffers may be read from any thread.
unsafe impl Send for Committed {}

static ORIGINAL_COMMIT: AtomicUsize = AtomicUsize::new(0);
static COMMITTED: Mutex<Vec<Committed>> = Mutex::new(Vec::new());

unsafe extern "C-unwind" fn commit_noted(this: *mut AnyObject, selector: Sel) {
    // SAFETY: `this` is the command buffer being committed, and the original has the method's signature.
    unsafe {
        if let Some(buffer) = Retained::retain(this.cast::<ProtocolObject<dyn MTLCommandBuffer>>())
        {
            COMMITTED.lock().unwrap().push(Committed(buffer));
        }
        let original: unsafe extern "C-unwind" fn(*mut AnyObject, Sel) =
            std::mem::transmute(ORIGINAL_COMMIT.load(Ordering::Acquire));
        original(this, selector);
    }
}

pub fn note_commits(queue: &ProtocolObject<dyn MTLCommandQueue>) {
    if ORIGINAL_COMMIT.load(Ordering::Acquire) != 0 {
        return;
    }
    let buffer = queue.commandBuffer().expect("a command buffer");
    let object: &AnyObject = buffer.as_ref();
    let method = object
        .class()
        .instance_method(sel!(commit))
        .expect("commit");
    ORIGINAL_COMMIT.store(
        method.implementation() as *const () as usize,
        Ordering::Release,
    );
    // SAFETY: the replacement has the method's own signature.
    unsafe {
        let _original = method.set_implementation(std::mem::transmute::<
            unsafe extern "C-unwind" fn(*mut AnyObject, Sel),
            Imp,
        >(commit_noted));
    }
}

/// How long the graphics card worked on what was committed since this was last asked, in milliseconds, and how many
/// command buffers that was. Waits for them.
pub fn card_ms() -> (f64, usize) {
    let committed = std::mem::take(&mut *COMMITTED.lock().unwrap());
    let mut spans: Vec<(f64, f64)> = committed
        .iter()
        .map(|Committed(buffer)| {
            buffer.waitUntilCompleted();
            (buffer.GPUStartTime(), buffer.GPUEndTime())
        })
        .filter(|(start, end)| end > start)
        .collect();
    spans.sort_by(|one, other| one.0.total_cmp(&other.0));
    let (mut busy, mut until) = (0.0, 0.0);
    for (start, end) in spans {
        busy += (end - f64::max(start, until)).max(0.0);
        until = f64::max(until, end);
    }
    (busy * 1e3, committed.len())
}
