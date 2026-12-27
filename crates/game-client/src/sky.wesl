// The sky (rev/terrain.md "Sky (D3D)"): a backdrop fixed on screen, then two cloud layers on a flat plane seen in
// perspective. Everything is reckoned in the original's 640 x 480 pixels around the view's centre, and its colours are
// mixed as shown, not as light.
import bevy_pbr::render::mesh_view_bindings::view;

// The clouds' turn (cos, sin) and slide (texture repeats).
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> motion: vec4<f32>;
// x: the row the sky ends on, y: how much of the sky is left on the way to space, z: brightness, w: 1 for a single
// opaque layer in place of the three pictures.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> look: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> space: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var backdrop_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var backdrop_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var near_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var far_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var cloud_samp: sampler;

const LINES: f32 = 480.0;
const FULL_Y: f32 = 180.0;
// Just short of the plane's own horizon (35.10), which the original's rows never reach but a wide window's corners do.
const LAST_ROW: f32 = 34.0;

struct Pixel {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> Pixel {
    return Pixel(vec4<f32>(position.xy, 0.0, 1.0));
}

fn cloud_uv(x: f32, y: f32, scale: f32) -> vec2<f32> {
    let d = 0.27745 / (35.10 - min(y * scale / 8.0, LAST_ROW));
    let at = vec2<f32>((40.0 - x / 8.0) * d, 0.042 - 71.43 * d);
    return vec2<f32>(
        at.x * motion.x + at.y * motion.y,
        at.y * motion.x - at.x * motion.y,
    ) + motion.zw;
}

@fragment
fn fragment(in: Pixel) -> @location(0) vec4<f32> {
    let straight_ahead = view.clip_from_view * vec4<f32>(0.0, 0.0, -1.0, 0.0);
    let centre = view.viewport.xy
        + (straight_ahead.xy / straight_ahead.w * vec2<f32>(0.5, -0.5) + 0.5) * view.viewport.zw;
    let from_centre = (in.position.xy - centre) * LINES / view.viewport.w;
    let x = 320.0 + from_centre.x;
    let y = max(LINES / 2.0 + from_centre.y, 0.0) / look.x * FULL_Y;

    let near = textureSample(near_tex, cloud_samp, cloud_uv(x, y, 1.0));
    let far = textureSample(far_tex, cloud_samp, cloud_uv(x, y, 0.75));
    let across = (in.position.x - view.viewport.x) / view.viewport.z;
    let backdrop = textureSample(backdrop_tex, backdrop_samp, vec2<f32>(across, min(y / FULL_Y, 1.0))).rgb;
    let thins = clamp((255.0 - 160.0 * y / FULL_Y) / 255.0, 0.0, 1.0);
    var colour = mix(mix(backdrop, near.rgb, near.a * thins), far.rgb, far.a * thins);
    if (look.w > 0.5) {
        colour = near.rgb * (1.0 - 64.0 / 255.0 * min(y / FULL_Y, 1.0));
    }
    let shown = mix(space.rgb, colour * look.z, look.y);
    return vec4<f32>(pow(shown, vec3<f32>(2.2)), 1.0);
}
