struct Pixels { values: array<vec4<f32>> };
struct Params { width: u32, height: u32, mode: u32, pad: u32 };
@group(0) @binding(0) var<storage, read> src: Pixels;
@group(0) @binding(1) var<storage, read> dst: Pixels;
@group(0) @binding(2) var<storage, read_write> out: Pixels;
@group(0) @binding(3) var<uniform> p: Params;

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(low, high, c > vec3<f32>(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(low, high, c > vec3<f32>(0.04045));
}

fn blend(s: f32, d: f32, m: u32) -> f32 {
    switch m {
        case 1u: { return s * d; }
        case 2u: { return s + d - s * d; }
        case 3u: {
            if (d <= 0.5) { return 2.0 * s * d; }
            return 1.0 - 2.0 * (1.0 - s) * (1.0 - d);
        }
        case 4u: { return min(s, d); }
        case 5u: { return max(s, d); }
        case 6u: { return abs(d - s); }
        default: { return s; }
    }
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.width || id.y >= p.height) { return; }
    let i = id.y * p.width + id.x;
    let s = src.values[i];
    let d = dst.values[i];
    let sa = clamp(s.a, 0.0, 1.0);
    let da = clamp(d.a, 0.0, 1.0);
    let source_linear = select(vec3<f32>(0.0), s.rgb / max(sa, 1e-8), sa > 1e-8);
    let destination_linear = select(vec3<f32>(0.0), d.rgb / max(da, 1e-8), da > 1e-8);
    let source_srgb = to_srgb(source_linear);
    let destination_srgb = to_srgb(destination_linear);
    let blended_srgb = vec3<f32>(
        blend(source_srgb.r, destination_srgb.r, p.mode),
        blend(source_srgb.g, destination_srgb.g, p.mode),
        blend(source_srgb.b, destination_srgb.b, p.mode)
    );
    let out_a = sa + da * (1.0 - sa);
    if (out_a <= 1e-8) {
        out.values[i] = vec4<f32>(0.0);
        return;
    }
    let out_srgb = (
        (1.0 - sa) * da * destination_srgb
        + (1.0 - da) * sa * source_srgb
        + sa * da * blended_srgb
    ) / out_a;
    out.values[i] = vec4<f32>(to_linear(out_srgb) * out_a, out_a);
}
