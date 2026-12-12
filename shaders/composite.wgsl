// WebGPU compute shader starter for the backend adapter.
// Inputs are linear-light premultiplied RGBA values; host must bind storage buffers
// and dispatch one invocation per pixel. This kernel is intentionally simple and
// serves as a parity-tested primitive, not a complete scene rasterizer.
struct PixelBuffer { values: array<vec4<f32>> };
@group(0) @binding(0) var<storage, read> source: PixelBuffer;
@group(0) @binding(1) var<storage, read_write> destination: PixelBuffer;
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.y * 1024u + id.x;
    let src = source.values[index];
    let dst = destination.values[index];
    let out_a = src.a + dst.a * (1.0 - src.a);
    let out_rgb = src.rgb + dst.rgb * (1.0 - src.a);
    destination.values[index] = vec4<f32>(out_rgb, out_a);
}
