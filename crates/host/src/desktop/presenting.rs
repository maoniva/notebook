use std::num::NonZeroU32;
use std::sync::Arc;

use drawing_vello::Image;
use softbuffer::{Context, Surface};
use winit::event_loop::{ActiveEventLoop, OwnedDisplayHandle};
use winit::window::Window;

use super::DesktopError;

pub struct Presenter {
    surface: Surface<OwnedDisplayHandle, Arc<dyn Window>>,
}

impl Presenter {
    pub fn new(
        event_loop: &dyn ActiveEventLoop,
        window: Arc<dyn Window>,
    ) -> Result<Self, DesktopError> {
        let context =
            Context::new(event_loop.owned_display_handle()).map_err(DesktopError::from_platform)?;
        let surface = Surface::new(&context, window).map_err(DesktopError::from_platform)?;
        Ok(Self { surface })
    }

    pub fn present(&mut self, window: &dyn Window, image: &Image) -> Result<(), DesktopError> {
        let (Some(width), Some(height)) = (
            NonZeroU32::new(u32::from(image.width())),
            NonZeroU32::new(u32::from(image.height())),
        ) else {
            return Ok(());
        };
        self.surface
            .resize(width, height)
            .map_err(DesktopError::from_platform)?;
        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(DesktopError::from_platform)?;
        for (pixel, rgba) in buffer
            .iter_mut()
            .zip(image.premultiplied_rgba().as_chunks::<4>().0)
        {
            *pixel = (u32::from(rgba[0]) << 16) | (u32::from(rgba[1]) << 8) | u32::from(rgba[2]);
        }
        window.pre_present_notify();
        buffer.present().map_err(DesktopError::from_platform)
    }
}
