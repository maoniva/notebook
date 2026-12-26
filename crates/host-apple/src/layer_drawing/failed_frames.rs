use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use drawing::KeptImagesToLetGo;
use drawing_skia::{CommandWatcher, GraphicsCardRenderer};
use host_shared::FrameLog;

use super::LayerDrawing;
use crate::{AfterFailedFrames, FailedFrames};

/// The rule for failed frames, told of the renderer's commands on whichever thread they end, and the host's way to be
/// woken when some fail.
#[derive(Default)]
pub struct WatchedFrames {
    failed_frames: Mutex<FailedFrames>,
    wake: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl WatchedFrames {
    pub fn watching(renderer: &GraphicsCardRenderer) -> Arc<Self> {
        let watched = Arc::new(Self::default());
        renderer.watch_commands(Arc::<Self>::clone(&watched));
        watched
    }

    pub fn failed_frames(&self) -> MutexGuard<'_, FailedFrames> {
        self.failed_frames
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl CommandWatcher for WatchedFrames {
    fn commands_made(&self) -> u64 {
        self.failed_frames().commands_made()
    }

    fn commands_ended(&self, number: Option<u64>, failed: bool) {
        let host_waits_to_be_woken = self.failed_frames().commands_ended(number, failed);
        if host_waits_to_be_woken && let Some(wake) = self.wake.get() {
            wake();
        }
    }
}

impl LayerDrawing {
    /// Calls `wake`, on a thread of Metal's, when the graphics card fails commands of a frame after it was handed
    /// over, for the host to call [`Self::let_go_after_failed_frames`] soon though nothing else asks for a frame. Only
    /// the first given is called.
    pub fn wake_after_failed_frames(&self, wake: impl Fn() + Send + Sync + 'static) {
        let _ = self.watched_frames.wake.set(Box::new(wake));
    }

    /// Lets go of every kept image, and of what Skia keeps on the graphics card, when the graphics card failed
    /// commands since this was last asked, since any image drawn by them may hold wrong pixels. Writes both to
    /// `frame_log`, and says whether the host draws again at once, or gives `None` when no commands failed.
    ///
    /// The host then no longer takes the frame on screen for the app's, so that an equal one is drawn.
    pub fn let_go_after_failed_frames(
        &mut self,
        frame_log: Option<&FrameLog>,
    ) -> Option<AfterFailedFrames> {
        let after = self.watched_frames.failed_frames().take()?;
        if let Some(frame_log) = frame_log {
            frame_log.happening("frame failed", &format!("after={after:?}"));
        }
        self.let_go_with(
            KeptImagesToLetGo::All,
            frame_log,
            GraphicsCardRenderer::let_go_after_failed_commands,
        );
        Some(after)
    }
}
