// WebGPU compute shader starter for the backend adapter.
// Buffers use linear-light premultiplied RGBA values. The host binds dimensions
// and dispatches ceil(width/8) x ceil(height/8) workgroups.
struct PixelBuffer { values: array<vec4<f32>> };
struct Dimensions { width: u32, height: u32 };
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
    let out_a = src.a + dst.a * (1.0 - src.a);
    let out_rgb = src.rgb + dst.rgb * (1.0 - src.a);
    destination.values[index] = vec4<f32>(out_rgb, out_a);
}
