// GPU-native axis-aligned primitive rasterization.
// Shapes are composited back-to-front in linear-light premultiplied RGBA.
struct Shape {
    bounds: vec4<f32>,
    color: vec4<f32>,
    kind: u32,
    padding0: u32,
    padding1: u32,
    padding2: u32,
};
struct ShapeBuffer { values: array<Shape> };
struct PixelBuffer { values: array<vec4<f32>> };
struct Dimensions { width: u32, height: u32, shape_count: u32, padding: u32 };
@group(0) @binding(0) var<storage, read> shapes: ShapeBuffer;
@group(0) @binding(1) var<storage, read_write> output: PixelBuffer;
@group(0) @binding(2) var<uniform> dimensions: Dimensions;

fn srgb_to_linear(v: f32) -> f32 {
    if (v <= 0.04045) { return v / 12.92; }
    return pow((v + 0.055) / 1.055, 2.4);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= dimensions.width || id.y >= dimensions.height) { return; }
    let point = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    let index = id.y * dimensions.width + id.x;
    var dst = output.values[index];
    for (var i = 0u; i < dimensions.shape_count; i = i + 1u) {
        let shape = shapes.values[i];
        let lo = shape.bounds.xy;
        let hi = shape.bounds.zw;
        var inside = all(point >= lo) && all(point < hi);
        if (shape.kind == 1u) {
            let centre = (lo + hi) * 0.5;
            let radius = (hi - lo) * 0.5;
            let q = (point - centre) / radius;
            inside = dot(q, q) <= 1.0;
        }
        if (inside) {
            let alpha = clamp(shape.color.a, 0.0, 1.0);
            let src = vec4<f32>(
                srgb_to_linear(clamp(shape.color.r, 0.0, 1.0)) * alpha,
                srgb_to_linear(clamp(shape.color.g, 0.0, 1.0)) * alpha,
                srgb_to_linear(clamp(shape.color.b, 0.0, 1.0)) * alpha,
                alpha
            );
            dst = src + dst * (1.0 - src.a);
        }
    }
    output.values[index] = dst;
}
