use std::time::Duration;

use host_contract::App;
use host_linux::RunError;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

use super::DrivenParts;

const PLATFORM_TURN: Duration = Duration::from_millis(5);

pub(super) fn pump(
    event_loop: &mut EventLoop,
    handler: &mut impl ApplicationHandler,
) -> Result<(), RunError> {
    match event_loop.pump_app_events(Some(PLATFORM_TURN), handler) {
        PumpStatus::Continue => Ok(()),
        PumpStatus::Exit(code) => Err(RunError::from_platform(format!(
            "the event loop stopped with {code}"
        ))),
    }
}

pub(super) struct Turning<'a, A: App> {
    parts: &'a mut DrivenParts<A>,
    redraw_wanted: bool,
    pub(super) presented: bool,
    pub(super) error: Option<RunError>,
}

impl<'a, A: App> Turning<'a, A> {
    pub(super) const fn dropping(parts: &'a mut DrivenParts<A>) -> Self {
        Self {
            parts,
            redraw_wanted: false,
            presented: false,
            error: None,
        }
    }

    pub(super) const fn redrawing(parts: &'a mut DrivenParts<A>) -> Self {
        Self {
            parts,
            redraw_wanted: true,
            presented: false,
            error: None,
        }
    }
}

impl<A: App> ApplicationHandler for Turning<'_, A> {
    fn can_create_surfaces(&mut self, _: &dyn ActiveEventLoop) {}

    fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) && self.redraw_wanted {
            self.redraw_wanted = false;
            match self.parts.present() {
                Ok(()) => self.presented = true,
                Err(error) => self.error = Some(error),
            }
            return;
        }
        if let Some(kind) = dropped_event_kind(&event) {
            self.parts
                .frame_log
                .write_line(&format!("platform event dropped: {kind}"));
        }
    }
}

const fn dropped_event_kind(event: &WindowEvent) -> Option<&'static str> {
    Some(match event {
        WindowEvent::RedrawRequested => "a redraw the platform asked for",
        WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } => "a resize",
        WindowEvent::CloseRequested => "a request to close the window",
        WindowEvent::Focused(_) => "a change of focus",
        WindowEvent::Occluded(_) => "a change of occlusion",
        WindowEvent::ThemeChanged(_) => "a change of appearance",
        WindowEvent::MouseWheel { .. } => "a turn of the wheel",
        WindowEvent::PointerButton { .. } => "a pointer button",
        WindowEvent::KeyboardInput { .. } => "a key",
        _ => return None,
    })
}
