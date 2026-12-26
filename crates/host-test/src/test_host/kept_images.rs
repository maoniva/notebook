use drawing::{FrameRenderer, KeptImagesToLetGo};
use drawing_skia::{Image, LayerGroupDrawing, MemoryLimit, ProcessorRenderer};
use geometry::Scale;
use host_contract::{App, EventOutcome, Frame, HostEventKind};

use crate::image::{draw_image, draw_list_with, over_selection};
use crate::{TestHost, draw_device_image, draw_over_selection_image};

/// The images of the last frame of a host that draws from kept images, with the renderers that keep them: one for each
/// scale it draws at, since a renderer keeps a layer at one scale.
#[derive(Debug, Default)]
pub struct KeptImages {
    renderers: Option<Box<Renderers>>,
    last: Option<LastImages>,
    memory_limit: MemoryLimit,
}

#[derive(Debug)]
struct Renderers {
    at_a_pixel_each: ProcessorRenderer,
    at_the_device_scale: ProcessorRenderer,
}

#[derive(Clone, Debug)]
struct LastImages {
    whole: Image,
    device: Image,
    over_selection: Image,
}

fn renderer_from_kept_images(memory_limit: MemoryLimit) -> ProcessorRenderer {
    let mut renderer = ProcessorRenderer::new();
    renderer.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
    renderer.set_memory_limit(memory_limit);
    renderer
}

impl Renderers {
    fn new(memory_limit: MemoryLimit) -> Self {
        Self {
            at_a_pixel_each: renderer_from_kept_images(memory_limit),
            at_the_device_scale: renderer_from_kept_images(memory_limit),
        }
    }

    const fn both(&mut self) -> [&mut ProcessorRenderer; 2] {
        [&mut self.at_a_pixel_each, &mut self.at_the_device_scale]
    }
}

impl KeptImages {
    pub fn draw(&mut self, frame: &Frame) {
        let Some(renderers) = &mut self.renderers else {
            return;
        };
        let at_a_pixel_each = &mut renderers.at_a_pixel_each;
        let over = over_selection(frame);
        let stretches = [&frame.display_list, &over];
        at_a_pixel_each.start_frame_in_stretches(stretches.len());
        let [whole, over_selection] =
            stretches.map(|stretch| draw_list_with(at_a_pixel_each, frame, stretch, Scale(1.0)));
        self.last = Some(LastImages {
            whole,
            over_selection,
            device: draw_list_with(
                &mut renderers.at_the_device_scale,
                frame,
                &frame.display_list,
                frame.scale,
            ),
        });
    }
}

impl<A: App> TestHost<A> {
    /// Draws each frame from now on from kept images, as a renderer that keeps layers does
    /// (`docs/design/frame-layers.md`), so that its images show what such a host's window would. Until it is called a
    /// frame is drawn straight through, when its image is asked for.
    pub fn draw_from_kept_images(&mut self) {
        self.kept_images.renderers = Some(Box::new(Renderers::new(self.kept_images.memory_limit)));
    }

    /// Holds the images a host that draws from kept images keeps to `memory_limit`, from the next frame on.
    pub fn set_memory_limit(&mut self, memory_limit: MemoryLimit) {
        self.kept_images.memory_limit = memory_limit;
        if let Some(renderers) = &mut self.kept_images.renderers {
            for renderer in renderers.both() {
                renderer.set_memory_limit(memory_limit);
            }
        }
    }

    /// The limit [`Self::set_memory_limit`] set, or the one a renderer starts with.
    #[must_use]
    pub const fn memory_limit(&self) -> MemoryLimit {
        self.kept_images.memory_limit
    }

    /// Warns the app that memory is short, and lets go of the kept images the last frame did not show, as a host
    /// whose platform has such a warning does.
    pub fn send_memory_warning(&mut self) -> EventOutcome {
        if let Some(renderers) = &mut self.kept_images.renderers {
            for renderer in renderers.both() {
                renderer.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame);
            }
        }
        self.deliver(HostEventKind::MemoryWarning)
    }

    /// Whether [`Self::draw_from_kept_images`] was asked for.
    #[must_use]
    pub const fn draws_from_kept_images(&self) -> bool {
        self.kept_images.renderers.is_some()
    }

    /// The last frame's image, as [`draw_image`] gives it, or `None` before a frame is drawn.
    #[must_use]
    pub fn last_image(&self) -> Option<Image> {
        self.last_image_drawn(|last| &last.whole, draw_image)
    }

    /// The last frame's image, as [`draw_device_image`] gives it, or `None` before a frame is drawn.
    #[must_use]
    pub fn last_device_image(&self) -> Option<Image> {
        self.last_image_drawn(|last| &last.device, draw_device_image)
    }

    /// The last frame's image, as [`draw_over_selection_image`] gives it, or `None` before a frame is drawn.
    #[must_use]
    pub fn last_over_selection_image(&self) -> Option<Image> {
        self.last_image_drawn(|last| &last.over_selection, draw_over_selection_image)
    }

    fn last_image_drawn(
        &self,
        kept: fn(&LastImages) -> &Image,
        straight_through: fn(&Frame) -> Image,
    ) -> Option<Image> {
        (self.kept_images.last.as_ref())
            .map(|last| kept(last).clone())
            .or_else(|| self.last_frame().map(straight_through))
    }
}
