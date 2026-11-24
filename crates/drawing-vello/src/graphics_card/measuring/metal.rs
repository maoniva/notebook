//! What measuring reaches of Metal itself, under the graphics library: the device and the queue, and a marker
//! committed on the queue after a frame's commands.

use std::ptr::NonNull;
use std::time::Instant;

use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLCommandBuffer, MTLCommandQueue, MTLDevice};

use super::{Marker, finish_marker, new_marker};

/// The Metal queue the graphics library submits to, or `None` when it does not draw with Metal.
pub(super) fn metal_queue(
    queue: &wgpu::Queue,
) -> Option<Retained<ProtocolObject<dyn MTLCommandQueue>>> {
    // SAFETY: the queue is only retained here, and used afterwards as Metal allows any thread to use a command
    // queue; nothing of the graphics library's own state is touched.
    let metal = unsafe { queue.as_hal::<wgpu::hal::api::Metal>() }?;
    Some(metal.as_raw().retain())
}

/// The Metal device the graphics library draws with, or `None` when it does not draw with Metal.
pub(super) fn metal_device(
    device: &wgpu::Device,
) -> Option<Retained<ProtocolObject<dyn MTLDevice>>> {
    // SAFETY: the device is only retained here; nothing of the graphics library's own state is touched.
    let metal = unsafe { device.as_hal::<wgpu::hal::api::Metal>() }?;
    Some(metal.raw_device().clone())
}

/// An empty command buffer on `queue` whose completed handler finishes a new marker with the time since now. Metal
/// runs a queue's command buffers in the order they were committed, so the handler is called once the commands
/// committed before it have finished. The buffer is not committed yet.
pub(super) fn marker_buffer(
    queue: &ProtocolObject<dyn MTLCommandQueue>,
) -> Option<(Retained<ProtocolObject<dyn MTLCommandBuffer>>, Marker)> {
    let buffer = queue.commandBuffer()?;
    let marker = new_marker();
    let submitted = Instant::now();
    let finished = block2::RcBlock::new(
        move |_buffer: NonNull<ProtocolObject<dyn MTLCommandBuffer>>| {
            finish_marker(marker, submitted.elapsed());
        },
    );
    // SAFETY: the handler is a block taking the command buffer, as Metal calls it, once, on a thread of its own;
    // Metal copies the block, and what it captures is plain data.
    unsafe { buffer.addCompletedHandler(block2::RcBlock::as_ptr(&finished)) };
    Some((buffer, marker))
}

/// Commits a marker on the Metal queue under `queue`, straight after the commands just submitted to it.
pub(super) fn commit_marker_after(queue: &wgpu::Queue) -> Option<Marker> {
    let queue = metal_queue(queue)?;
    let (buffer, marker) = marker_buffer(&queue)?;
    buffer.commit();
    Some(marker)
}
