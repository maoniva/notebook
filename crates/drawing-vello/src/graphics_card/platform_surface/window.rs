use drawing::FrameSize;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

use crate::graphics_card::{
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, SURFACE_FORMAT, unavailable,
};

impl GraphicsCardRenderer {
    /// Makes a surface of `size` device pixels that draws into `window`, a window of the platform's window system,
    /// such as X11's or a Wayland compositor's, which presents each frame when it is drawn. The surface keeps the
    /// window alive. It presents without waiting for the screen's refresh where the window takes that without tearing
    /// (`Mailbox`), since the window system paces the frames it asks for, and waits for the refresh otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when the graphics library cannot make a surface of the window, or the
    /// renderer's adapter cannot present to it in the colours it draws, as a graphics card cannot on an X server
    /// with no way to share its memory with the card.
    pub fn surface_on_window(
        &self,
        window: impl HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
        size: FrameSize,
    ) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
        let surface = self.instance.create_surface(window).map_err(unavailable)?;
        if !self.adapter.is_surface_supported(&surface) {
            return Err(unavailable(format!(
                "{} cannot present to this window",
                self.adapter_description.name
            )));
        }
        let capabilities = surface.get_capabilities(&self.adapter);
        if !capabilities.formats.contains(&SURFACE_FORMAT) {
            return Err(unavailable(format!(
                "this window takes none of the colours drawn, {SURFACE_FORMAT:?}, only {:?}",
                capabilities.formats
            )));
        }
        let opaque = wgpu::CompositeAlphaMode::Opaque;
        let alpha_mode = if capabilities.alpha_modes.contains(&opaque) {
            opaque
        } else {
            capabilities.alpha_modes.first().copied().unwrap_or(opaque)
        };
        let present_mode = if capabilities
            .present_modes
            .contains(&wgpu::PresentMode::Mailbox)
        {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        Ok(
            GraphicsCardSurface::on_platform(surface, &self.device, size)
                .with_alpha_mode(alpha_mode)
                .with_present_mode(present_mode),
        )
    }
}
