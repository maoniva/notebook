use std::time::Instant;

use drawing::DisplayList;
use host_apple::{AreaSurfaces, LayerDrawing};
use host_contract::{Frame, SheetFrame};
use host_shared::FrameLog;

use super::FrameDrawing;
use crate::one_present_per_commit::OnePresentPerCommit;
use crate::platform_sheet::SheetView;

/// The surfaces inside the platform sheet that shows, and what the app last drew there.
pub struct SheetDrawing {
    surfaces: AreaSurfaces,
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
        let started = Instant::now();
        let presented = layer_drawing.draw_sheet(sheet, frame.scale, &mut self.surfaces);
        if let Ok(drawn) = &presented {
            drawn.report_faults(frame_log.as_deref());
        }
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(drawn) => {
                    let draw_ms = started.elapsed().as_secs_f64() * 1000.0;
                    frame_log.happening(
                        "sheet drawn",
                        &format!(
                            "surfaces={} draw_ms={draw_ms:.3} segmented_controls={}",
                            drawn.surfaces,
                            sizes_of_segmented_controls(&sheet.display_list)
                        ),
                    );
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

    /// The surfaces the sheet's upper ones are among.
    pub const fn surfaces(&self) -> &AreaSurfaces {
        &self.surfaces
    }

    /// Forgets what the surfaces show, so that the next frame is drawn there again.
    pub fn forget_last_presented(&mut self) {
        self.last_presented = None;
    }
}

/// Each of the platform's segmented controls that `display_list` lays, by its label, with its size, for the frame log.
pub fn sizes_of_segmented_controls(display_list: &DisplayList) -> String {
    let sizes: Vec<String> = (display_list.slots().iter())
        .filter_map(|laid| {
            let content = laid.segmented_control_content()?;
            let size = laid.place.rect.size;
            Some(format!("{}:{}x{}", content.label, size.width, size.height))
        })
        .collect();
    sizes.join(",")
}

impl FrameDrawing {
    /// Draws what each frame has in the sheet onto surfaces in `sheet` from now on, the main one under every view in it.
    pub fn draw_sheet_in(&mut self, sheet: &SheetView) {
        self.sheet = self.layer_drawing.as_ref().map(|layer_drawing| {
            let surfaces = layer_drawing.sheet_surfaces();
            sheet.layer().insertSublayer_atIndex(surfaces.main(), 0);
            SheetDrawing {
                surfaces,
                last_presented: None,
            }
        });
    }

    /// Draws no sheet any more. One that still moves away keeps the picture it has.
    pub fn leave_sheet(&mut self) {
        self.sheet = None;
    }
}
