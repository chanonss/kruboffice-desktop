// The glass: shrink the content, blur it across and down, and show it in a surface.
// Every struct is made of whole vec4s, so it has the same layout in WebGL2.

struct Step {
    // One pixel of the input across and down (0 in the direction not blurred), the blur's reach
    // in pixels.
    step: vec4<f32>,
};

struct Place {
    // The surface in the window's pixels: left, top, right, bottom.
    rect: vec4<f32>,
    // The tint and its opacity.
    tint: vec4<f32>,
    // The window's size in pixels, the corner radius, the saturation.
    more: vec4<f32>,
    // 1 when the window expects linear colours.
    linear: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u_step: Step;
@group(0) @binding(0) var<uniform> u_place: Place;
@group(1) @binding(0) var t_input: texture_2d<f32>;
@group(1) @binding(1) var s_input: sampler;

struct Whole {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn whole(@builtin(vertex_index) i: u32) -> Whole {
    // One triangle over the whole picture.
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: Whole;
    out.position = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

@fragment
fn shrink(in: Whole) -> @location(0) vec4<f32> {
    // Four taps between pixels take in all sixteen.
    let d = u_step.step.xy;
    var c = textureSampleLevel(t_input, s_input, in.uv + vec2<f32>(-d.x, -d.y), 0.0).rgb;
    c += textureSampleLevel(t_input, s_input, in.uv + vec2<f32>(d.x, -d.y), 0.0).rgb;
    c += textureSampleLevel(t_input, s_input, in.uv + vec2<f32>(-d.x, d.y), 0.0).rgb;
    c += textureSampleLevel(t_input, s_input, in.uv + vec2<f32>(d.x, d.y), 0.0).rgb;
    return vec4<f32>(c * 0.25, 1.0);
}

@fragment
fn blur(in: Whole) -> @location(0) vec4<f32> {
    let sigma = max(u_step.step.z, 0.01);
    let k = -0.5 / (sigma * sigma);
    var sum = textureSampleLevel(t_input, s_input, in.uv, 0.0).rgb;
    var weight = 1.0;
    // Two pixels a tap, between them, out to three times the reach.
    for (var i = 0; i < 10; i++) {
        let a = f32(i * 2 + 1);
        let b = a + 1.0;
        let wa = exp(k * a * a);
        let wb = exp(k * b * b);
        let w = wa + wb;
        if (w < 0.0001) {
            break;
        }
        let d = u_step.step.xy * ((a * wa + b * wb) / w);
        sum += (textureSampleLevel(t_input, s_input, in.uv + d, 0.0).rgb + textureSampleLevel(t_input, s_input, in.uv - d, 0.0).rgb) * w;
        weight += 2.0 * w;
    }
    return vec4<f32>(sum / weight, 1.0);
}

@vertex
fn place(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // Two triangles over the surface and a pixel around it.
    let right = i == 1u || i == 2u || i == 4u;
    let low = i == 2u || i == 4u || i == 5u;
    let r = u_place.rect;
    let x = select(r.x - 1.0, r.z + 1.0, right);
    let y = select(r.y - 1.0, r.w + 1.0, low);
    return vec4<f32>(2.0 * x / u_place.more.x - 1.0, 1.0 - 2.0 * y / u_place.more.y, 0.0, 1.0);
}

fn linear_from_gamma(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c < vec3<f32>(0.04045));
}

@fragment
fn glass(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let r = u_place.rect;
    let radius = u_place.more.z;
    let half = (r.zw - r.xy) * 0.5;
    let q = abs(at.xy - (r.xy + r.zw) * 0.5) - half + vec2<f32>(radius);
    let away = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let cover = clamp(0.5 - away, 0.0, 1.0);

    var c = textureSampleLevel(t_input, s_input, at.xy / u_place.more.xy, 0.0).rgb;
    let grey = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = clamp(vec3<f32>(grey) + (c - vec3<f32>(grey)) * u_place.more.w, vec3<f32>(0.0), vec3<f32>(1.0));
    c = mix(c, u_place.tint.rgb, u_place.tint.a);
    // A trace of noise, so the soft shades show no steps.
    let noise = fract(52.9829189 * fract(0.06711056 * at.x + 0.00583715 * at.y)) - 0.5;
    c = clamp(c + vec3<f32>(noise / 255.0), vec3<f32>(0.0), vec3<f32>(1.0));
    if (u_place.linear.x > 0.5) {
        c = linear_from_gamma(c);
    }
    return vec4<f32>(c * cover, cover);
}
