use drawing::{FrameRenderer, KeptImageCounts, KeptImagesToLetGo};
use drawing_skia::GraphicsCardRenderer;
use host_shared::FrameLog;

use super::LayerDrawing;

impl LayerDrawing {
    /// What the last frame drawn did with the renderer's kept images, over both layers, and the bytes they take now.
    #[must_use]
    pub fn kept_image_counts(&self) -> KeptImageCounts {
        self.renderer.kept_image_counts().unwrap_or_default()
    }

    /// How many bytes the program holds on the graphics card now: every kept image, Skia's own caches and the layers'
    /// drawables among them.
    #[must_use]
    pub fn bytes_on_the_graphics_card(&self) -> usize {
        self.renderer.bytes_on_the_graphics_card()
    }

    /// Writes to `frame_log` what the frame just presented did with the renderer's kept images.
    pub fn log_kept_images(&self, frame_log: &FrameLog) {
        frame_log.frame_kept_images(self.kept_image_counts());
    }

    /// Lets go of the kept images `which` says, giving their memory back at once, and writes to `frame_log` how many
    /// bytes the images took and the program held on the graphics card before, and now.
    pub fn let_go_of_kept_images(
        &mut self,
        which: KeptImagesToLetGo,
        frame_log: Option<&FrameLog>,
    ) {
        self.let_go_with(which, frame_log, |renderer| {
            renderer.let_go_of_kept_images(which);
        });
    }

    pub(super) fn let_go_with(
        &mut self,
        which: KeptImagesToLetGo,
        frame_log: Option<&FrameLog>,
        let_go: impl FnOnce(&mut GraphicsCardRenderer),
    ) {
        let bytes_kept_before = self.kept_image_counts().bytes_kept;
        let on_the_graphics_card_before = self.bytes_on_the_graphics_card();
        let_go(&mut self.renderer);
        if let Some(frame_log) = frame_log {
            frame_log.happening(
                "kept images let go",
                &format!(
                    "which={which:?} bytes_kept_before={bytes_kept_before} bytes_kept={} \
                     graphics_card_bytes_before={on_the_graphics_card_before} graphics_card_bytes={}",
                    self.kept_image_counts().bytes_kept,
                    self.bytes_on_the_graphics_card(),
                ),
            );
        }
    }
}
