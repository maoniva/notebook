use std::time::Instant;

use drawing::{DisplayList, FrameSize};
use drawing_skia::GraphicsCardRenderer;
use host_contract::{App, Frame, HeldRow, HostTime};
use objc2::rc::Retained;
use objc2_core_foundation::CGRect;
use objc2_foundation::NSData;
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::{UIImage, UIView};

use super::frame_watcher::{FrameCause, FrameTimes, frames_watched, tell_frame_watcher};
use super::layout_pass_work::LayoutPassWork;
use super::one_present_per_commit::{AfterCommit, OnePresentPerCommit};
use geometry::Scale;
use host_apple::{LayerDrawing, ScrollerHost, WarmUpStep, note_graphics_card_ready};
use host_shared::FrameLog;

mod sheet_drawing;
mod upper_surfaces;

use sheet_drawing::SheetDrawing;
pub use upper_surfaces::UpperSurfaceHolders;

/// The app's frames drawn on the graphics card onto a main surface that lies over the drawing view, and onto an upper
/// surface for each part that lies over a view of the platform's, all presented with the commit that also moves the
/// scroll view (`docs/design/native-views.md`, "Surfaces"). While a platform sheet shows, what the frame draws in it goes
/// onto surfaces in the sheet, with the same commit. Of the app area and the sheet, only what changed is drawn.
///
/// A frame is drawn only while the scene can be seen. One the app asks for while it cannot, or one the graphics card
/// gives no drawable for, is owed, and drawn at the next layout pass once the scene can be seen again. At most one
/// frame is presented in each commit ([`OnePresentPerCommit`]): a layout pass that wants another in the same commit
/// builds none ([`LayoutPassWork`]), and the frame is owed to a layout pass at the next refresh.
pub struct FrameDrawing {
    drawing_view: Retained<UIView>,
    layer_drawing: Option<LayerDrawing>,
    last_presented: Option<Frame>,
    in_place_of_app: Option<Frame>,
    frame_owed: bool,
    visible: bool,
    presents: OnePresentPerCommit,
    sheet: Option<SheetDrawing>,
}

impl FrameDrawing {
    /// Draws into `drawing_view`, which has no layer of the graphics card's until [`Self::use_renderer`].
    pub const fn new(drawing_view: Retained<UIView>) -> Self {
        Self {
            drawing_view,
            layer_drawing: None,
            last_presented: None,
            in_place_of_app: None,
            frame_owed: true,
            visible: true,
            presents: OnePresentPerCommit::new(),
            sheet: None,
        }
    }

    /// Draws with `renderer` from now on, onto a main surface added over the drawing view.
    pub fn use_renderer(&mut self, renderer: GraphicsCardRenderer, frame_log: Option<&FrameLog>) {
        if let Some(frame_log) = frame_log {
            note_graphics_card_ready(frame_log, &renderer);
        }
        let layer_drawing = LayerDrawing::new(renderer);
        self.drawing_view.layer().addSublayer(layer_drawing.layer());
        self.layer_drawing = Some(layer_drawing);
        self.frame_owed = true;
    }

    /// Sets whether the scene can be seen. A frame is owed from the moment it can again, since what the layer
    /// shows was drawn before it went.
    pub fn set_visible(&mut self, visible: bool) {
        if visible && !self.visible {
            self.frame_owed = true;
            self.last_presented = None;
            if let Some(sheet) = &mut self.sheet {
                sheet.forget_last_presented();
            }
        }
        self.visible = visible;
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
    /// presented until a present fails, a frame is drawn in place of the app's or the scene is seen again.
    pub const fn has_app_frame_on_screen(&self) -> bool {
        self.last_presented.is_some()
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

    /// A picture of what the app draws for `row` at `scale`.
    ///
    /// # Errors
    ///
    /// Why there is none, in words for a log.
    pub fn picture_of_held_row(
        &mut self,
        row: &HeldRow,
        scale: Scale,
    ) -> Result<Retained<UIImage>, String> {
        let layer_drawing = (self.layer_drawing.as_mut()).ok_or("the renderer is not ready")?;
        let picture = layer_drawing.picture_of_held_row(row, scale)?;
        UIImage::imageWithData_scale(&NSData::with_bytes(&picture.into_png()), f64::from(scale.0))
            .ok_or_else(|| "UIKit made no image of it".to_owned())
    }

    /// Whether the frame on screen is behind the app's: one is owed, so what the app last laid out is not yet shown.
    pub const fn frame_owed(&self) -> bool {
        self.frame_owed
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
        let frame_wanted = (host_wants_frame || self.frame_owed || self.in_place_of_app.is_some())
            && !self.holds_frames_back();
        if frame_wanted {
            tell_frame_watcher(|watcher| watcher.frame_wanted());
        }
        let work = LayoutPassWork::choose(&mut self.presents, frame_wanted);
        if work == LayoutPassWork::WaitForNextRefresh {
            self.frame_owed = true;
        }
        work
    }

    /// Draws and presents the frame the watcher gave in place of the app's if it gave one. Once that is
    /// presented the app's is owed, and with no renderer the watcher is told that it was drawn and not presented.
    ///
    /// Otherwise draws and presents the app's if the app asked for one or one is owed, the scene can be seen and
    /// the graphics card is ready. Neither the app area nor the sheet is drawn again when it equals the last one
    /// presented.
    pub fn draw_next_frame<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        if !self.draw_in_place_of_app(host.frame_size(), frame_log.as_deref()) {
            self.draw_if_wanted(host, frame_log, now);
        }
    }

    fn draw_if_wanted<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        let wanted = host.wants_frame() || self.frame_owed;
        if !wanted {
            return;
        }
        if self.holds_frames_back() {
            self.frame_owed = true;
            return;
        }
        self.frame_owed = !self.draw(host, frame_log, now);
    }

    fn draw<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        mut frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) -> bool {
        let bounds = self.drawing_view.bounds();
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            return false;
        };
        let frame_started = Instant::now();
        let frame = host.frame(now);
        let sheet_shown = self.sheet.as_mut().is_none_or(|sheet| {
            sheet.show(
                &frame,
                layer_drawing,
                &mut self.presents,
                frame_log.as_deref_mut(),
            )
        });
        let area_already_shown = (self.last_presented.as_ref()).is_some_and(|last| {
            last.size == frame.size
                && last.scale == frame.scale
                && last.display_list == frame.display_list
        });
        if area_already_shown {
            self.last_presented = Some(frame);
            if let Some(frame_log) = frame_log {
                frame_log.happening("frame already presented", "");
            }
            self.presents.note_already_on_screen();
            tell_frame_watcher(|watcher| watcher.frame_unchanged());
            return sheet_shown;
        }
        let frame_drawn = Instant::now();
        fit_layer(layer_drawing, bounds);
        let presented = layer_drawing.draw(&frame, host.frame_size());
        if let Ok(drawn) = &presented {
            drawn.report_faults(frame_log.as_deref());
        }
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(drawn) => {
                    frame_log.frame_presented(frame_started, frame_drawn);
                    frame_log.frame_surfaces(drawn.surfaces, drawn.splitting);
                    frame_log.frame_drawing_parts(drawn.parts);
                    note_segmented_controls(&frame.display_list, frame_log);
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
        self.last_presented = was_presented.then_some(frame);
        was_presented && sheet_shown
    }
}

impl FrameDrawing {
    fn draw_in_place_of_app(&mut self, size: FrameSize, frame_log: Option<&FrameLog>) -> bool {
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
        let presented = layer_drawing.draw(&frame, size);
        if let Ok(drawn) = &presented {
            drawn.report_faults(frame_log);
        }
        let presented = presented.is_ok();
        self.tell_watcher_of_frame(
            FrameTimes {
                app_part: std::time::Duration::ZERO,
                drawing_on_main_thread: started.elapsed(),
            },
            presented,
        );
        if presented {
            self.presents.note_presented();
            self.last_presented = None;
            self.frame_owed = true;
        }
        true
    }

    /// The frame on screen, as the app last drew it.
    pub fn frame_on_screen(&self) -> Option<Frame> {
        self.last_presented.clone()
    }

    /// Tells the watcher, if there is one, of the frame drawn and of what the graphics card reported since.
    pub fn tell_watcher_of_frame(&mut self, times: FrameTimes, presented: bool) {
        tell_frame_watcher(|watcher| watcher.frame_drawn(times, presented));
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

fn sizes_of_segmented_controls(display_list: &DisplayList) -> String {
    let sizes: Vec<String> = (display_list.slots().iter())
        .filter_map(|laid| {
            let content = laid.segmented_control_content()?;
            let size = laid.place.rect.size;
            Some(format!("{}:{}x{}", content.label, size.width, size.height))
        })
        .collect();
    sizes.join(",")
}

fn note_segmented_controls(app_area: &DisplayList, frame_log: &FrameLog) {
    let controls = sizes_of_segmented_controls(app_area);
    if !controls.is_empty() {
        frame_log.happening("app area drawn", &format!("segmented_controls={controls}"));
    }
}

fn fit_layer(layer_drawing: &LayerDrawing, bounds: CGRect) {
    let layer = layer_drawing.layer();
    if layer.frame() == bounds {
        return;
    }
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    layer.setFrame(bounds);
    CATransaction::commit();
}

/// Writes to the frame log, or to standard error without one, that the graphics card cannot draw.
pub fn note_unavailable(reason: &str, frame_log: Option<&FrameLog>) {
    match frame_log {
        Some(frame_log) => frame_log.happening("graphics card unavailable", reason),
        None => eprintln!("graphics card unavailable: {reason}"),
    }
}
