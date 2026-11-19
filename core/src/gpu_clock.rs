use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use vello::wgpu;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuSample {
    pub frame: u64,
    pub ms: f64,
}

#[derive(Clone, Default)]
pub struct GpuClock {
    done: Arc<Mutex<VecDeque<GpuSample>>>,
}

pub const KEEP_SAMPLES: usize = 4096;

impl GpuClock {
    pub fn record(&self, sample: GpuSample) {
        let Ok(mut done) = self.done.lock() else {
            return;
        };
        if done.len() == KEEP_SAMPLES {
            done.pop_front();
        }
        done.push_back(sample);
    }

    pub fn drain(&self) -> Vec<GpuSample> {
        self.done.lock().map(|mut done| done.drain(..).collect()).unwrap_or_default()
    }

    #[cfg(target_vendor = "apple")]
    pub fn watch(&self, encoder: &mut wgpu::CommandEncoder, frame: u64, submitted: f64) {
        use objc2_metal::MTLCommandBuffer;
        let clock = self.clone();
        let block = block2::RcBlock::new(move |buffer: std::ptr::NonNull<objc2::runtime::ProtocolObject<dyn MTLCommandBuffer>>| {
            let end = unsafe { buffer.as_ref() }.GPUEndTime();
            let end = if end > 0.0 { end } else { host_seconds() };
            clock.record(GpuSample {
                frame,
                ms: (end - submitted) * 1000.0,
            });
        });
        unsafe {
            encoder.as_hal_mut::<wgpu::hal::api::Metal, _, _>(|hal| {
                if let Some(buffer) = hal.and_then(|hal| hal.raw_command_buffer()) {
                    buffer.addCompletedHandler(block2::RcBlock::as_ptr(&block));
                }
            })
        }
    }

    #[cfg(not(target_vendor = "apple"))]
    pub fn watch(&self, _: &mut wgpu::CommandEncoder, _: u64, _: f64) {}
}

#[cfg(target_vendor = "apple")]
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}

#[cfg(target_vendor = "apple")]
pub fn host_seconds() -> f64 {
    unsafe { CACurrentMediaTime() }
}

#[cfg(not(target_vendor = "apple"))]
pub fn host_seconds() -> f64 {
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_returns_samples_once_in_order() {
        let clock = GpuClock::default();
        clock.record(GpuSample { frame: 1, ms: 2.5 });
        clock.record(GpuSample { frame: 2, ms: 3.0 });
        assert_eq!(clock.drain(), vec![GpuSample { frame: 1, ms: 2.5 }, GpuSample { frame: 2, ms: 3.0 }]);
        assert_eq!(clock.drain(), Vec::new());
    }

    #[test]
    fn keeps_only_the_newest_samples() {
        let clock = GpuClock::default();
        for frame in 0..(KEEP_SAMPLES as u64 + 3) {
            clock.record(GpuSample { frame, ms: 1.0 });
        }
        let drained = clock.drain();
        assert_eq!(drained.len(), KEEP_SAMPLES);
        assert_eq!(drained[0].frame, 3);
    }
}
