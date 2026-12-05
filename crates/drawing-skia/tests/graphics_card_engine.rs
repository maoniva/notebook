use skia_safe::gpu::{DirectContext, direct_contexts};

#[cfg(feature = "metal")]
type BackendContext = skia_safe::gpu::mtl::BackendContext;
#[cfg(all(feature = "vulkan", not(feature = "metal")))]
type BackendContext = skia_safe::gpu::vk::BackendContext<'static>;

#[cfg(feature = "metal")]
const MAKE_CONTEXT: fn(&BackendContext) -> Option<DirectContext> =
    |backend| direct_contexts::make_metal(backend, None);
#[cfg(all(feature = "vulkan", not(feature = "metal")))]
const MAKE_CONTEXT: fn(&BackendContext) -> Option<DirectContext> =
    |backend| direct_contexts::make_vulkan(backend, None);

#[test]
fn the_graphics_card_engine_is_linked() {
    std::hint::black_box(MAKE_CONTEXT);
}
