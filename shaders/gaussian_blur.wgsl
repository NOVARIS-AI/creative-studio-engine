// Separable Gaussian blur over linear-light premultiplied RGBA32F pixels.
struct PixelBuffer { values: array<vec4<f32>> };
struct BlurDimensions {
    width: u32,
    height: u32,
    radius: u32,
    axis: u32,
    sigma: f32,
    padding0: u32,
    padding1: u32,
    padding2: u32,
};
@group(0) @binding(0) var<storage, read> input_pixels: PixelBuffer;
@group(0) @binding(1) var<storage, read_write> output_pixels: PixelBuffer;
@group(0) @binding(2) var<uniform> dimensions: BlurDimensions;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= dimensions.width || id.y >= dimensions.height) { return; }
    let centre = vec2<i32>(i32(id.x), i32(id.y));
    let extent = vec2<i32>(i32(dimensions.width) - 1, i32(dimensions.height) - 1);
    let sigma2 = 2.0 * dimensions.sigma * dimensions.sigma;
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var offset = -i32(dimensions.radius); offset <= i32(dimensions.radius); offset = offset + 1) {
        var sample_position = centre;
        if (dimensions.axis == 0u) {
            sample_position.x = clamp(centre.x + offset, 0, extent.x);
        } else {
            sample_position.y = clamp(centre.y + offset, 0, extent.y);
        }
        let distance = f32(offset);
        let weight = exp(-(distance * distance) / sigma2);
        let index = u32(sample_position.y) * dimensions.width + u32(sample_position.x);
        sum += input_pixels.values[index] * weight;
        total += weight;
    }
    output_pixels.values[id.y * dimensions.width + id.x] = sum / max(total, 1e-8);
}
