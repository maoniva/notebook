use std::time::Instant;

use drawing::{DisplayList, FrameSize, KeptImagesToLetGo};
use drawing_skia::{FrameLayerDrawing, GraphicsCardRenderer};
use host_contract::{App, Frame, HostTime};
use objc2::rc::Retained;
use objc2_core_foundation::CGRect;
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::UIView;

use super::frame_watcher::{FrameCause, FrameTimes, frames_watched, tell_frame_watcher};
use super::layout_pass_work::LayoutPassWork;
use super::one_present_per_commit::{AfterCommit, OnePresentPerCommit};
use geometry::Scale;
use host_apple::{
    FrameOnScreen, LayerDrawing, MainThreadWake, ScrollerHost, WarmUpStep,
    note_graphics_card_ready, take_memory_warning,
};
use host_shared::FrameLog;

/// The app's frames drawn on the graphics card onto a `CAMetalLayer` that lies over the drawing view, presented with
/// the commit that also moves the scroll view, and the stretches of each frame after its slot for the selection views
/// onto a second one in the view laid over the scroll view, over UIKit's selection views.
///
/// A frame is drawn only while the scene can be seen. One the app asks for while it cannot, or one the graphics card
/// gives no drawable for, is owed, and drawn at the next layout pass once the scene can be seen again. At most one
/// frame is presented in each commit ([`OnePresentPerCommit`]): a layout pass that wants another in the same commit
/// builds none ([`LayoutPassWork`]), and the frame is owed to a layout pass at the next refresh.
pub struct FrameDrawing {
    drawing_view: Retained<UIView>,
    over_selection_view: Retained<UIView>,
    layer_drawing: Option<LayerDrawing>,
    on_screen: FrameOnScreen,
    in_place_of_app: Option<Frame>,
    visible: bool,
    presents: OnePresentPerCommit,
}

impl FrameDrawing {
    /// Draws into `drawing_view`, and what goes over the selection into `over_selection_view`, neither of which has a
    /// layer of the graphics card's until [`Self::use_renderer`].
    pub fn new(drawing_view: Retained<UIView>, over_selection_view: Retained<UIView>) -> Self {
        let mut on_screen = FrameOnScreen::default();
        on_screen.owe();
        Self {
            drawing_view,
            over_selection_view,
            layer_drawing: None,
            on_screen,
            in_place_of_app: None,
            visible: true,
            presents: OnePresentPerCommit::new(),
        }
    }

    /// Draws with `renderer` from now on, onto a layer added over the drawing view, and the stretches after the
    /// selection views' slot onto a second layer added over the view above the platform's selection views. `lay_out`
    /// is woken, for a layout pass, when the graphics card fails a frame.
    pub fn use_renderer(
        &mut self,
        renderer: GraphicsCardRenderer,
        lay_out: MainThreadWake,
        frame_log: Option<&FrameLog>,
    ) {
        if let Some(frame_log) = frame_log {
            note_graphics_card_ready(frame_log, &renderer);
        }
        let mut layer_drawing = LayerDrawing::new(renderer);
        layer_drawing.wake_after_failed_frames(move || lay_out.wake());
        let over_selection = layer_drawing.add_layer_over_selection();
        self.over_selection_view.layer().addSublayer(over_selection);
        self.drawing_view.layer().addSublayer(layer_drawing.layer());
        self.layer_drawing = Some(layer_drawing);
        self.on_screen.owe();
    }

    /// Has the renderer, if there is one, draw the layer groups of the frames from now on as `drawn_as` says.
    pub const fn draw_layer_groups_as(&mut self, drawn_as: FrameLayerDrawing) {
        if let Some(layer_drawing) = self.layer_drawing.as_mut() {
            layer_drawing.draw_layer_groups_as(drawn_as);
        }
    }

    /// Sets whether the scene can be seen. A frame is owed from the moment it can again, since what the layer
    /// shows was drawn before it went.
    pub fn set_visible(&mut self, visible: bool) {
        if visible && !self.visible {
            self.on_screen.owe_afresh();
        }
        self.visible = visible;
    }

    /// Has the renderer, if there is one, let go of the kept images `which` says, and writes it to `frame_log`.
    pub fn let_go_of_kept_images(
        &mut self,
        which: KeptImagesToLetGo,
        frame_log: Option<&FrameLog>,
    ) {
        if let Some(layer_drawing) = self.layer_drawing.as_mut() {
            layer_drawing.let_go_of_kept_images(which, frame_log);
        }
    }

    /// Lets go of every kept image when the graphics card failed a frame since this was last asked, as
    /// [`host_apple::LayerDrawing::let_go_after_failed_frames`] does. The frame is then owed, unless several failed in
    /// a row, and drawn also when it equals the last one presented.
    pub fn let_go_after_failed_frames(&mut self, frame_log: Option<&FrameLog>) {
        let failed = (self.layer_drawing.as_mut())
            .and_then(|layer_drawing| layer_drawing.let_go_after_failed_frames(frame_log));
        if let Some(after) = failed {
            self.on_screen.frames_failed(after);
        }
    }

    /// Takes the platform's warning that memory is short, as [`host_apple::take_memory_warning`] does, with the
    /// renderer, if there is one.
    pub fn take_memory_warning<A: App>(
        &mut self,
        host: Option<&mut ScrollerHost<A>>,
        frame_log: Option<&FrameLog>,
        now: HostTime,
    ) {
        take_memory_warning(host, self.layer_drawing.as_mut(), frame_log, now);
    }

    /// Whether frames are held back, because the scene cannot be seen or the graphics card is not ready: a layout
    /// pass asked for only to draw would draw nothing.
    pub const fn holds_frames_back(&self) -> bool {
        !self.visible || self.layer_drawing.is_none()
    }

    /// Whether a frame drawn in this commit waits for the next refresh to be presented.
    pub const fn holds_frame_for_next_refresh(&self) -> bool {
        self.presents.holds_frame_for_next_refresh()
    }

    /// Whether the layer shows a frame of the app's that was presented, which it does from the first frame
    /// presented until a present or the graphics card fails, a frame is drawn in place of the app's or the scene is
    /// seen again.
    pub const fn has_app_frame_on_screen(&self) -> bool {
        self.on_screen.frame().is_some()
    }

    /// Takes a warm-up step with the renderer, as [`host_apple::LayerDrawing::warm_up_step`] does, or `None` with no
    /// renderer.
    pub fn warm_up_step(
        &mut self,
        next_view: impl FnOnce() -> Option<(usize, DisplayList)>,
        scale: Scale,
        size: FrameSize,
        readied: impl Fn() + Send + Sync + 'static,
    ) -> Option<WarmUpStep> {
        let layer_drawing = self.layer_drawing.as_mut()?;
        Some(layer_drawing.warm_up_step(next_view, scale, size, readied))
    }

    /// Whether a frame is owed, so that what the app last laid out is not yet shown. None is after several failed in a
    /// row, though the frame on screen may be behind the app's then too ([`Self::has_app_frame_on_screen`]).
    pub fn frame_owed(&self) -> bool {
        self.on_screen.is_owed()
    }

    /// Notes that Core Animation committed, and says whether a frame was held for a layout pass at the next refresh.
    pub const fn end_commit(&mut self) -> AfterCommit {
        self.presents.end_commit()
    }

    /// Chooses the work of a layout pass whose host wants a frame or not, before it builds one: a pass that wants a
    /// frame after one was presented in this commit owes it to a pass at the next refresh.
    pub fn begin_layout_pass(&mut self, host_wants_frame: bool) -> LayoutPassWork {
        if self.in_place_of_app.is_none() && !self.holds_frames_back() {
            self.in_place_of_app =
                tell_frame_watcher(|watcher| watcher.frame_in_place_of_app()).flatten();
        }
        let frame_wanted =
            (host_wants_frame || self.on_screen.is_owed() || self.in_place_of_app.is_some())
                && !self.holds_frames_back();
        if frame_wanted {
            tell_frame_watcher(|watcher| watcher.frame_wanted());
        }
        let work = LayoutPassWork::choose(&mut self.presents, frame_wanted);
        if work == LayoutPassWork::WaitForNextRefresh {
            self.on_screen.owe_held_frame();
        }
        work
    }

    /// Draws and presents the app's frame if the app asked for one or one is owed, the scene can be seen and the
    /// graphics card is ready, keeping the layer's frame equal to the drawing view's bounds. A frame equal to the last one presented
    /// is not drawn again.
    pub fn draw_if_wanted<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        let wanted = host.wants_frame() || self.on_screen.is_owed();
        if !wanted {
            return;
        }
        if self.holds_frames_back() {
            self.on_screen.owe();
            return;
        }
        self.draw(host, frame_log, now);
    }

    fn draw<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        let bounds = self.drawing_view.bounds();
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            return;
        };
        let frame_started = Instant::now();
        let frame = host.frame(now);
        if self.on_screen.shows_already(&frame) {
            if let Some(frame_log) = frame_log {
                frame_log.happening("frame already presented", "");
            }
            self.presents.note_already_on_screen();
            tell_frame_watcher(|watcher| watcher.frame_unchanged());
            return;
        }
        let frame_drawn = Instant::now();
        fit_layer(layer_drawing, bounds);
        let presented = layer_drawing.draw(&frame, host.frame_size());
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(drawn) => {
                    frame_log.frame_presented(frame_started, frame_drawn);
                    frame_log.frame_stretches(drawn.stretches, drawn.splitting);
                    layer_drawing.log_kept_images(frame_log);
                }
                Err(not_presented) => {
                    frame_log.happening("frame not presented", &not_presented.reason());
                }
            }
        }
        let was_presented = presented.is_ok();
        self.tell_watcher_of_frame(
            FrameTimes {
                app_part: frame_drawn.duration_since(frame_started),
                drawing_on_main_thread: frame_drawn.elapsed(),
            },
            was_presented,
        );
        if was_presented {
            self.presents.note_presented();
        }
        self.on_screen.drawn(
            frame,
            presented
                .map(drop)
                .map_err(|not_presented| not_presented.handed_over()),
        );
    }
}

impl FrameDrawing {
    /// Draws and presents the frame the watcher gave in place of the app's, at `size` device pixels, if it gave one,
    /// and says whether it did. The app's frame is then owed, so that the next frame the app wants is drawn whole.
    /// With no renderer, the watcher is told the frame was drawn and not presented.
    pub fn draw_in_place_of_app(&mut self, size: FrameSize) -> bool {
        let Some(frame) = self.in_place_of_app.take() else {
            return false;
        };
        tell_frame_watcher(|watcher| watcher.frame_asked(FrameCause::InPlaceOfApp));
        let bounds = self.drawing_view.bounds();
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            tell_frame_watcher(|watcher| watcher.frame_drawn(FrameTimes::default(), false));
            return true;
        };
        fit_layer(layer_drawing, bounds);
        let started = Instant::now();
        let presented = layer_drawing.draw(&frame, size).is_ok();
        self.tell_watcher_of_frame(
            FrameTimes {
                app_part: std::time::Duration::ZERO,
                drawing_on_main_thread: started.elapsed(),
            },
            presented,
        );
        if presented {
            self.presents.note_presented();
            self.on_screen.owe_afresh();
        }
        true
    }

    /// The frame on screen, as the app last drew it.
    pub fn frame_on_screen(&self) -> Option<Frame> {
        self.on_screen.frame().cloned()
    }

    /// Tells the watcher, if there is one, of the frame drawn and of what the graphics card reported since.
    pub fn tell_watcher_of_frame(&mut self, times: FrameTimes, presented: bool) {
        tell_frame_watcher(|watcher| watcher.frame_drawn(times, presented));
        if presented && let Some(layer_drawing) = self.layer_drawing.as_ref() {
            tell_frame_watcher(|watcher| watcher.images_kept(layer_drawing.kept_image_counts()));
        }
        self.tell_watcher_of_finished_frames();
    }

    /// Tells the watcher, if there is one, what the graphics card reported of the frames presented.
    pub fn tell_watcher_of_finished_frames(&mut self) {
        if !frames_watched() {
            return;
        }
        if let Some(layer_drawing) = self.layer_drawing.as_mut() {
            let reported = layer_drawing.finished_frames();
            let drawing_times: Vec<std::time::Duration> = reported
                .finished
                .iter()
                .map(|frame| frame.drawing)
                .collect();
            tell_frame_watcher(|watcher| watcher.frames_finished(&drawing_times, reported.lost));
        }
    }
}

fn fit_layer(layer_drawing: &LayerDrawing, bounds: CGRect) {
    let layers = [
        Some(layer_drawing.layer()),
        layer_drawing.layer_over_selection(),
    ];
    if layers.iter().flatten().all(|layer| layer.frame() == bounds) {
        return;
    }
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    for layer in layers.into_iter().flatten() {
        layer.setFrame(bounds);
    }
    CATransaction::commit();
}

/// Writes to the frame log, or to standard error without one, that the graphics card cannot draw.
pub fn note_unavailable(reason: &str, frame_log: Option<&FrameLog>) {
    match frame_log {
        Some(frame_log) => frame_log.happening("graphics card unavailable", reason),
        None => eprintln!("graphics card unavailable: {reason}"),
    }
}
