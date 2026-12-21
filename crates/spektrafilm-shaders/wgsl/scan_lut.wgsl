struct Params {
    n_pixels: u32,
    size: u32,
    _pad0: u32,
    _pad1: u32,
    input_to_rec709: array<vec4<f32>, 3>,
    rec709_to_output: array<vec4<f32>, 3>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> input_rgb: array<f32>;
@group(0) @binding(2) var<storage, read_write> output_rgb: array<f32>;
@group(0) @binding(3) var<storage, read> lut: array<vec4<f32>>;

override WORKGROUP_SIZE: u32 = 256u;

fn input_matrix(value: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(params.input_to_rec709[0].xyz, value),
        dot(params.input_to_rec709[1].xyz, value),
        dot(params.input_to_rec709[2].xyz, value),
    );
}

fn output_matrix(value: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(params.rec709_to_output[0].xyz, value),
        dot(params.rec709_to_output[1].xyz, value),
        dot(params.rec709_to_output[2].xyz, value),
    );
}

fn at(r: u32, g: u32, b: u32) -> vec3<f32> {
    return lut[(b * params.size + g) * params.size + r].xyz;
}

fn sample_lut(value: vec3<f32>) -> vec3<f32> {
    let p = clamp(value, vec3<f32>(0.0), vec3<f32>(1.0)) * f32(params.size - 1u);
    let base = min(vec3<u32>(floor(p)), vec3<u32>(params.size - 2u));
    let f = p - vec3<f32>(base);
    let c000 = at(base.x, base.y, base.z);
    let c111 = at(base.x + 1u, base.y + 1u, base.z + 1u);
    var c1: vec3<f32>;
    var c2: vec3<f32>;
    var w1: f32;
    var w2: f32;
    var w3: f32;
    if f.x >= f.y && f.y >= f.z {
        c1 = at(base.x + 1u, base.y, base.z); c2 = at(base.x + 1u, base.y + 1u, base.z);
        w1 = f.x; w2 = f.y; w3 = f.z;
    } else if f.x >= f.z && f.z >= f.y {
        c1 = at(base.x + 1u, base.y, base.z); c2 = at(base.x + 1u, base.y, base.z + 1u);
        w1 = f.x; w2 = f.z; w3 = f.y;
    } else if f.z >= f.x && f.x >= f.y {
        c1 = at(base.x, base.y, base.z + 1u); c2 = at(base.x + 1u, base.y, base.z + 1u);
        w1 = f.z; w2 = f.x; w3 = f.y;
    } else if f.z >= f.y && f.y >= f.x {
        c1 = at(base.x, base.y, base.z + 1u); c2 = at(base.x, base.y + 1u, base.z + 1u);
        w1 = f.z; w2 = f.y; w3 = f.x;
    } else if f.y >= f.x && f.x >= f.z {
        c1 = at(base.x, base.y + 1u, base.z); c2 = at(base.x + 1u, base.y + 1u, base.z);
        w1 = f.y; w2 = f.x; w3 = f.z;
    } else {
        c1 = at(base.x, base.y + 1u, base.z); c2 = at(base.x, base.y + 1u, base.z + 1u);
        w1 = f.y; w2 = f.z; w3 = f.x;
    }
    return c000 + (c1 - c000) * w1 + (c2 - c1) * w2 + (c111 - c2) * w3;
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= params.n_pixels { return; }
    let source = vec3<f32>(input_rgb[i * 3u], input_rgb[i * 3u + 1u], input_rgb[i * 3u + 2u]);
    let rec709 = input_matrix(source);
    let e_gamut = vec3<f32>(
        dot(vec3<f32>(0.5594630649, 0.3047758203, 0.1358129409), rec709),
        dot(vec3<f32>(0.0762332698, 0.7879524553, 0.1357748534), rec709),
        dot(vec3<f32>(0.0655375135, 0.1645427382, 0.7697415799), rec709),
    );
    let allocated = clamp((log2(max(e_gamut, vec3<f32>(1e-10))) + 12.47393) / 24.99999881, vec3<f32>(0.0), vec3<f32>(1.0));
    // Table stores BT.1886-encoded Rec.709 display codes, decoded to linear.
    let rendered = pow(max(sample_lut(allocated), vec3<f32>(0.0)), vec3<f32>(2.4));
    let output = output_matrix(rendered);
    output_rgb[i * 3u] = output.r;
    output_rgb[i * 3u + 1u] = output.g;
    output_rgb[i * 3u + 2u] = output.b;
}
