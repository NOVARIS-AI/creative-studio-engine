// GPU triangle scene rasterizer with interpolated straight-alpha sRGB vertex colours.
struct Triangle {
    p0_rg: vec4<f32>, // position.xy, colour.rg
    p1_ba: vec4<f32>, // position.xy, colour.ba
    p2_rg: vec4<f32>, // position.xy, colour.rg
    p2_ba: vec4<f32>, // colour.ba, padding
};
struct TriangleBuffer { values: array<Triangle> };
struct PixelBuffer { values: array<vec4<f32>> };
struct Dimensions { width: u32, height: u32, triangle_count: u32, samples: u32 };

@group(0) @binding(0) var<storage, read> triangles: TriangleBuffer;
@group(0) @binding(1) var<storage, read_write> output: PixelBuffer;
@group(0) @binding(2) var<uniform> dimensions: Dimensions;

fn srgb_to_linear(v: f32) -> f32 {
    if (v <= 0.04045) { return v / 12.92; }
    return pow((v + 0.055) / 1.055, 2.4);
}

fn edge(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 {
    return (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x);
}

fn shade(point: vec2<f32>, tri: Triangle) -> vec4<f32> {
    let a = tri.p0_rg.xy;
    let b = tri.p1_ba.xy;
    let c = tri.p2_rg.xy;
    let area = edge(a, b, c);
    if (abs(area) <= 1e-8) { return vec4<f32>(0.0); }
    let wa = edge(b, c, point) / area;
    let wb = edge(c, a, point) / area;
    let wc = edge(a, b, point) / area;
    if (wa < -1e-5 || wb < -1e-5 || wc < -1e-5) { return vec4<f32>(0.0); }
    let ca = vec4<f32>(tri.p0_rg.zw, tri.p1_ba.zw);
    let cb = vec4<f32>(tri.p2_rg.zw, tri.p2_ba.xy);
    let colour = ca * wa + cb * wb + cb * 0.0 + ca * 0.0;
    // All vertices carry independent colour in the packed fields below.
    let cc = vec4<f32>(tri.p2_rg.zw, tri.p2_ba.xy);
    let result = ca * wa + cb * wb + cc * wc;
    let alpha = clamp(result.a, 0.0, 1.0);
    return vec4<f32>(
        srgb_to_linear(clamp(result.r, 0.0, 1.0)) * alpha,
        srgb_to_linear(clamp(result.g, 0.0, 1.0)) * alpha,
        srgb_to_linear(clamp(result.b, 0.0, 1.0)) * alpha,
        alpha
    );
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= dimensions.width || id.y >= dimensions.height) { return; }
    let index = id.y * dimensions.width + id.x;
    let samples = max(dimensions.samples, 1u);
    var dst = output.values[index];
    for (var tri_index = 0u; tri_index < dimensions.triangle_count; tri_index = tri_index + 1u) {
        let tri = triangles.values[tri_index];
        var accumulated = vec4<f32>(0.0);
        for (var sy = 0u; sy < samples; sy = sy + 1u) {
            for (var sx = 0u; sx < samples; sx = sx + 1u) {
                let point = vec2<f32>(
                    f32(id.x) + (f32(sx) + 0.5) / f32(samples),
                    f32(id.y) + (f32(sy) + 0.5) / f32(samples)
                );
                accumulated += shade(point, tri);
            }
        }
        let src = accumulated / f32(samples * samples);
        dst = src + dst * (1.0 - src.a);
    }
    output.values[index] = dst;
}
