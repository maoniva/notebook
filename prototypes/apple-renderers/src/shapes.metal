#include <metal_stdlib>
using namespace metal;

struct Shape {
    float4 rect;
    float4 more;
    float4 colour;
    uint kind;
    uint clip;
    uint2 unused;
};
struct RoundedClip {
    float4 rect;
    float4 rounded;
    float radius;
    float3 unused;
};
enum : uint { FILL = 0, FADE = 1, ROUNDED = 2, MASK = 3, COLOURS = 4, SOLID = 5, PLAIN_MASK = 6, PLAIN_FADE = 7 };

static float2 corner_at(uint corner, constant Shape &shape, constant RoundedClip *clips) {
    float4 clip = clips[shape.clip].rect;
    float2 low = max(floor(shape.rect.xy), clip.xy);
    float2 high = max(low, min(ceil(shape.rect.zw), clip.zw));
    return float2(corner & 1 ? high.x : low.x, corner & 2 ? high.y : low.y);
}

static float4 on_screen(float2 at, float2 screen) {
    return float4(at.x / screen.x * 2 - 1, 1 - at.y / screen.y * 2, 0, 1);
}

static float2 in_image(float2 at, constant Shape &shape) {
    return mix(shape.more.xy, shape.more.zw, (at - shape.rect.xy) / max(shape.rect.zw - shape.rect.xy, 1e-6));
}

struct Solid {
    float4 position [[position]];
    half4 colour [[flat]];
};

vertex Solid solid_vertex(uint corner [[vertex_id]], uint number [[instance_id]],
                          constant Shape *shapes [[buffer(0)]], constant RoundedClip *clips [[buffer(1)]],
                          constant float2 &screen [[buffer(2)]]) {
    constant Shape &shape = shapes[number];
    return {on_screen(corner_at(corner, shape, clips), screen), half4(shape.colour)};
}

fragment half4 solid_fragment(Solid drawn [[stage_in]]) {
    return drawn.colour;
}

struct Masked {
    float4 position [[position]];
    float2 at_in_image;
    half4 colour [[flat]];
};

vertex Masked mask_vertex(uint corner [[vertex_id]], uint number [[instance_id]],
                          constant Shape *shapes [[buffer(0)]], constant RoundedClip *clips [[buffer(1)]],
                          constant float2 &screen [[buffer(2)]]) {
    constant Shape &shape = shapes[number];
    float2 at = corner_at(corner, shape, clips);
    return {on_screen(at, screen), in_image(at, shape), half4(shape.colour)};
}

fragment half4 mask_fragment(Masked drawn [[stage_in]], texture2d<half> masks [[texture(0)]]) {
    constexpr sampler nearest(coord::pixel, filter::nearest);
    return drawn.colour * masks.sample(nearest, drawn.at_in_image).r;
}

struct Fading {
    float4 position [[position]];
    half4 colour;
};

vertex Fading fade_vertex(uint corner [[vertex_id]], uint number [[instance_id]],
                          constant Shape *shapes [[buffer(0)]], constant RoundedClip *clips [[buffer(1)]],
                          constant float2 &screen [[buffer(2)]]) {
    constant Shape &shape = shapes[number];
    float2 at = corner_at(corner, shape, clips);
    float down = (at.y - shape.rect.y) / (shape.rect.w - shape.rect.y);
    return {on_screen(at, screen), half4(shape.colour * mix(shape.more.x, shape.more.y, down))};
}

fragment half4 fade_fragment(Fading drawn [[stage_in]]) {
    return drawn.colour;
}

struct Drawn {
    float4 position [[position]];
    float2 at_in_image;
    float4 colour [[flat]];
    float4 rect [[flat]];
    float4 rounded [[flat]];
    float2 more [[flat]];
    float radius [[flat]];
    uint kind [[flat]];
};

vertex Drawn shape_vertex(uint corner [[vertex_id]], uint number [[instance_id]],
                          constant Shape *shapes [[buffer(0)]], constant RoundedClip *clips [[buffer(1)]],
                          constant float2 &screen [[buffer(2)]]) {
    constant Shape &shape = shapes[number];
    constant RoundedClip &clip = clips[shape.clip];
    float2 at = corner_at(corner, shape, clips);
    return {on_screen(at, screen), in_image(at, shape), shape.colour, shape.rect, clip.rounded,
            shape.more.xy, clip.radius, shape.kind};
}

static float rounded_cover(float2 at, float4 rect, float radius) {
    float2 half_size = (rect.zw - rect.xy) / 2;
    float2 from_corner = abs(at - (rect.xy + rect.zw) / 2) - half_size + radius;
    float outside = length(max(from_corner, 0)) + min(max(from_corner.x, from_corner.y), 0.0) - radius;
    return saturate(0.5 - outside);
}

static float flat_cover(float2 at, float4 rect) {
    float2 covered = saturate(min(at + 0.5, rect.zw) - max(at - 0.5, rect.xy));
    return covered.x * covered.y;
}

fragment float4 shape_fragment(Drawn drawn [[stage_in]],
                               texture2d<float> masks [[texture(0)]],
                               texture2d<float> images [[texture(1)]]) {
    constexpr sampler nearest(coord::pixel, filter::nearest);
    float4 colour = drawn.colour;
    float2 at = drawn.position.xy;
    switch (drawn.kind) {
        case FILL: colour *= flat_cover(at, drawn.rect); break;
        case FADE: {
            float down = saturate((at.y - drawn.rect.y) / (drawn.rect.w - drawn.rect.y));
            colour *= mix(drawn.more.x, drawn.more.y, down) * flat_cover(at, drawn.rect);
            break;
        }
        case ROUNDED: colour *= rounded_cover(at, drawn.rect, drawn.more.x); break;
        case MASK: colour *= masks.sample(nearest, drawn.at_in_image).r; break;
        case COLOURS: colour = images.sample(nearest, drawn.at_in_image) * colour.a; break;
    }
    if (drawn.radius > 0) colour *= rounded_cover(at, drawn.rounded, drawn.radius);
    return colour;
}
