use std::sync::Arc;

use host_linux::RunError;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

pub(super) struct Opening {
    pub(super) attributes: Option<WindowAttributes>,
    pub(super) opened: Option<Result<Arc<dyn Window>, RunError>>,
}

impl ApplicationHandler for Opening {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(attributes) = self.attributes.take() else {
            return;
        };
        let opened = event_loop
            .create_window(attributes)
            .map(Arc::from)
            .map_err(RunError::from_platform);
        self.opened = Some(opened);
    }

    fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
