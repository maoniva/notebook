use host_apple::LayerDrawing;
use host_contract::{Frame, SheetFrame};
use host_shared::FrameLog;
use objc2::rc::Retained;
use objc2_quartz_core::CAMetalLayer;
use objc2_ui_kit::UIView;

use super::FrameDrawing;
use crate::one_present_per_commit::OnePresentPerCommit;

/// The layer inside the platform sheet that shows, and what the app last drew there.
pub struct SheetDrawing {
    layer: Retained<CAMetalLayer>,
    last_presented: Option<SheetFrame>,
}

impl SheetDrawing {
    /// Draws and presents what `frame` draws in the sheet, unless that is there already or it draws nothing there, and
    /// says whether the sheet shows what the app wants.
    pub fn show(
        &mut self,
        frame: &Frame,
        layer_drawing: &mut LayerDrawing,
        presents: &mut OnePresentPerCommit,
        frame_log: Option<&mut FrameLog>,
    ) -> bool {
        let Some(sheet) = &frame.sheet else {
            return true;
        };
        if self.last_presented.as_ref() == Some(sheet) {
            return true;
        }
        let presented = layer_drawing.draw_sheet(sheet, frame.scale, &self.layer);
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(()) => frame_log.happening("sheet drawn", ""),
                Err(not_presented) => {
                    frame_log.happening("sheet not drawn", &not_presented.reason());
                }
            }
        }
        let shown = presented.is_ok();
        if shown {
            presents.note_presented();
            self.last_presented = Some(sheet.clone());
        }
        shown
    }

    /// Forgets what the layer shows, so that the next frame is drawn there again.
    pub fn forget_last_presented(&mut self) {
        self.last_presented = None;
    }
}

impl FrameDrawing {
    /// Draws what each frame has in the sheet onto a layer added to `view`, a view inside the sheet, from now on. The
    /// layer lies under every view in `view`, such as the one that shows the caret.
    pub fn draw_sheet_in(&mut self, view: &UIView) {
        self.sheet = self.layer_drawing.as_ref().map(|layer_drawing| {
            let layer = layer_drawing.sheet_layer();
            view.layer().insertSublayer_atIndex(&layer, 0);
            SheetDrawing {
                layer,
                last_presented: None,
            }
        });
    }

    /// Draws no sheet any more. One that still moves away keeps the picture it has.
    pub fn leave_sheet(&mut self) {
        self.sheet = None;
    }
}
