// Post adjustments in the display pass: `PostProcess::apply_rgb`
// (crates/spektrafilm-core/src/post.rs) with the same tables and the same
// f32 arithmetic, so a presented frame matches the CPU's adjusted scan.
// Appended to the display shaders, which declare `post` (a `Post`) and
// `post_tables` (decode, encode and tone, `POST_LUT` values each) at their
// own bindings.

const POST_LUT: u32 = 4096u;
/// The colour-shaping parameters follow the three tables in `post_tables`.
const POST_PARAMS: u32 = POST_LUT * 3u;

struct Post {
    on: u32,
    encoded: u32,
    saturation: f32,
    luma: vec4<f32>,
    film_compression: vec4<f32>,
    film_expand: vec4<f32>,
    skin: vec4<f32>,
    skin_flags: vec4<f32>,
}

fn post_rgb_to_hsv(c: vec3<f32>) -> vec3<f32> {
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let d = hi - lo;
    var h = 0.0;
    if d > 1e-8 {
        if hi == c.r { h = 60.0 * ((c.g - c.b) / d - floor((c.g - c.b) / d / 6.0) * 6.0); }
        else if hi == c.g { h = 60.0 * ((c.b - c.r) / d + 2.0); }
        else { h = 60.0 * ((c.r - c.g) / d + 4.0); }
    }
    return vec3<f32>(h, select(0.0, d / hi, hi > 1e-8), hi);
}

fn post_matrix_rgb(matrix: array<vec4<f32>, 3>, rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(matrix[0].xyz, rgb), dot(matrix[1].xyz, rgb), dot(matrix[2].xyz, rgb));
}

const UCS_L_STAR_RANGE: f32 = 2.0988838;
const UCS_L_STAR_UPPER: f32 = 2.09885;

fn post_y_to_l_star(y: f32) -> f32 {
    let y_hat = pow(max(y, 0.0), 0.63165134);
    return UCS_L_STAR_RANGE * y_hat / (y_hat + 1.1242677);
}

fn post_xyz_to_jch(xyz: vec3<f32>) -> vec3<f32> {
    let safe_xyz = max(xyz, vec3<f32>(0.0));
    let total = safe_xyz.x + safe_xyz.y + safe_xyz.z;
    var xy = vec2<f32>(0.3127, 0.3290);
    if total > 0.0 { xy = safe_xyz.xy / total; }
    let uvd = vec3<f32>(
        -0.783941 * xy.x + 0.27751298 * xy.y + 0.15383658,
         0.74527353 * xy.x - 0.20537587 * xy.y - 0.16547838,
         0.3187073 * xy.x + 2.167437 * xy.y + 0.29132056);
    let divisor = select(-max(abs(uvd.z), 1e-30), max(abs(uvd.z), 1e-30), uvd.z >= 0.0);
    let u = uvd.x / divisor;
    let v = uvd.y / divisor;
    let us = 1.3965623 * u / (abs(u) + 1.4921736);
    let vs = 1.4513954 * v / (abs(v) + 1.5248864);
    let up = -1.1249839 * us - 0.9804837 * vs;
    let vp = 1.8632332 * us + 1.9718531 * vs;
    let ls = post_y_to_l_star(safe_xyz.y);
    let lw = post_y_to_l_star(1.0);
    let m2 = up * up + vp * vp;
    return vec3<f32>(ls / lw,
        15.932994 * pow(ls, 0.65239975) * pow(m2, 0.6007557) / lw,
        atan2(vp, up));
}

fn post_jch_to_xyz(jch: vec3<f32>) -> vec3<f32> {
    let lw = post_y_to_l_star(1.0);
    let ls = clamp(jch.x * lw, 0.0, UCS_L_STAR_UPPER);
    var m = 0.0;
    if ls != 0.0 { m = pow(max(jch.y * lw / (15.932994 * pow(ls, 0.65239975)), 0.0), 0.83228505); }
    let up = m * cos(jch.z);
    let vp = m * sin(jch.z);
    let us = -5.0375224 * up - 2.5048563 * vp;
    let vs = 4.7600293 * up + 2.874013 * vp;
    let u = -1.4921736 * us / (abs(us) - 1.3965623);
    let v = -1.5248864 * vs / (abs(vs) - 1.4513955);
    let xd = 0.16717148 * u + 0.1412998 * v - 0.008015313;
    let yd = -0.15095909 * u - 0.15518506 * v - 0.008433124;
    let zd = 0.94025475 * u + v - 0.025632596;
    let divisor = select(-max(abs(zd), 1e-30), max(abs(zd), 1e-30), zd >= 0.0);
    let x = xd / divisor;
    let y = yd / divisor;
    let luminance = pow(max(1.1242677 * ls / (UCS_L_STAR_RANGE - ls), 0.0), 1.5831518);
    if abs(y) <= 1e-30 { return vec3<f32>(0.0, luminance, 0.0); }
    return vec3<f32>(luminance * x / y, luminance, luminance * (1.0 - x - y) / y);
}

fn post_hue_delta(hue_a: f32, hue_b: f32) -> f32 {
    return atan2(sin(hue_b - hue_a), cos(hue_b - hue_a));
}

fn post_hue_distance(hue_a: f32, hue_b: f32) -> f32 {
    let difference = abs(hue_a - hue_b);
    return min(difference, 360.0 - difference);
}

fn post_is_in_gamut(rgb: vec3<f32>) -> bool {
    return all(rgb >= vec3<f32>(0.0)) && all(rgb <= vec3<f32>(1.0));
}

fn post_rgb_to_hsl(rgb: vec3<f32>) -> vec3<f32> {
    let hi = max(rgb.r, max(rgb.g, rgb.b));
    let lo = min(rgb.r, min(rgb.g, rgb.b));
    let d = hi - lo;
    let l = (hi + lo) * 0.5;
    if d <= 1e-6 { return vec3<f32>(0.0, 0.0, l); }
    var h = 0.0;
    if hi == rgb.r { h = (rgb.g - rgb.b) / d; }
    else if hi == rgb.g { h = (rgb.b - rgb.r) / d + 2.0; }
    else { h = (rgb.r - rgb.g) / d + 4.0; }
    h = h * 60.0;
    if h < 0.0 { h += 360.0; }
    let s = select(d / max(2.0 - hi - lo, 1e-6), d / max(hi + lo, 1e-6), l < 0.5);
    return vec3<f32>(h, s, l);
}

fn post_hsl_to_rgb(hsl: vec3<f32>) -> vec3<f32> {
    let c = (1.0 - abs(2.0 * hsl.z - 1.0)) * hsl.y;
    let sector = hsl.x / 60.0;
    let x = c * (1.0 - abs((sector - 2.0 * floor(sector / 2.0)) - 1.0));
    let m = hsl.z - c * 0.5;
    var rgb = vec3<f32>(c, x, 0.0);
    if sector >= 1.0 && sector < 2.0 { rgb = vec3<f32>(x, c, 0.0); }
    else if sector >= 2.0 && sector < 3.0 { rgb = vec3<f32>(0.0, c, x); }
    else if sector >= 3.0 && sector < 4.0 { rgb = vec3<f32>(0.0, x, c); }
    else if sector >= 4.0 && sector < 5.0 { rgb = vec3<f32>(x, 0.0, c); }
    else if sector >= 5.0 { rgb = vec3<f32>(c, 0.0, x); }
    return clamp(rgb + vec3<f32>(m), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn post_skin_shaper(rgb: vec3<f32>) -> vec3<f32> {
    let hsl = post_rgb_to_hsl(rgb);
    let target_hue = (20.0 - clamp(post.skin.w, -30.0, 30.0) + 360.0) % 360.0;
    let hue_width = clamp(post.skin_flags.x, 15.0, 65.0);
    let hue_distance = post_hue_distance(hsl.x, target_hue);
    let hue_mask = exp(-(hue_distance * hue_distance) / (hue_width * hue_width));
    let luma_width = 0.4 * clamp(post.skin_flags.z, 0.25, 1.75);
    let luma_distance = abs(hsl.z - clamp(post.skin_flags.y, 0.0, 1.0));
    let luma_mask = exp(-(luma_distance * luma_distance) / (luma_width * luma_width));
    let mask = hue_mask * luma_mask;

    let dens = -clamp(post.skin.y, -1.0, 1.0);
    let sat = clamp(post.skin.x, -1.0, 0.999);
    let red = vec3<f32>(1.0 + dens, -sat + dens, -sat + dens);
    let green = vec3<f32>(-sat + dens, 1.0 + dens, -sat + dens);
    let blue = vec3<f32>(-sat + dens, -sat + dens, 1.0 + dens);
    let cyan_dens = dens * 0.8;
    let magenta_dens = dens * 0.8;
    let yellow_dens = dens * 0.6;
    let cyan = vec3<f32>(-sat + cyan_dens, 1.0 + cyan_dens, 1.0 + cyan_dens);
    let magenta = vec3<f32>(1.0 + magenta_dens, -sat + magenta_dens, 1.0 + magenta_dens);
    let yellow = vec3<f32>(1.0 + yellow_dens, 1.0 + yellow_dens, -sat + yellow_dens);
    var adjusted = vec3<f32>(0.0);
    if rgb.r > rgb.g {
        if rgb.g > rgb.b {
            adjusted = rgb.r * red + rgb.g * (yellow - red) + rgb.b * (vec3<f32>(1.0) - yellow);
        } else if rgb.r > rgb.b {
            adjusted = rgb.r * red + rgb.g * (vec3<f32>(1.0) - magenta) + rgb.b * (magenta - red);
        } else {
            adjusted = rgb.r * (magenta - blue) + rgb.g * (vec3<f32>(1.0) - magenta) + rgb.b * blue;
        }
    } else if rgb.b > rgb.g {
        adjusted = rgb.r * (vec3<f32>(1.0) - cyan) + rgb.g * (cyan - blue) + rgb.b * blue;
    } else if rgb.b > rgb.r {
        adjusted = rgb.r * (vec3<f32>(1.0) - cyan) + rgb.g * green + rgb.b * (cyan - green);
    } else {
        adjusted = rgb.r * (yellow - green) + rgb.g * green + rgb.b * (vec3<f32>(1.0) - yellow);
    }
    var shaped_hsl = post_rgb_to_hsl(clamp(adjusted, vec3<f32>(0.0), vec3<f32>(1.0)));
    shaped_hsl.x = (shaped_hsl.x - clamp(post.skin.z, -60.0, 60.0) + 360.0) % 360.0;
    let shaped = post_hsl_to_rgb(shaped_hsl);
    var base = rgb;
    if post.skin_flags.w > 0.5 {
        let y = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        base = vec3<f32>(y * 0.1 + 0.18);
    }
    return clamp(mix(base, shaped, mask), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn post_film_expand(rgb: vec3<f32>) -> vec3<f32> {
    let black = clamp(post.film_expand.x, -0.20, 0.30);
    let white = clamp(post.film_expand.y, 0.30, 1.20);
    let span = max(white - black, 0.000001);
    let amount = post.film_expand.w;
    if post.film_expand.z > 0.5 {
        let expanded = clamp((rgb - vec3<f32>(black)) / span, vec3<f32>(0.0), vec3<f32>(1.0));
        return mix(rgb, expanded, vec3<f32>(amount));
    }
    let y = dot(rgb, post.luma.xyz);
    let y2 = clamp((y - black) / span, 0.0, 1.0);
    let expanded = select(vec3<f32>(y2), clamp(rgb * y2 / max(y, 1e-8), vec3<f32>(0.0), vec3<f32>(1.0)), y > 1e-8);
    return mix(rgb, expanded, vec3<f32>(amount));
}

fn post_film_compression(rgb: vec3<f32>) -> vec3<f32> {
    let impact = post.film_compression.x;
    let y = dot(rgb, post.luma.xyz);
    let start = clamp(post.film_compression.y, 0.50, 1.20);
    let range = max(post.film_compression.z * 0.5, 0.01);
    let compressed = select(y, start + range * (1.0 - exp(-(y - start) / range)), y > start);
    let target_luma = mix(y, compressed, impact);
    let density = 1.0 + clamp(post.film_compression.w, 0.0, 1.0) * impact;
    let adjusted = clamp(vec3<f32>(target_luma) + (rgb - vec3<f32>(y)) * (target_luma / max(y, 1e-8)) * density,
                         vec3<f32>(0.0), vec3<f32>(1.0));
    return select(rgb, adjusted, y > 1e-8);
}

// `lookup` in post.rs: linear interpolation in table `t` (0 decode,
// 1 encode, 2 tone), sampled on [0, 1].
fn post_lookup(t: u32, x: f32) -> f32 {
    let at = clamp(x, 0.0, 1.0) * f32(POST_LUT - 1u);
    let i = min(u32(at), POST_LUT - 2u);
    let f = at - f32(i);
    let a = post_tables[t * POST_LUT + i];
    let b = post_tables[t * POST_LUT + i + 1u];
    return a + (b - a) * f;
}

// ---------------------------------------------------------- colour shaping
// Ports of Elastic Color Compressor, Derin and Viraj, matching
// `spektrafilm_core::color_shaping` expression for expression. Parameters are
// read from `post_tables[POST_PARAMS + i]` so their layout does not depend on
// the uniform's vec4 packing.

fn post_shape(i: u32) -> f32 {
    return post_tables[POST_PARAMS + i];
}

fn post_encode(x: f32) -> f32 {
    return post_lookup(1u, sqrt(max(x, 0.0)));
}

fn post_cbrt(x: f32) -> f32 {
    return sign(x) * pow(abs(x), 1.0 / 3.0);
}

fn post_oklab(rgb: vec3<f32>) -> vec3<f32> {
    let xyz = vec3<f32>(
        dot(vec3<f32>(post_shape(69u), post_shape(70u), post_shape(71u)), rgb),
        dot(vec3<f32>(post_shape(72u), post_shape(73u), post_shape(74u)), rgb),
        dot(vec3<f32>(post_shape(75u), post_shape(76u), post_shape(77u)), rgb));
    let lms = vec3<f32>(
        dot(vec3<f32>(0.8189330, 0.36186674, -0.12885971), xyz),
        dot(vec3<f32>(0.032984543, 0.92931187, 0.036145638), xyz),
        dot(vec3<f32>(0.048200302, 0.26436627, 0.6338517), xyz));
    let l3 = vec3<f32>(post_cbrt(lms.x), post_cbrt(lms.y), post_cbrt(lms.z));
    return vec3<f32>(
        dot(vec3<f32>(0.21045426, 0.7936178, -0.004072047), l3),
        dot(vec3<f32>(1.9779985, -2.4285922, 0.4505937), l3),
        dot(vec3<f32>(0.025904037, 0.78277177, -0.80867577), l3));
}

fn post_linear_from_oklab(lab: vec3<f32>) -> vec3<f32> {
    let l3 = vec3<f32>(
        dot(vec3<f32>(1.0, 0.3963378, 0.21580376), lab),
        dot(vec3<f32>(1.0, -0.10556135, -0.06385417), lab),
        dot(vec3<f32>(1.0, -0.08948418, -1.2914855), lab));
    let lms = vec3<f32>(l3.x * l3.x * l3.x, l3.y * l3.y * l3.y, l3.z * l3.z * l3.z);
    let xyz = vec3<f32>(
        dot(vec3<f32>(1.2270139, -0.5578, 0.28125614), lms),
        dot(vec3<f32>(-0.04058018, 1.1122569, -0.07167668), lms),
        dot(vec3<f32>(-0.07638128, -0.42148198, 1.5861632), lms));
    return vec3<f32>(
        dot(vec3<f32>(post_shape(78u), post_shape(79u), post_shape(80u)), xyz),
        dot(vec3<f32>(post_shape(81u), post_shape(82u), post_shape(83u)), xyz),
        dot(vec3<f32>(post_shape(84u), post_shape(85u), post_shape(86u)), xyz));
}

fn post_wrap_pi(d: f32) -> f32 {
    return d - 6.2831855 * round(d / 6.2831855);
}

fn post_k_hue(d: f32, w: f32) -> f32 {
    return exp((cos(d) - 1.0) / (w * w));
}

fn post_k_gauss(x: f32) -> f32 {
    return exp(-0.5 * x * x);
}

fn post_elastic(rgb: vec3<f32>) -> vec3<f32> {
    let s_hue_raw = clamp(post_shape(3u), 0.0, 0.99);
    let s_sat_raw = clamp(post_shape(4u), 0.0, 0.99);
    let s_luma_raw = clamp(post_shape(5u), 0.0, 0.99);
    let mix = clamp(post_shape(9u), 0.0, 1.0);
    if mix <= 0.0 || s_hue_raw + s_sat_raw + s_luma_raw <= 0.0 {
        return rgb;
    }

    let target_rgb = vec3<f32>(post_shape(0u), post_shape(1u), post_shape(2u));
    let target_linear = vec3<f32>(
        post_lookup(0u, clamp(target_rgb.r, 0.0, 1.0)),
        post_lookup(0u, clamp(target_rgb.g, 0.0, 1.0)),
        post_lookup(0u, clamp(target_rgb.b, 0.0, 1.0)));
    let target_lab = post_oklab(target_linear);
    let t_l = target_lab.x;
    let t_a = target_lab.y - t_l * post_shape(67u);
    let t_b = target_lab.z - t_l * post_shape(68u);
    let t_chroma = sqrt(t_a * t_a + t_b * t_b);
    var t_hue = 0.0;
    if t_chroma > 0.0 { t_hue = atan2(t_b, t_a); }
    let t_c = max(t_chroma, 0.005);
    let f_hue = t_chroma * t_chroma / (t_chroma * t_chroma + 0.000004);
    let t_relative = t_c / max(t_l, 0.01);

    let s_hue = s_hue_raw * f_hue * mix;
    let s_sat = s_sat_raw * mix;
    let s_luma = s_luma_raw * mix;
    let w_hue = clamp(post_shape(6u), 3.0, 120.0) * 0.017453292;
    let w_sat = max(post_shape(7u), 0.01);
    let w_luma = max(post_shape(8u), 0.001);

    let linear = vec3<f32>(
        post_lookup(0u, rgb.r), post_lookup(0u, rgb.g), post_lookup(0u, rgb.b));
    let lab = post_oklab(linear);
    let l = lab.x;
    let a = lab.y - l * post_shape(67u);
    let b = lab.z - l * post_shape(68u);
    let chroma = sqrt(a * a + b * b);
    var hue = 0.0;
    if chroma > 0.0 { hue = atan2(b, a); }

    let l_floor = max(l, 0.01);
    let ratio = chroma / l_floor;
    let u = log(max(ratio, 1e-12) / t_relative) / w_sat;
    let grey = ratio * ratio / (ratio * ratio + 1e-6);

    let d0 = post_wrap_pi(hue - t_hue);
    let hue_kernel = 1.0 - f_hue * (1.0 - post_k_hue(d0, w_hue));
    let x_luma = (l - t_l) / w_luma;
    let d_luma = -s_luma * grey * hue_kernel * post_k_gauss(u)
        * (x_luma * post_k_gauss(x_luma)) * w_luma;
    let d_hue = -s_hue * grey * post_k_gauss(u) * sin(d0) * post_k_hue(d0, w_hue);
    let hue_kernel_after = 1.0 - f_hue * (1.0 - post_k_hue(d0 + d_hue, w_hue));
    let d_u = -s_sat * hue_kernel_after * u * post_k_gauss(u);

    let new_l = max(l + d_luma, 0.0);
    let new_hue = hue + d_hue;
    let new_ratio = ratio * exp(d_u * w_sat);
    let new_chroma = max(new_ratio * max(new_l, 0.01), 0.0);
    let out_lab = vec3<f32>(
        new_l,
        new_chroma * cos(new_hue) + new_l * post_shape(67u),
        new_chroma * sin(new_hue) + new_l * post_shape(68u));
    let out_linear = post_linear_from_oklab(out_lab);
    let shaped = vec3<f32>(
        rgb.r + (post_encode(out_linear.r) - post_encode(linear.r)),
        rgb.g + (post_encode(out_linear.g) - post_encode(linear.g)),
        rgb.b + (post_encode(out_linear.b) - post_encode(linear.b)));
    return clamp(shaped, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn post_smootherstep(e0: f32, e1: f32, x: f32) -> f32 {
    if e1 - e0 < 1e-7 { return select(1.0, 0.0, x < e0); }
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

fn post_derin_falloff(distance: f32, range: f32) -> f32 {
    if range < 1e-7 { return 0.0; }
    return 1.0 - post_smootherstep(0.0, range, distance);
}

fn post_angdist(a: f32, b: f32) -> f32 {
    let d = abs(a - b) - floor(abs(a - b) / 360.0) * 360.0;
    return select(d, 360.0 - d, d > 180.0);
}

fn post_derin_luma(c: vec3<f32>) -> f32 {
    return c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
}

fn post_hue_hex(c: vec3<f32>) -> f32 {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let chroma = mx - mn;
    if chroma < 1e-7 { return 0.0; }
    var h = 4.0 + (c.r - c.g) / chroma;
    if mx == c.r { h = (c.g - c.b) / chroma; }
    else if mx == c.g { h = 2.0 + (c.b - c.r) / chroma; }
    h = h * 60.0;
    if h < 0.0 { h = h + 360.0; }
    return h;
}

fn post_rotate_achromatic(c: vec3<f32>, degrees: f32) -> vec3<f32> {
    let t = degrees * 0.017453292;
    let cs = cos(t);
    let sn = sin(t) / 1.7320508;
    let k = (1.0 - cs) * (c.r + c.g + c.b) / 3.0;
    return vec3<f32>(
        c.r * cs + sn * (c.b - c.g) + k,
        c.g * cs + sn * (c.r - c.b) + k,
        c.b * cs + sn * (c.g - c.r) + k);
}

fn post_set_hue_hex(c: vec3<f32>, hue_degrees: f32) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let chroma = mx - mn;
    if chroma < 1e-7 { return c; }
    var h = hue_degrees - floor(hue_degrees / 360.0) * 360.0;
    h = h / 60.0;
    let x = chroma * (1.0 - abs((h - floor(h / 2.0) * 2.0) - 1.0));
    let sector = i32(floor(h));
    var rgb = vec3<f32>(chroma, x, 0.0);
    if sector == 1 { rgb = vec3<f32>(x, chroma, 0.0); }
    else if sector == 2 { rgb = vec3<f32>(0.0, chroma, x); }
    else if sector == 3 { rgb = vec3<f32>(0.0, x, chroma); }
    else if sector == 4 { rgb = vec3<f32>(x, 0.0, chroma); }
    else if sector >= 5 { rgb = vec3<f32>(chroma, 0.0, x); }
    return rgb + vec3<f32>(mn);
}

fn post_scale_chroma(c: vec3<f32>, s: f32, preserve_luma: bool) -> vec3<f32> {
    let pivot = select((c.r + c.g + c.b) / 3.0, post_derin_luma(c), preserve_luma);
    return vec3<f32>(pivot + (c.r - pivot) * s,
                     pivot + (c.g - pivot) * s,
                     pivot + (c.b - pivot) * s);
}

fn post_match_luma(c: vec3<f32>, target_luma: f32) -> vec3<f32> {
    let offset = target_luma - post_derin_luma(c);
    return c + vec3<f32>(offset);
}

fn post_hue_shaper(rgb: vec3<f32>) -> vec3<f32> {
    let shifts = array<f32, 6>(post_shape(10u), post_shape(11u), post_shape(12u),
                               post_shape(13u), post_shape(14u), post_shape(15u));
    let sats = array<f32, 6>(post_shape(16u), post_shape(17u), post_shape(18u),
                             post_shape(19u), post_shape(20u), post_shape(21u));
    let densities = array<f32, 6>(post_shape(22u), post_shape(23u), post_shape(24u),
                                  post_shape(25u), post_shape(26u), post_shape(27u));
    let ranges = array<f32, 6>(post_shape(28u), post_shape(29u), post_shape(30u),
                               post_shape(31u), post_shape(32u), post_shape(33u));

    var weight_sum = 0.0;
    for (var i = 0u; i < 6u; i++) {
        weight_sum += abs(shifts[i]) + abs(sats[i]) + abs(densities[i]);
    }
    if weight_sum < 1e-6 { return rgb; }

    let hue = post_hue_hex(rgb);
    let mx = max(rgb.r, max(rgb.g, rgb.b));
    let mn = min(rgb.r, min(rgb.g, rgb.b));
    let chroma = mx - mn;

    var w = array<f32, 6>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var sum = 0.0;
    for (var i = 0u; i < 6u; i++) {
        w[i] = post_derin_falloff(post_angdist(hue, 60.0 * f32(i)), ranges[i]);
        sum += w[i];
    }
    let normalise = select(1.0, 1.0 / sum, sum > 1.0);

    var d_hue = 0.0;
    var d_sat = 0.0;
    var d_density = 0.0;
    for (var i = 0u; i < 6u; i++) {
        let weight = w[i] * normalise;
        d_hue += weight * shifts[i];
        d_sat += weight * sats[i];
        d_density += weight * densities[i];
    }

    let tone = post_derin_luma(rgb);
    let deep = clamp(post_shape(35u), 0.0, 1.0);
    let deep_mask = 1.0 - post_smootherstep(
        1.20 + (0.32 - 1.20) * deep, 1.60 + (0.72 - 1.60) * deep, tone);
    let protect = post_shape(36u);
    var neutral_mask = 1.0;
    if protect >= 1e-7 { neutral_mask = post_smootherstep(0.0, protect, chroma); }

    let y0 = post_derin_luma(rgb);
    let preserve_luma = post_shape(37u) > 0.5;
    let channel_model = post_shape(34u) > 0.5;
    var shaped = rgb;

    if abs(d_hue) > 1e-6 {
        shaped = select(post_rotate_achromatic(shaped, d_hue),
                        post_set_hue_hex(shaped, hue + d_hue), channel_model);
        if preserve_luma { shaped = post_match_luma(shaped, y0); }
    }

    let saturation = 1.0 + d_sat * deep_mask;
    if abs(saturation - 1.0) > 1e-6 {
        shaped = post_scale_chroma(shaped, max(saturation, 0.0), preserve_luma);
    }

    let amount = d_density * deep_mask * neutral_mask;
    if abs(amount) > 1e-6 {
        let omx = max(shaped.r, max(shaped.g, shaped.b));
        let k = max(1.0 + amount * 0.50, 0.0);
        shaped = vec3<f32>(omx - (omx - shaped.r) * k,
                           omx - (omx - shaped.g) * k,
                           omx - (omx - shaped.b) * k);
        shaped = shaped + vec3<f32>(-amount * 0.07);
    }

    let mix = clamp(post_shape(38u), 0.0, 1.0);
    return clamp(rgb + (shaped - rgb) * vec3<f32>(mix), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn post_smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / max(e1 - e0, 1e-6), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn post_axis_position(v: f32, mid: f32) -> f32 {
    if v < mid { return 0.5 * v / max(mid, 1e-6); }
    return 0.5 + 0.5 * (v - mid) / max(1.0 - mid, 1e-6);
}

fn post_zone_weights(pos: f32, lo_a: f32, lo_b: f32, hi_a: f32, hi_b: f32) -> vec3<f32> {
    var w_lo = 1.0 - post_smoothstep(lo_a, lo_b, pos);
    var w_hi = post_smoothstep(hi_a, hi_b, pos);
    let scale = max(w_lo + w_hi, 1.0);
    w_lo /= scale;
    w_hi /= scale;
    return vec3<f32>(w_lo, max(1.0 - w_lo - w_hi, 0.0), w_hi);
}

fn post_tone_guard(pos: f32, black_guard: f32, black_pivot: f32, spec_guard: f32, spec_pivot: f32) -> f32 {
    let black = 1.0 - black_guard * (1.0 - post_smoothstep(0.0, max(black_pivot, 1e-4), pos));
    return black * (1.0 - spec_guard * post_smoothstep(spec_pivot, 1.0, pos));
}

fn post_split_tone(rgb: vec3<f32>) -> vec3<f32> {
    let shadow = vec3<f32>(post_shape(39u), post_shape(40u), post_shape(41u));
    let mid_off = vec3<f32>(post_shape(42u), post_shape(43u), post_shape(44u));
    let high = vec3<f32>(post_shape(45u), post_shape(46u), post_shape(47u));
    let master = clamp(post_shape(54u), 0.0, 2.0);
    if master <= 0.0
        || (all(shadow == vec3<f32>(0.0))
            && all(mid_off == vec3<f32>(0.0))
            && all(high == vec3<f32>(0.0))) {
        return rgb;
    }
    let blend = clamp(post_shape(64u), 0.0, 1.0);
    let mid = post_shape(66u);

    let pivot = clamp(post_shape(52u), 0.15, 0.85);
    let centre_lo = pivot * clamp(post_shape(48u), 0.0, 1.0);
    let centre_hi = 1.0 - (1.0 - pivot) * clamp(post_shape(49u), 0.0, 1.0);
    let knee_lo = 0.30 * exp2(-1.5 * clamp(post_shape(50u), -1.0, 1.0));
    let knee_hi = 0.30 * exp2(-1.5 * clamp(post_shape(51u), -1.0, 1.0));

    var lo_b = centre_lo + knee_lo;
    var hi_a = centre_hi - knee_hi;
    if post_shape(53u) > 0.5 {
        lo_b = min(lo_b, pivot);
        hi_a = max(hi_a, pivot);
    }
    let lo_a = min(centre_lo - knee_lo, lo_b - 0.005);
    let hi_b = max(centre_hi + knee_hi, hi_a + 0.005);

    let linear = vec3<f32>(
        post_lookup(0u, rgb.r), post_lookup(0u, rgb.g), post_lookup(0u, rgb.b));
    let lab = post_oklab(linear);
    let l0 = lab.x;
    let a0 = lab.y;
    let b0 = lab.z;
    let chroma0 = sqrt(a0 * a0 + b0 * b0);

    let pos_l = post_axis_position(post_encode(pow(max(l0, 0.0), 3.0)), mid);
    var pos = vec3<f32>(pos_l);
    if post_shape(65u) <= 0.5 {
        pos = vec3<f32>(post_axis_position(rgb.r, mid),
                        post_axis_position(rgb.g, mid),
                        post_axis_position(rgb.b, mid));
    }

    var guard = post_tone_guard(pos_l, clamp(post_shape(55u), 0.0, 1.0),
                                clamp(post_shape(56u), 0.0, 0.35),
                                clamp(post_shape(57u), 0.0, 1.0),
                                clamp(post_shape(58u), 0.6, 1.0));
    guard *= 1.0 - clamp(post_shape(62u), 0.0, 1.0) * post_smoothstep(0.09, 0.24, chroma0);
    if post_shape(59u) > 0.0 && chroma0 > 1e-5 {
        var hue = atan2(b0, a0) * 57.2957795;
        if hue < 0.0 { hue += 360.0; }
        var dh = abs(hue - clamp(post_shape(60u), 20.0, 90.0));
        if dh > 180.0 { dh = 360.0 - dh; }
        let width = max(clamp(post_shape(61u), 5.0, 60.0), 1e-2);
        let weight = exp(-(dh * dh) / (width * width));
        let chroma_window = post_smoothstep(0.012, 0.045, chroma0)
            * (1.0 - post_smoothstep(0.10, 0.20, chroma0));
        guard *= 1.0 - clamp(post_shape(59u), 0.0, 1.0) * weight * chroma_window;
    }

    let amount = master * 0.10 * guard;
    let zr = post_zone_weights(pos.r, lo_a, lo_b, hi_a, hi_b);
    let zg = post_zone_weights(pos.g, lo_a, lo_b, hi_a, hi_b);
    let zb = post_zone_weights(pos.b, lo_a, lo_b, hi_a, hi_b);
    let split = vec3<f32>(
        rgb.r + (shadow.r * zr.x + mid_off.r * zr.y + high.r * zr.z) * amount,
        rgb.g + (shadow.g * zg.x + mid_off.g * zg.y + high.g * zg.z) * amount,
        rgb.b + (shadow.b * zb.x + mid_off.b * zb.y + high.b * zb.z) * amount);
    var out_linear = vec3<f32>(
        post_lookup(0u, split.r), post_lookup(0u, split.g), post_lookup(0u, split.b));

    let density_lock = post_shape(63u);
    if density_lock > 0.0 {
        var out_lab = post_oklab(out_linear);
        out_lab.x += (l0 - out_lab.x) * clamp(density_lock, 0.0, 1.0);
        out_linear = post_linear_from_oklab(out_lab);
    }

    let floor_value = min(min(linear.r, linear.g), min(linear.b, 0.0)) - 1e-5;
    if min(min(out_linear.r, out_linear.g), out_linear.b) < floor_value {
        let lab_out = post_oklab(out_linear);
        let neutral = post_linear_from_oklab(vec3<f32>(lab_out.x, 0.0, 0.0));
        if min(min(neutral.r, neutral.g), neutral.b) >= floor_value {
            var lo = 0.0;
            var hi = 1.0;
            for (var i = 0u; i < 5u; i++) {
                let m = 0.5 * (lo + hi);
                let trial = post_linear_from_oklab(vec3<f32>(lab_out.x, lab_out.y * m, lab_out.z * m));
                if min(min(trial.r, trial.g), trial.b) < floor_value { hi = m; } else { lo = m; }
            }
            out_linear = post_linear_from_oklab(vec3<f32>(lab_out.x, lab_out.y * lo, lab_out.z * lo));
        }
    }

    let shaped = vec3<f32>(post_encode(out_linear.r), post_encode(out_linear.g), post_encode(out_linear.b));
    return clamp(rgb + (shaped - rgb) * vec3<f32>(blend), vec3<f32>(0.0), vec3<f32>(1.0));
}

// A scan pixel, NaN-free and clipped to [0, 1], adjusted; in the scan's
// encoding, clipped too.
fn post_rgb(rgb: vec3<f32>) -> vec3<f32> {
    if post.on == 0u {
        return rgb;
    }
    var c = rgb;
    if post.encoded == 1u {
        c = vec3<f32>(post_lookup(0u, c.r), post_lookup(0u, c.g), post_lookup(0u, c.b));
    }
    let y = post.luma.r * c.r + post.luma.g * c.g + post.luma.b * c.b;
    let y2 = post_lookup(2u, sqrt(max(y, 0.0)));
    if y <= 1e-9 {
        c = vec3<f32>(y2);
    } else {
        c = c * (y2 / y);
        // Above white, give up saturation rather than luminance or hue.
        let top = max(c.r, max(c.g, c.b));
        if top > 1.0 {
            let k = (1.0 - y2) / (top - y2);
            c = y2 + (c - y2) * k;
        }
    }
    var f = 1.0 + post.saturation;
    if f > 1.0 {
        // Stop at the gamut boundary, keeping the hue.
        for (var i = 0u; i < 3u; i++) {
            let d = c[i] - y2;
            if d > 0.0 {
                f = min(f, (1.0 - y2) / d);
            } else if d < 0.0 {
                f = min(f, y2 / -d);
            }
        }
    }
    c = clamp(y2 + (c - y2) * f, vec3<f32>(0.0), vec3<f32>(1.0));
    // Hue selection is perceptual/display-referred, matching the visible
    // image and picker. Keep tone work linear; encode only around this stage.
    if post.film_expand.w > 0.0 || post.film_compression.x > 0.0
        || post.skin.x != 0.0 || post.skin.y != 0.0 || post.skin.z != 0.0 || post.skin_flags.w > 0.5
        || post_shape(87u) > 0.5 {
        var display = vec3<f32>(post_lookup(1u, sqrt(max(c.r, 0.0))),
                                post_lookup(1u, sqrt(max(c.g, 0.0))),
                                post_lookup(1u, sqrt(max(c.b, 0.0))));
        if post.film_expand.w > 0.0 { display = post_film_expand(display); }
        if post.film_compression.x > 0.0 { display = post_film_compression(display); }
        if post.skin.x != 0.0 || post.skin.y != 0.0 || post.skin.z != 0.0 || post.skin_flags.w > 0.5 {
            display = post_skin_shaper(display);
        }
        if post_shape(87u) > 0.5 {
            display = post_elastic(display);
            display = post_hue_shaper(display);
            display = post_split_tone(display);
        }
        c = vec3<f32>(post_lookup(0u, display.r), post_lookup(0u, display.g), post_lookup(0u, display.b));
    }
    if post.encoded == 1u {
        c = vec3<f32>(post_lookup(1u, sqrt(c.r)), post_lookup(1u, sqrt(c.g)), post_lookup(1u, sqrt(c.b)));
    }
    return c;
}
