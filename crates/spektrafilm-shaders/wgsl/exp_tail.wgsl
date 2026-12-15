// Symmetric recursive exponential tail.
//
// One-pole forward then backward filter per row, then per column:
//   y = a·y_prev + (1 − a)·x,  a = exp(−1/λ)
// Edge state repeats first/last sample. Row pass: src -> mid, then mid in
// place. Column pass: mid -> mid in place, then backward writes out, scaled
// or added. Keeping the column-forward state in mid lets out carry an existing
// accumulator (DIR's size blur) without being clobbered.

struct Params {
    width: u32,
    height: u32,
    vertical: u32,
    backward: u32,
    accumulate: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    a: vec4<f32>,
    b: vec4<f32>,
    scale: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> src: array<f32>;
@group(0) @binding(2) var<storage, read_write> mid: array<f32>;
@group(0) @binding(3) var<storage, read_write> out: array<f32>;

fn at(line: u32, i: u32, c: u32) -> u32 {
    if params.vertical != 0u {
        return (i * params.width + line) * 3u + c;
    }
    return (line * params.width + i) * 3u + c;
}

fn read_forward(k: u32) -> f32 {
    if params.vertical == 0u { return src[k]; }
    return mid[k];
}

fn read_backward(k: u32) -> f32 {
    return mid[k];
}

fn store(k: u32, c: u32, v: f32) {
    if params.vertical == 0u {
        mid[k] = v;
    } else if params.backward == 0u {
        // Keep the column forward state in `mid`: `out` may already hold the
        // blurred result this tail accumulates into (DIR).
        mid[k] = v;
    } else if params.accumulate != 0u {
        out[k] += params.scale[c] * v;
    } else {
        out[k] = params.scale[c] * v;
    }
}

override WORKGROUP_SIZE: u32 = 64u;

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
) {
    let t = gid.y * groups.x * WORKGROUP_SIZE + gid.x;
    var n = params.width;
    var lines = params.height;
    if params.vertical != 0u {
        n = params.height;
        lines = params.width;
    }
    let line = t / 3u;
    let c = t % 3u;
    if line >= lines { return; }

    let a = params.a[c];
    let b = params.b[c];
    if params.backward == 0u {
        var state = read_forward(at(line, 0u, c));
        for (var j = 0u; j < n; j++) {
            let k = at(line, j, c);
            state = b * read_forward(k) + a * state;
            store(k, c, state);
        }
    } else {
        var state = read_backward(at(line, n - 1u, c));
        for (var j = i32(n) - 1; j >= 0; j--) {
            let k = at(line, u32(j), c);
            state = b * read_backward(k) + a * state;
            store(k, c, state);
        }
    }
}
