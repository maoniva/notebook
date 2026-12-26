//! A small Metal renderer for the app's display list, in the style of GPUI's: one instanced draw call of flat shapes.
use std::ffi::c_void;
use std::ptr::NonNull;

use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary, MTLLoadAction, MTLOrigin, MTLPixelFormat,
    MTLPrimitiveType, MTLRegion, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLSize,
    MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};

use crate::shapes::{Inexact, PLAIN_FADE, PLAIN_MASK, SOLID, Shapes};
use crate::tiles::{ATLAS_SIDE, Tiles};

type Texture = Retained<ProtocolObject<dyn MTLTexture>>;
type Buffer = Retained<ProtocolObject<dyn MTLBuffer>>;

const FRAMES_IN_FLIGHT: usize = 16;

pub struct SmallRenderer {
    pub device: Retained<ProtocolObject<dyn MTLDevice>>,
    pub queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    blended: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    solid: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    masked: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    fading: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    pub draw_calls: usize,
    /// Kinds of shape left undrawn, to see what each costs.
    pub left_out: Vec<u32>,
    masks: Texture,
    images: Texture,
    tiles: Tiles,
    shapes: Shapes,
    buffers: [Option<(Buffer, Buffer)>; FRAMES_IN_FLIGHT],
    frame: usize,
}

fn texture(
    device: &ProtocolObject<dyn MTLDevice>,
    format: MTLPixelFormat,
    size: [usize; 2],
    target: bool,
) -> Texture {
    // SAFETY: the format is one Metal defines and the sizes are below the longest side of a texture.
    let descriptor = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            format, size[0], size[1], false,
        )
    };
    descriptor.setStorageMode(if target {
        MTLStorageMode::Private
    } else {
        MTLStorageMode::Shared
    });
    descriptor.setUsage(if target {
        MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead
    } else {
        MTLTextureUsage::ShaderRead
    });
    device
        .newTextureWithDescriptor(&descriptor)
        .expect("a texture")
}

impl SmallRenderer {
    pub fn new() -> Self {
        let device = MTLCreateSystemDefaultDevice().expect("a Metal device");
        let queue = device.newCommandQueue().expect("a command queue");
        Self::on(device, queue)
    }

    pub fn on(
        device: Retained<ProtocolObject<dyn MTLDevice>>,
        queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    ) -> Self {
        let library = device
            .newLibraryWithSource_options_error(
                &NSString::from_str(include_str!("shapes.metal")),
                None,
            )
            .expect("the shaders compile");
        let pipeline = |name: &str, blended: bool| {
            let descriptor = MTLRenderPipelineDescriptor::new();
            descriptor.setVertexFunction(
                library
                    .newFunctionWithName(&NSString::from_str(&format!("{name}_vertex")))
                    .as_deref(),
            );
            descriptor.setFragmentFunction(
                library
                    .newFunctionWithName(&NSString::from_str(&format!("{name}_fragment")))
                    .as_deref(),
            );
            // SAFETY: a pipeline has a first colour attachment.
            let attachment = unsafe { descriptor.colorAttachments().objectAtIndexedSubscript(0) };
            attachment.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            attachment.setBlendingEnabled(blended);
            attachment.setSourceRGBBlendFactor(MTLBlendFactor::One);
            attachment.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            attachment.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            attachment.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            device
                .newRenderPipelineStateWithDescriptor_error(&descriptor)
                .expect("a pipeline")
        };
        let (blended, solid, masked, fading) = (
            pipeline("shape", true),
            pipeline("solid", false),
            pipeline("mask", true),
            pipeline("fade", true),
        );
        let side = usize::from(ATLAS_SIDE);
        Self {
            masks: texture(&device, MTLPixelFormat::R8Unorm, [side, side], false),
            images: texture(&device, MTLPixelFormat::BGRA8Unorm, [side, side], false),
            device,
            queue,
            blended,
            solid,
            masked,
            fading,
            draw_calls: 0,
            left_out: Vec::new(),
            tiles: Tiles::new(),
            shapes: Shapes::default(),
            buffers: [const { None }; FRAMES_IN_FLIGHT],
            frame: 0,
        }
    }

    pub fn target(&self, size: FrameSize) -> Texture {
        texture(
            &self.device,
            MTLPixelFormat::BGRA8Unorm,
            [size.width.into(), size.height.into()],
            true,
        )
    }

    pub const fn inexact(&self) -> Inexact {
        self.shapes.inexact
    }

    pub fn shape_count(&self) -> usize {
        self.shapes.shapes.len()
    }

    fn filled(&self, bytes: &[u8]) -> Buffer {
        self.device
            .newBufferWithLength_options(
                bytes.len().next_power_of_two().max(64 * 1024),
                MTLResourceOptions::StorageModeShared
                    | MTLResourceOptions::CPUCacheModeWriteCombined,
            )
            .expect("a buffer")
    }

    /// Draws `list` onto `target` in `passes` render passes, each but the first loading what the one before stored,
    /// and commits it. With `keeping`, the first pass keeps what the target holds.
    pub fn draw(
        &mut self,
        list: &DisplayList,
        scale: Scale,
        target: &Texture,
        passes: usize,
        keeping: bool,
    ) {
        let screen = [target.width() as f32, target.height() as f32];
        self.shapes.take(list, scale, screen, &mut self.tiles);
        if self.tiles.full {
            self.tiles = Tiles::new();
            self.shapes.take(list, scale, screen, &mut self.tiles);
        }
        let background = if keeping {
            None
        } else {
            self.shapes.take_background(screen)
        };
        if !self.left_out.is_empty() {
            self.shapes
                .shapes
                .retain(|shape| !self.left_out.contains(&shape.kind));
        }
        for new in self.tiles.new_pixels.drain(..) {
            let texture = if new.in_colour {
                &self.images
            } else {
                &self.masks
            };
            let region = MTLRegion {
                origin: MTLOrigin {
                    x: new.at[0],
                    y: new.at[1],
                    z: 0,
                },
                size: MTLSize {
                    width: new.size[0],
                    height: new.size[1],
                    depth: 1,
                },
            };
            // SAFETY: the pixels hold every row of the region, which lies inside the texture.
            unsafe {
                texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                    region,
                    0,
                    NonNull::new(new.pixels.as_ptr().cast_mut().cast::<c_void>()).expect("pixels"),
                    new.row_bytes,
                );
            }
        }
        // SAFETY: both are arrays of plain numbers with no padding.
        let (shapes, clips) = unsafe {
            (
                std::slice::from_raw_parts(
                    self.shapes.shapes.as_ptr().cast::<u8>(),
                    size_of_val(self.shapes.shapes.as_slice()),
                ),
                std::slice::from_raw_parts(
                    self.shapes.clips.as_ptr().cast::<u8>(),
                    size_of_val(self.shapes.clips.as_slice()),
                ),
            )
        };
        self.frame = (self.frame + 1) % FRAMES_IN_FLIGHT;
        let fits = self.buffers[self.frame]
            .as_ref()
            .is_some_and(|(one, other)| {
                one.length() >= shapes.len() && other.length() >= clips.len()
            });
        if !fits {
            self.buffers[self.frame] = Some((self.filled(shapes), self.filled(clips)));
        }
        let (shape_buffer, clip_buffer) = self.buffers[self.frame].as_ref().expect("buffers");
        // SAFETY: each buffer is at least as long as what is copied, and the graphics card is done with it.
        unsafe {
            std::ptr::copy_nonoverlapping(
                shapes.as_ptr(),
                shape_buffer.contents().as_ptr().cast(),
                shapes.len(),
            );
            std::ptr::copy_nonoverlapping(
                clips.as_ptr(),
                clip_buffer.contents().as_ptr().cast(),
                clips.len(),
            );
        }
        let count = self.shapes.shapes.len();
        let commands = self.queue.commandBuffer().expect("a command buffer");
        self.draw_calls = 0;
        for pass in 0..passes {
            let descriptor = MTLRenderPassDescriptor::new();
            // SAFETY: a render pass has a first colour attachment.
            let attachment = unsafe { descriptor.colorAttachments().objectAtIndexedSubscript(0) };
            attachment.setTexture(Some(target));
            attachment.setLoadAction(if pass == 0 && !keeping {
                MTLLoadAction::Clear
            } else {
                MTLLoadAction::Load
            });
            let [red, green, blue, alpha] = background.unwrap_or_default().map(f64::from);
            attachment.setClearColor(MTLClearColor {
                red,
                green,
                blue,
                alpha,
            });
            attachment.setStoreAction(MTLStoreAction::Store);
            let encoder = commands
                .renderCommandEncoderWithDescriptor(&descriptor)
                .expect("an encoder");
            let (first, last) = (count * pass / passes, count * (pass + 1) / passes);
            // SAFETY: the bindings are those the shaders read, and the instances drawn lie inside the buffers.
            unsafe {
                encoder.setVertexBuffer_offset_atIndex(Some(shape_buffer), 0, 0);
                encoder.setVertexBuffer_offset_atIndex(Some(clip_buffer), 0, 1);
                encoder.setVertexBytes_length_atIndex(NonNull::from(&screen).cast(), 8, 2);
                encoder.setFragmentTexture_atIndex(Some(&self.masks), 0);
                encoder.setFragmentTexture_atIndex(Some(&self.images), 1);
                let mut from = first;
                while from < last {
                    let group = |kind: u32| {
                        if matches!(kind, SOLID | PLAIN_MASK | PLAIN_FADE) {
                            kind
                        } else {
                            0
                        }
                    };
                    let kind = group(self.shapes.shapes[from].kind);
                    let run = self.shapes.shapes[from..last]
                        .iter()
                        .take_while(|shape| group(shape.kind) == kind)
                        .count();
                    encoder.setRenderPipelineState(match kind {
                        SOLID => &self.solid,
                        PLAIN_MASK => &self.masked,
                        PLAIN_FADE => &self.fading,
                        _ => &self.blended,
                    });
                    encoder.drawPrimitives_vertexStart_vertexCount_instanceCount_baseInstance(
                        MTLPrimitiveType::TriangleStrip,
                        0,
                        4,
                        run,
                        from,
                    );
                    from += run;
                    self.draw_calls += 1;
                }
            }
            encoder.endEncoding();
        }
        commands.commit();
    }

    /// The target's pixels, in rows of red, green, blue and alpha, once the graphics card has drawn them.
    pub fn pixels(&self, target: &Texture) -> Vec<u8> {
        use objc2_metal::MTLBlitCommandEncoder;
        let (width, height) = (target.width(), target.height());
        let buffer = self
            .device
            .newBufferWithLength_options(width * height * 4, MTLResourceOptions::StorageModeShared)
            .expect("a buffer");
        let commands = self.queue.commandBuffer().expect("a command buffer");
        let encoder = commands.blitCommandEncoder().expect("an encoder");
        // SAFETY: the buffer holds the whole texture.
        unsafe {
            encoder.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
                target, 0, 0, MTLOrigin { x: 0, y: 0, z: 0 }, MTLSize { width, height, depth: 1 },
                &buffer, 0, width * 4, width * height * 4,
            );
        }
        encoder.endEncoding();
        commands.commit();
        commands.waitUntilCompleted();
        // SAFETY: the buffer is that long and the copy into it is done.
        let mut pixels = unsafe {
            std::slice::from_raw_parts(buffer.contents().as_ptr().cast::<u8>(), width * height * 4)
        }
        .to_vec();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        pixels
    }
}
