// Everything the wind touches: swaying plants, rippling water, clouds and their
// shadows, sea mist, smoke, and the old map and sandstorm beyond the edge of the world.

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

// As in air.rs.
struct Air {
    // Where each cloud starts (xyz) and how big it is (w).
    clouds: array<vec4<f32>, 6>,
    // Waves: how high (x), how tight along x and z (yz), how fast (w).
    waves: array<vec4<f32>, 3>,
    // The center (xy) and radius (z) of the world.
    world: vec4<f32>,
    // Toward the sun.
    sun: vec4<f32>,
    // Of clouds: how fast (x), how far (y) and from where (z).
    drift: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var old_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var old_map_sampler: sampler;

// Each kind of material compiles its own variant of this, under one of the names
// in air.rs: PAINT, WATER, CLOUD, MIST, STORM, OLD_MAP or SMOKE.

// How far the wind pushes a point; `w` is how freely it moves.
fn sway(p: vec3<f32>, w: f32) -> vec3<f32> {
    let t = globals.time;
    let gust = 0.55 + 0.45 * sin(t * 0.6 - p.x * 0.12 - p.z * 0.05);
    let s = 0.55 * gust
        + 0.32 * sin(t * 2.1 - p.x * 0.9 + p.z * 0.6)
        + 0.13 * sin(t * 4.3 + p.x * 3.1 + p.z * 2.7);
    return vec3(1.0, -0.15 * abs(s), 0.35) * s * w;
}

// How the water heaves (y), and its slope along x and z.
fn swell(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < 3u; i++) {
        let w = air.waves[i];
        let a = dot(w.yz, p.xz) + w.w * globals.time;
        sum += w.x * vec3(w.y * cos(a), sin(a), w.z * cos(a));
    }
    return sum;
}

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v_in.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    @if(PAINT && VERTEX_COLORS) {
        p = vec4(p.xyz + sway(p.xyz, 1.0 - v.color.a), p.w);
    }
    var heave = vec3(0.0);
    @if(WATER && VERTEX_UVS_A) {
        heave = swell(p.xyz) * v.uv.y;
        p.y += heave.y;
    }
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    @if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    @if(VERTEX_NORMALS && !PREPASS_PIPELINE) {
        let n = mesh_functions::mesh_normal_local_to_world(v.normal, v_in.instance_index);
        out.world_normal = normalize(n - vec3(heave.x, 0.0, heave.z));
    }
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v_in.instance_index;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var q = p;
    var sum = 0.0;
    var total = 0.0;
    var a = 0.5;
    for (var i = 0; i < octaves; i++) {
        sum += a * noise(q);
        total += a;
        q = vec2(0.8 * q.x + 0.6 * q.y, 0.8 * q.y - 0.6 * q.x) * 2.1 + 17.0;
        a *= 0.5;
    }
    return sum / total;
}

// Roiling dust, 0..1, blown along by the wind.
fn dust(p: vec2<f32>) -> f32 {
    let t = globals.time;
    let q = p * 0.035 - vec2(0.11, 0.04) * t;
    let warp = vec2(fbm(q + 3.0, 2), fbm(q + vec2(9.0, -t * 0.03), 2));
    return fbm(q + 1.6 * warp, 4);
}

// Distance inside the edge of the world; below 0 beyond it.
fn calm_inside(p: vec2<f32>) -> f32 {
    return air.world.z - distance(p, air.world.xy);
}

// The same, with the dust or fog billowing.
fn inside(p: vec2<f32>) -> f32 {
    return calm_inside(p) - 14.0 * (1.0 - 0.45 * at_sea(p)) * fbm(p * 0.045 - vec2(0.05, 0.02) * globals.time, 3);
}

// 1 over the sea, which lies west of the country and north of Egypt.
fn at_sea(p: vec2<f32>) -> f32 {
    let coast = -33.0 + 16.0 * (1.0 - smoothstep(-92.0, -70.0, p.y));
    return (1.0 - smoothstep(-14.0, 14.0, p.x - coast)) * (1.0 - smoothstep(6.0, 40.0, p.y));
}

// How far the country has turned into the old map: 0 not at all, 1 wholly.
fn edge(p: vec2<f32>) -> f32 {
    // The sea takes its time.
    let reach = mix(24.0, 36.0, at_sea(p));
    if calm_inside(p) > reach + 14.0 {
        return 0.0;
    }
    return 1.0 - smoothstep(0.0, reach, inside(p));
}

// The color of the haze where there is this much dust: a sandstorm on land, fog
// at sea.
fn haze(p: vec2<f32>, dust: f32) -> vec3<f32> {
    let thick = smoothstep(0.25, 0.75, dust);
    let sand = mix(vec3(0.74, 0.46, 0.20), vec3(1.55, 1.14, 0.66), thick);
    let fog = mix(vec3(1.02, 1.22, 1.42), vec3(1.50, 1.60, 1.70), thick);
    return mix(sand, fog, at_sea(p));
}

// The same path as in air.rs.
fn cloud_at(i: u32) -> vec4<f32> {
    let c = air.clouds[i];
    let x = fract((c.x + globals.time * air.drift.x) / air.drift.y) * air.drift.y + air.drift.z;
    return vec4(x, c.yzw);
}

fn cloud_shadow(p: vec3<f32>) -> f32 {
    var s = 0.0;
    let ragged = 0.5 * (noise(p.xz * 0.35) - 0.5);
    for (var i = 0u; i < 6u; i++) {
        let c = cloud_at(i);
        let drop = (c.y - p.y) / air.sun.y;
        let d = (p.xz - c.xz + air.sun.xz * drop) / vec2(1.5, 1.0) / c.w;
        s += 1.0 - smoothstep(0.2, 1.1, length(d) + ragged);
    }
    return min(s, 1.0);
}

// Where a point lies on the old map. Within the world the two agree on the Dead
// Sea, Galilee and the coast. Beyond it the old map draws closer, so that more
// of it can be seen.
fn on_old_map(p: vec2<f32>) -> vec2<f32> {
    let out = p - air.world.xy;
    let r = max(length(out), 1.0);
    let q = air.world.xy + out / r * (r + 1.6 * max(r - air.world.z, 0.0));
    return ((q - vec2(4.0, -12.5)) * 4.425 + vec2(2069.0, 2176.0)) / 4096.0;
}

// What lies beyond the country: the old map, and further out ever thicker haze.
fn beyond(p: vec2<f32>) -> vec3<f32> {
    let s = inside(p);
    let gone = 1.0 - smoothstep(-58.0, 0.0, s);
    var veil = 0.10 + 0.32 * at_sea(p) + gone;
    veil += 0.8 * (0.3 + gone) * (fbm(p * 0.028 - vec2(0.09, 0.03) * globals.time + 40.0, 4) - 0.5);
    veil = clamp(veil, 0.05, 1.0);
    let uv = on_old_map(p);
    let print = textureSampleLevel(old_map, old_map_sampler, uv, 0.0).rgb * vec3(1.30, 1.18, 0.95);
    let ink = mix(print, vec3(1.12, 0.98, 0.74), 0.22);
    return mix(ink, haze(p, dust(p)), veil);
}

fn ripples(p: vec2<f32>) -> f32 {
    let t = globals.time;
    return 0.6 * noise(p * vec2(1.2, 0.8) + vec2(0.9, 0.2) * t)
        + 0.4 * noise(p * vec2(1.9, 2.6) - vec2(0.5, 0.8) * t + 20.0)
        + 0.2 * noise(p * 5.0 + vec2(1.4, -0.9) * t);
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    let t = globals.time;
    let far = distance(view.world_position.xyz, p);

    // What can hardly be seen is dropped before the costly parts.
    @if(STORM || OLD_MAP)
    if calm_inside(p.xz) > 0.0 {
        discard;
    }
    @if(MIST)
    if in.uv.x < 0.5 || in.uv.x > 45.0 {
        discard;
    }

    var pbr = pbr_input_from_standard_material(in, is_front);
    @if(PAINT || WATER) {
        pbr.material.base_color = alpha_discard(
            pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    }
    var color = pbr.material.base_color;

    @if(PAINT || WATER)
    let e = edge(p.xz);
    // Where only the old map shows, there is nothing to light.
    @if(PAINT || WATER)
    if e < 1.0 {
        let shade = 1.0 - 0.34 * cloud_shadow(p);
        pbr.material.base_color = vec4(color.rgb * shade, color.a);

        @if(PAINT) {
            color = apply_pbr_lighting(pbr);
            // Let some light wrap around to the far side, where it would otherwise
            // end in a hard line.
            let facing = dot(pbr.N, normalize(air.sun.xyz));
            let wrap = smoothstep(-0.9, 0.1, facing) * (1.0 - smoothstep(0.1, 0.5, facing));
            color = vec4(color.rgb + pbr.material.base_color.rgb * 0.5 * wrap, color.a);
        }

        @if(WATER) {
            // Ripples bend the surface, less so far away where they would shimmer.
            let h = ripples(p.xz);
            let slope = vec2(ripples(p.xz + vec2(0.06, 0.0)) - h, ripples(p.xz + vec2(0.0, 0.06)) - h) / 0.06;
            let n = pbr.N - vec3(slope.x, 0.0, slope.y) * 0.16 / (1.0 + far * 0.012);
            pbr.N = normalize(n);
            var foam = 0.0;
            // uv.x is the distance to the shore; lakes, far from any, lie calm.
            @if(VERTEX_UVS_A)
            let d = in.uv.x;
            @if(VERTEX_UVS_A)
            if d < 14.0 {
                // Breakers roll in.
                let ragged = 2.6 * noise(p.xz * 0.7) + 0.8 * noise(p.xz * 2.3 + t * 0.3);
                let roll = 0.5 + 0.5 * sin(d * 2.6 + t * 1.1 + ragged);
                foam = smoothstep(0.80, 0.97, roll) * exp(-max(d, 0.0) * 0.42)
                    * smoothstep(0.25, 0.6, noise(p.xz * 0.5 - t * 0.06));
                let wash = 0.45 + 0.35 * sin(t * 0.9 + p.z * 0.35 + ragged);
                foam = max(foam, 0.75 * (1.0 - smoothstep(wash - 0.25, wash + 0.1, d)));
            }
            @if(VERTEX_UVS_A)
            if d > 4.0 && d < 900.0 {
                // A few whitecaps out at sea.
                let cap = noise(p.xz * vec2(0.9, 0.5) + vec2(0.35, 0.1) * t);
                if cap > 0.74 {
                    let lace = noise(p.xz * vec2(7.0, 2.5) + vec2(1.3, 0.2) * t);
                    foam = max(foam, 0.45 * smoothstep(0.74, 1.0, cap) * smoothstep(0.5, 0.8, lace)
                        * smoothstep(4.0, 9.0, d));
                }
            }
            let base = pbr.material.base_color;
            let glint = 0.90 + 0.22 * h;
            pbr.material.base_color = vec4(mix(base.rgb * glint, vec3(0.95), foam), max(base.a, foam));
            color = apply_pbr_lighting(pbr);
        }
    }
    @if(PAINT || WATER)
    if e > 0.0 {
        color = vec4(mix(color.rgb, beyond(p.xz), e), mix(color.a, 1.0, e));
    }

    @if(CLOUD || SMOKE) {
        // Dense where it faces us, gone at the rim.
        let facing = max(dot(pbr.N, pbr.V), 0.0);
        let lit = mix(vec3(0.80, 0.86, 0.98), vec3(1.75, 1.68, 1.55), 0.5 + 0.5 * pbr.N.y);
        @if(CLOUD) {
            let a = 0.70 * pow(facing, 2.4) * smoothstep(7.0, 26.0, far) * (1.0 - edge(p.xz));
            if a < 0.01 {
                discard;
            }
            let wisp = fbm((p.xz - vec2(air.drift.x * t, 0.0)) * 0.32 + 0.05 * t, 4);
            color = vec4(lit, a * smoothstep(0.15, 0.65, wisp));
        }
        @if(SMOKE) {
            color = vec4(lit * 0.75, 0.22 * facing * facing);
        }
    }

    @if(MIST) {
        let offshore = in.uv.x;
        let where_ = smoothstep(0.5, 5.0, offshore) * (1.0 - smoothstep(26.0, 45.0, offshore));
        let bank = smoothstep(0.30, 0.85, noise(p.xz * 0.035 - vec2(0.02, 0.004) * t + 5.0));
        let a = 0.55 * bank * where_ * smoothstep(4.0, 16.0, far) * (1.0 - edge(p.xz));
        if a < 0.01 {
            discard;
        }
        let q = p.xz * vec2(0.10, 0.065) - vec2(0.035, 0.012) * t + p.y * 2.0;
        let wisp = fbm(q + 1.3 * fbm(q * 1.7 + t * 0.02, 2), 4);
        color = vec4(1.35, 1.42, 1.45, a * smoothstep(0.30, 0.75, wisp));
    }

    @if(STORM) {
        let s = inside(p.xz);
        let band = 1.0 - smoothstep(-66.0, -6.0, s);
        let a = 0.62 * band * smoothstep(3.0, 18.0, far);
        if a < 0.01 {
            discard;
        }
        let d = dust(p.xz + p.y * 9.0);
        color = vec4(haze(p.xz, d) * (0.92 + 0.02 * p.y), a * mix(smoothstep(0.34, 0.74, d), smoothstep(0.1, 0.9, d), at_sea(p.xz)));
    }

    @if(OLD_MAP) {
        color = vec4(beyond(p.xz), 1.0);
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
