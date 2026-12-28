// A lit 3D object's fragment (rev/camera.md "Object face shading"): its texture times one grey, from its face's normal
// against a sun fixed in the world, then its depth. `object_light::brightness` is the same rule, tested.
import bevy_pbr::render::{
    forward_io::{FragmentOutput, VertexOutput},
    mesh_functions::get_tag,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
};

// x: the shade of a face turned from the sun, y: what facing it adds, z: the depth (cells) past which it darkens.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> light: vec4<f32>;

// Towards +x, up and the game's +z, which is -z here (`game_frame.rs`).
const TO_SUN: vec3<f32> = vec3<f32>(0.57735027, 0.57735027, -0.57735027);
const FULL_SHADE: f32 = 32.0;
// The original multiplies the colours as shown, not as light.
const DISPLAY_GAMMA: f32 = 2.2;
// `object_light::FLAT` and its grey [exe]; the original may also use white, what picks it is not known.
const FLAT: u32 = 1u;
const FLAT_GREY: f32 = 200.0 / 255.0;
// Ours: how much of the grey covers the model, whose own colours show through; the original covers it whole.
const FLAT_COVER: f32 = 0.35;

fn brightness(normal: vec3<f32>, depth: f32) -> f32 {
    let lit = light.x + light.y * max(dot(normal, TO_SUN), 0.0);
    let shade = max(lit - max(depth - light.z, 0.0), 1.0);
    return select(shade * 8.0 / 255.0, 1.0, shade >= FULL_SHADE);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let colour = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let to_eye = view.world_position - in.world_position.xyz;
    // The face's own normal, not the mesh's, which may be smoothed; on the side that is seen.
    let across = cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz));
    let normal = normalize(across) * select(-1.0, 1.0, dot(across, to_eye) >= 0.0);
    let depth = -(view.view_from_world * vec4<f32>(in.world_position.xyz, 1.0)).z;
    var shown = colour.rgb * pow(brightness(normal, depth), DISPLAY_GAMMA);
    if (get_tag(in.instance_index) == FLAT) {
        let own = pow(shown, vec3<f32>(1.0 / DISPLAY_GAMMA));
        shown = pow(mix(own, vec3<f32>(FLAT_GREY), FLAT_COVER), vec3<f32>(DISPLAY_GAMMA));
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(shown, colour.a));
    return out;
}
