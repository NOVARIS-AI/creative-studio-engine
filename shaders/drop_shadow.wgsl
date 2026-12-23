// GPU drop-shadow mask filtering and source-over composition.
// Source and destination pixels are linear-light premultiplied RGBA32F.
struct PixelBuffer { values: array<vec4<f32>> };
struct ScalarBuffer { values: array<f32> };
struct ShadowParams {
    width: u32,
    height: u32,
    radius: u32,
    padding0: u32,
    sigma: f32,
    offset_x: f32,
    offset_y: f32,
    padding1: f32,
    color: vec4<f32>,
};
@group(0) @binding(0) var<storage, read> source_pixels: PixelBuffer;
@group(0) @binding(1) var<storage, read_write> horizontal_mask: ScalarBuffer;
@group(0) @binding(2) var<uniform> params: ShadowParams;

@compute @workgroup_size(8, 8, 1)
fn horizontal(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) { return; }
    let sigma2 = max(2.0 * params.sigma * params.sigma, 1e-8);
    var sum = 0.0;
    var total = 0.0;
    for (var offset = -i32(params.radius); offset <= i32(params.radius); offset = offset + 1) {
        let sample_x = i32(id.x) + offset;
        let weight = exp(-(f32(offset) * f32(offset)) / sigma2);
        total += weight;
        if (sample_x >= 0 && sample_x < i32(params.width)) {
            let index = id.y * params.width + u32(sample_x);
            sum += source_pixels.values[index].a * weight;
        }
    }
    horizontal_mask.values[id.y * params.width + id.x] = sum / max(total, 1e-8);
}

@group(0) @binding(3) var<storage, read> horizontal_input: ScalarBuffer;
@group(0) @binding(4) var<storage, read_write> blurred_mask: ScalarBuffer;
@group(0) @binding(5) var<uniform> vertical_params: ShadowParams;

@compute @workgroup_size(8, 8, 1)
fn vertical(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= vertical_params.width || id.y >= vertical_params.height) { return; }
    let sigma2 = max(2.0 * vertical_params.sigma * vertical_params.sigma, 1e-8);
    var sum = 0.0;
    var total = 0.0;
    for (var offset = -i32(vertical_params.radius); offset <= i32(vertical_params.radius); offset = offset + 1) {
        let sample_y = i32(id.y) + offset;
        let weight = exp(-(f32(offset) * f32(offset)) / sigma2);
        total += weight;
        if (sample_y >= 0 && sample_y < i32(vertical_params.height)) {
            let index = u32(sample_y) * vertical_params.width + id.x;
            sum += horizontal_input.values[index] * weight;
        }
    }
    blurred_mask.values[id.y * vertical_params.width + id.x] = sum / max(total, 1e-8);
}

@group(0) @binding(6) var<storage, read> foreground_pixels: PixelBuffer;
@group(0) @binding(7) var<storage, read> destination_pixels: PixelBuffer;
@group(0) @binding(8) var<storage, read> shadow_mask: ScalarBuffer;
@group(0) @binding(9) var<storage, read_write> output_pixels: PixelBuffer;
@group(0) @binding(10) var<uniform> composite_params: ShadowParams;

@compute @workgroup_size(8, 8, 1)
fn composite(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= composite_params.width || id.y >= composite_params.height) { return; }
    let index = id.y * composite_params.width + id.x;
    let shifted = vec2<i32>(i32(id.x), i32(id.y)) -
        vec2<i32>(round(composite_params.offset_x), round(composite_params.offset_y));
    var mask = 0.0;
    if (shifted.x >= 0 && shifted.y >= 0 &&
        shifted.x < i32(composite_params.width) &&
        shifted.y < i32(composite_params.height)) {
        let mask_index = u32(shifted.y) * composite_params.width + u32(shifted.x);
        mask = shadow_mask.values[mask_index];
    }
    let shadow_alpha = clamp(mask * composite_params.color.a, 0.0, 1.0);
    let shadow = vec4<f32>(composite_params.color.rgb * shadow_alpha, shadow_alpha);
    let destination = destination_pixels.values[index];
    let under = shadow + destination * (1.0 - shadow.a);
    let foreground = foreground_pixels.values[index];
    output_pixels.values[index] = foreground + under * (1.0 - foreground.a);
}
