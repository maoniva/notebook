use host_apple::{LayerDrawing, SheetLayers};
use host_contract::{Frame, SheetFrame};
use host_shared::FrameLog;

use super::FrameDrawing;
use crate::one_present_per_commit::OnePresentPerCommit;
use crate::platform_sheet::SheetView;

/// The layers inside the platform sheet that shows, and what the app last drew there.
pub struct SheetDrawing {
    layers: SheetLayers,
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
        let presented = layer_drawing.draw_sheet(sheet, frame.scale, &self.layers);
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(drawn) => {
                    frame_log.happening("sheet drawn", &format!("stretches={}", drawn.stretches));
                }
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

    /// Forgets what the layers show, so that the next frame is drawn there again.
    pub fn forget_last_presented(&mut self) {
        self.last_presented = None;
    }
}

impl FrameDrawing {
    /// Draws what each frame has in the sheet onto two layers in `sheet` from now on: one under every view in it, such
    /// as the one that shows the platform's selection views, and one in its view over the selection.
    pub fn draw_sheet_in(&mut self, sheet: &SheetView) {
        self.sheet = self.layer_drawing.as_ref().map(|layer_drawing| {
            let layers = layer_drawing.sheet_layers();
            sheet
                .layer()
                .insertSublayer_atIndex(layers.under_selection(), 0);
            sheet.hold_over_selection(layers.over_selection());
            SheetDrawing {
                layers,
                last_presented: None,
            }
        });
    }

    /// Draws no sheet any more. One that still moves away keeps the picture it has.
    pub fn leave_sheet(&mut self) {
        self.sheet = None;
    }
}
