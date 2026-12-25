import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// Kept in step with `scene.rs`'s `SceneUniform`. Everything is in pixels of the picture, y down.
struct Scene {
    // Two per layer, back to front (sky, light, valley, hand, ledge, tree), from the picture to the layer:
    // the matrix's columns, then its translation (xy).
    from_picture: array<vec4<f32>, 12>,
    // Each flow's two offsets (first copy xy, second copy zw).
    clouds: vec4<f32>,
    water: vec4<f32>,
    falls: vec4<f32>,
    // The second copy's weight: clouds, water, waterfall.
    weights: vec4<f32>,
    // Its top (xy), scale, light.
    bolt: vec4<f32>,
    // Each ray's light, the last in rays_b.x.
    rays_a: vec4<f32>,
    rays_b: vec4<f32>,
}

@group(1) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(1) var sky: texture_2d<f32>;
@group(1) @binding(2) var valley: texture_2d<f32>;
@group(1) @binding(3) var hand: texture_2d<f32>;
@group(1) @binding(4) var ledge: texture_2d<f32>;
@group(1) @binding(5) var tree: texture_2d<f32>;
@group(1) @binding(6) var water: texture_2d<f32>;
@group(1) @binding(7) var water_mask: texture_2d<f32>;
@group(1) @binding(8) var falls: texture_2d<f32>;
@group(1) @binding(9) var falls_mask: texture_2d<f32>;
@group(1) @binding(10) var bolt: texture_2d<f32>;
@group(1) @binding(11) var smooth_sampler: sampler;

const SIZE = vec2<f32>(1730.0, 909.0);
const BACK = vec3<f32>(0.043, 0.039, 0.063);
const WATER_AT = vec2<f32>(610.0, 320.0);
const FALLS_AT = vec2<f32>(680.0, 446.0);
const RAYS_FROM = vec2<f32>(1080.0, 40.0);
const RAYS_BOTTOM = 470.0;

fn on_layer(i: u32, p: vec2<f32>) -> vec2<f32> {
    let m = scene.from_picture[2u * i];
    return m.xy * p.x + m.zw * p.y + scene.from_picture[2u * i + 1u].xy;
}

// `picture`'s pixel at `p`, nothing outside it.
fn pixel(picture: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> {
    let uv = p / vec2<f32>(textureDimensions(picture));
    let c = textureSampleLevel(picture, smooth_sampler, uv, 0.0);
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
        return vec4(0.0);
    }
    return c;
}

fn over(below: vec3<f32>, above: vec4<f32>) -> vec3<f32> {
    return mix(below, above.rgb, above.a);
}

// The picture moves under a fixed mask, so the banks never move.
fn flowing(picture: texture_2d<f32>, mask: texture_2d<f32>, p: vec2<f32>, shifts: vec4<f32>, weight: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let a = textureSampleLevel(picture, smooth_sampler, (p - shifts.xy) / size, 0.0).rgb;
    let b = textureSampleLevel(picture, smooth_sampler, (p - shifts.zw) / size, 0.0).rgb;
    return vec4(mix(a, b, weight), pixel(mask, p).a);
}

fn lightning(below: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    let light = scene.bolt.w;
    if light <= 0.0 {
        return below;
    }
    let far = saturate((distance(p, scene.bolt.xy + vec2(60.0, 20.0)) - 10.0) / 410.0);
    let glow = vec4(mix(vec3(0.839, 0.745, 1.0), vec3(0.627, 0.549, 0.902), far), 0.55 * (1.0 - far) * light);
    let lit = over(below, glow);
    let scale = vec2(scene.bolt.z, abs(scene.bolt.z));
    let on_bolt = (p - scene.bolt.xy - vec2(70.0, 0.0)) / scale + vec2(70.0, 0.0);
    let c = pixel(bolt, on_bolt);
    return over(lit, vec4(c.rgb, c.a * light));
}

fn ray(below: vec3<f32>, p: vec2<f32>, spread: f32, half_width: f32, light: f32) -> vec3<f32> {
    let down = (p.y - RAYS_FROM.y) / (RAYS_BOTTOM - RAYS_FROM.y);
    if down < 0.0 || down > 1.0 {
        return below;
    }
    let middle = RAYS_FROM.x + spread * mix(0.25, 1.0, down);
    let inside = 1.0 - smoothstep(-3.0, 3.0, abs(p.x - middle) - mix(12.0, half_width, down));
    let fade = saturate((down - 0.2) / 0.8);
    let colour = mix(vec3(1.0, 0.886, 0.627), vec3(1.0, 0.839, 0.549), fade);
    return over(below, vec4(colour, 0.42 * (1.0 - fade) * light * inside));
}

fn all_rays(below: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    var c = ray(below, p, -250.0, 60.0, scene.rays_a.x);
    c = ray(c, p, -150.0, 95.0, scene.rays_a.y);
    c = ray(c, p, -50.0, 70.0, scene.rays_a.z);
    c = ray(c, p, 60.0, 110.0, scene.rays_a.w);
    return ray(c, p, 150.0, 60.0, scene.rays_b.x);
}

// Dark sides and foot, for the texts over them.
fn vignette(below: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let dark = vec3(0.031, 0.027, 0.047);
    let foot = over(below, vec4(dark, 0.6 * saturate((uv.y - 0.84) / 0.16)));
    let sides = 0.5 * saturate(1.0 - uv.x / 0.32) + 0.4 * saturate((uv.x - 0.72) / 0.28);
    return over(foot, vec4(dark, sides));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// The layers are read and mixed as stored (sRGB), as the mock-up was, and made linear at the end only.
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let scale = max(in.size.x / SIZE.x, in.size.y / SIZE.y);
    let p = (in.uv - 0.5) * in.size / scale + SIZE / 2.0;

    let on_sky = on_layer(0u, p);
    var c = over(BACK, pixel(sky, on_sky - scene.clouds.xy));
    let second = pixel(sky, on_sky - scene.clouds.zw);
    c = over(c, vec4(second.rgb, second.a * scene.weights.x));

    let on_light = on_layer(1u, p);
    c = all_rays(lightning(c, on_light), on_light);

    let on_valley = on_layer(2u, p);
    c = over(c, pixel(valley, on_valley));
    c = over(c, flowing(water, water_mask, on_valley - WATER_AT, scene.water, scene.weights.y));
    c = over(c, flowing(falls, falls_mask, on_valley - FALLS_AT, scene.falls, scene.weights.z));

    c = over(c, pixel(hand, on_layer(3u, p)));
    c = over(c, pixel(ledge, on_layer(4u, p)));
    c = over(c, pixel(tree, on_layer(5u, p)));
    return vec4(to_linear(vignette(c, in.uv)), 1.0);
}
