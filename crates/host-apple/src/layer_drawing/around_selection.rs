use std::time::Instant;

use drawing::{DisplayList, FrameSize};
use drawing_skia::MetalTexture;
use geometry::Scale;
use host_shared::LayerDrawingParts;
use objc2::rc::Retained;
use objc2_quartz_core::CAMetalLayer;

use super::{
    CommandBuffer, DrawnInStretches, LayerDrawing, NotPresented, adding_its_time_to, fit_layer,
    next_texture,
};

pub(super) struct LayersAroundSelection {
    pub under: Retained<CAMetalLayer>,
    pub over: Option<Retained<CAMetalLayer>>,
}

pub(super) struct Presented {
    pub command_buffer: CommandBuffer,
    pub under_texture: MetalTexture,
    pub drawn: DrawnInStretches,
}

impl LayerDrawing {
    pub(super) fn draw_around_selection(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
        layers: &LayersAroundSelection,
    ) -> Result<Presented, NotPresented> {
        let mut drawables = Vec::with_capacity(2);
        let mut parts = LayerDrawingParts::default();
        fit_layer(&layers.under, scale, size);
        let (drawable, mut under_texture) =
            adding_its_time_to(&mut parts.waiting_for_drawables, || {
                next_texture(&layers.under)
            })?;
        under_texture.keep_readable(self.frames_readable);
        let splitting_started = Instant::now();
        let around_selection = (layers.over.as_ref())
            .and_then(|_| display_list.split_at_slots().around_selection_views());
        let splitting = splitting_started.elapsed();
        let (under_selection, over_selection) = around_selection
            .as_ref()
            .map_or((display_list, None), |(under, over)| (under, Some(over)));
        adding_its_time_to(&mut parts.drawing_commands, || {
            self.draw_onto(under_selection, scale, &mut under_texture)
        })?;
        drawables.push(drawable);
        let over_selection = over_selection.filter(|over| !over.items().is_empty());
        if let (Some(layer), Some(over_selection)) = (&layers.over, over_selection) {
            fit_layer(layer, scale, size);
            let (drawable, mut texture) =
                adding_its_time_to(&mut parts.waiting_for_drawables, || next_texture(layer))?;
            adding_its_time_to(&mut parts.drawing_commands, || {
                self.draw_onto(over_selection, scale, &mut texture)
            })?;
            drawables.push(drawable);
        }
        let command_buffer = adding_its_time_to(&mut parts.waiting_until_scheduled, || {
            self.present(&drawables)
        })?;
        if let Some(layer) = &layers.over {
            layer.setHidden(over_selection.is_none());
        }
        Ok(Presented {
            command_buffer,
            under_texture,
            drawn: DrawnInStretches {
                stretches: drawables.len(),
                splitting,
                parts,
            },
        })
    }
}
