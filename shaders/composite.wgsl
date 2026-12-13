// Linear-light, premultiplied RGBA source-over compute kernel.
// Host contract: two tightly packed vec4<f32> storage buffers, one output pixel
// per invocation, dimensions uniform, and ceil(width/8) x ceil(height/8) groups.
struct PixelBuffer { values: array<vec4<f32>> };
struct Dimensions { width: u32, height: u32, padding: vec2<u32> };
@group(0) @binding(0) var<storage, read> source: PixelBuffer;
@group(0) @binding(1) var<storage, read_write> destination: PixelBuffer;
@group(0) @binding(2) var<uniform> dimensions: Dimensions;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= dimensions.width || id.y >= dimensions.height) {
        return;
    }
    let index = id.y * dimensions.width + id.x;
    let src = source.values[index];
    let dst = destination.values[index];
    let remaining = 1.0 - clamp(src.a, 0.0, 1.0);
    destination.values[index] = vec4<f32>(
        src.rgb + dst.rgb * remaining,
        src.a + dst.a * remaining
    );
}
