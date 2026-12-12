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

// How many clouds, waves and regions there are, as in air.rs.
const CLOUDS: u32 = 6u;
const WAVES: u32 = 5u;
const REGIONS: u32 = 7u;

// As in air.rs.
struct Air {
    // Where each cloud starts (xyz) and how big it is (w).
    clouds: array<vec4<f32>, CLOUDS>,
    // Waves: how high (x), how tight along x and z (yz), how fast (w).
    waves: array<vec4<f32>, WAVES>,
    // The center (xy) and radius (z) of the world.
    world: vec4<f32>,
    // Toward the sun.
    sun: vec4<f32>,
    // Of clouds: how fast (x), how far (y) and from where (z).
    drift: vec4<f32>,
    // Burned land, by region: the center (xy), how far (z), how deep (w).
    scars: array<vec4<f32>, REGIONS>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var old_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var old_map_sampler: sampler;

// Each kind of material compiles its own variant of this, under the names in
// air.rs: PAINT (and CLEAN), WATER (and RIVER), CLOUD, MIST, STORM, OLD_MAP,
// SMOKE or DUST.

// How far the wind pushes a point; `w` is how freely it moves.
fn sway(p: vec3<f32>, w: f32) -> vec3<f32> {
    let t = globals.time;
    let gust = 0.55 + 0.45 * sin(t * 0.27 - p.x * 0.12 - p.z * 0.05);
    let s = 0.55 * gust
        + 0.32 * sin(t * 0.95 - p.x * 0.9 + p.z * 0.6)
        + 0.13 * sin(t * 1.9 + p.x * 3.1 + p.z * 2.7);
    return vec3(1.0, -0.15 * abs(s), 0.35) * s * w * 0.4;
}

// How the water heaves (y), and its slope along x and z.
fn swell(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < WAVES; i++) {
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
    @if(WATER && VERTEX_UVS_A && !RIVER) {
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
    @if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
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
    let q = p * 0.035 - vec2(0.05, 0.018) * t;
    let warp = vec2(fbm(q + 3.0, 2), fbm(q + vec2(9.0, -t * 0.014), 2));
    return fbm(q + 1.6 * warp, 4);
}

// Distance inside the edge of the world; below 0 beyond it.
fn calm_inside(p: vec2<f32>) -> f32 {
    return air.world.z - distance(p, air.world.xy);
}

// The same, with the dust or fog billowing.
fn inside(p: vec2<f32>) -> f32 {
    return calm_inside(p) - 14.0 * (1.0 - 0.45 * at_sea(p)) * fbm(p * 0.045 - vec2(0.022, 0.009) * globals.time, 3);
}

// 1 over the sea, which lies west of the country and north of Egypt.
fn at_sea(p: vec2<f32>) -> f32 {
    let coast = -33.0 + 16.0 * (1.0 - smoothstep(-92.0, -70.0, p.y));
    return (1.0 - smoothstep(-14.0, 14.0, p.x - coast)) * (1.0 - smoothstep(20.0, 58.0, p.y));
}

// As in terrain.rs: the old map's south drawn out, where the coast runs. East
// of it, around the Dead Sea, the old map stays as it is.
fn southward(p: vec2<f32>) -> vec2<f32> {
    let shift = 18.0 * smoothstep(-16.0, 24.0, p.y) * (1.0 - smoothstep(-10.0, 20.0, p.x));
    return vec2(p.x, p.y - shift);
}

// How far the edge of the world reaches in: the sea takes its time.
fn reach(p: vec2<f32>) -> f32 {
    return mix(24.0, 36.0, at_sea(p));
}

// How far inside the billowing edge a point lies; well within the world, only
// that it is far.
fn depth(p: vec2<f32>) -> f32 {
    if calm_inside(p) > reach(p) + 14.0 {
        return 1e6;
    }
    return inside(p);
}

// How far the country has turned into the old map, at this depth: 0 not at
// all, 1 wholly.
fn edge_at(p: vec2<f32>, depth: f32) -> f32 {
    return 1.0 - smoothstep(0.0, reach(p), depth);
}

fn edge(p: vec2<f32>) -> f32 {
    return edge_at(p, depth(p));
}

// The color of the haze where there is this much dust: a sandstorm on land, fog
// at sea.
fn haze(p: vec2<f32>, dust: f32) -> vec3<f32> {
    let thick = smoothstep(0.25, 0.75, dust);
    let sand = mix(vec3(0.58, 0.47, 0.36), vec3(1.32, 1.18, 0.96), thick);
    let fog = mix(vec3(1.00, 1.08, 1.14), vec3(1.44, 1.48, 1.50), thick);
    return mix(sand, fog, at_sea(p));
}

// How hard the war has gone over the land here, 0..1, ragged at the edge.
fn burned(p: vec2<f32>) -> f32 {
    // The ragged edge pulls a scar in or out by at most 0.45 of its reach: if
    // no scar comes that close, nothing here burned, and the noise is spared.
    var near = false;
    for (var i = 0u; i < REGIONS; i++) {
        let s = air.scars[i];
        near = near || (s.w > 0.0 && distance(p, s.xy) < 1.46 * s.z);
    }
    if !near {
        return 0.0;
    }
    var b = 0.0;
    let ragged = fbm(p * 0.5 + 31.0, 3) - 0.5;
    for (var i = 0u; i < REGIONS; i++) {
        let s = air.scars[i];
        if s.w <= 0.0 {
            continue;
        }
        let d = distance(p, s.xy) / s.z + 0.9 * ragged;
        b = max(b, s.w * (1.0 - smoothstep(0.3, 1.0, d)));
    }
    return b;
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
    for (var i = 0u; i < CLOUDS; i++) {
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
fn on_old_map(p_: vec2<f32>) -> vec2<f32> {
    let p = southward(p_);
    let out = p - air.world.xy;
    let r = max(length(out), 1.0);
    let q = air.world.xy + out / r * (r + 1.6 * max(r - air.world.z, 0.0));
    return ((q - vec2(4.0, -12.5)) * 4.425 + vec2(2069.0, 2176.0)) / 4096.0;
}

// What lies beyond the country, `depth` inside its edge: the old map, and
// further out ever thicker haze.
fn beyond(p: vec2<f32>, depth: f32) -> vec3<f32> {
    let gone = 1.0 - smoothstep(-58.0, 0.0, depth);
    var veil = 0.10 + 0.32 * at_sea(p) + gone;
    veil += 0.8 * (0.3 + gone) * (fbm(p * 0.028 - vec2(0.04, 0.014) * globals.time + 40.0, 4) - 0.5);
    veil = clamp(veil, 0.05, 1.0);
    let mist = haze(p, dust(p));
    if veil >= 1.0 {
        return mist;
    }
    let uv = on_old_map(p);
    let print = textureSampleLevel(old_map, old_map_sampler, uv, 0.0).rgb * vec3(1.30, 1.18, 0.95);
    let ink = mix(print, vec3(1.12, 0.98, 0.74), 0.22);
    return mix(ink, mist, veil);
}

fn ripples(p: vec2<f32>) -> f32 {
    let t = globals.time;
    return 0.6 * noise(p * vec2(1.2, 0.8) + vec2(0.4, 0.09) * t)
        + 0.4 * noise(p * vec2(1.9, 2.6) - vec2(0.22, 0.36) * t + 20.0)
        + 0.2 * noise(p * 5.0 + vec2(0.63, -0.4) * t);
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

    // Near the edge of the world, how far it has turned into the old map.
    @if(PAINT || WATER)
    let deep = depth(p.xz);
    @if(PAINT || WATER)
    let e = edge_at(p.xz, deep);

    // What moves over the land wears evenly: noise fixed in the world would
    // crawl over it.
    @if(PAINT && CLEAN) {
        let lum = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
        color = vec4(mix(color.rgb * 0.9, lum * vec3(1.10, 1.0, 0.84) * 0.9, 0.18), color.a);
        pbr.material.base_color = color;
    }
    // Nothing in this country is clean: dust and wear mottle every surface,
    // and pull its color toward the dun of the dust. The fine grain fades out
    // with distance, where it would only shimmer.
    // Walls are drawn across their face instead, finer, since they are small:
    // blotched, and streaked where rain and soot ran down them.
    // None of it shows where the old map has wholly taken over.
    @if(PAINT && !CLEAN)
    if e < 1.0 {
        var grime = 0.55 * fbm(p.xz * 0.4 + 7.0, 3) + 0.45 * fbm(p.xz * 2.2 + p.y * 0.7, 3);
        let wall = 1.0 - smoothstep(0.35, 0.75, abs(pbr.N.y));
        let u = vec2(p.x + p.z, p.y);
        if wall > 0.0 {
            let streaks = fbm(vec2(u.x * 7.0, u.y * 0.9) + 3.0, 3);
            let blotch = fbm(u * 3.0 + 11.0, 3);
            grime = mix(grime, smoothstep(0.36, 0.64, 0.55 * streaks + 0.45 * blotch), wall);
        }
        var grain = 0.6;
        let close = 1.0 - smoothstep(14.0, 40.0, far);
        if close > 0.0 {
            var fine = noise(p.xz * 9.0 + p.y * 5.0);
            if wall > 0.0 {
                fine = mix(fine, noise(u * 16.0), wall);
            }
            grain = mix(0.6, fine, close);
        }
        let worn = color.rgb * mix(mix(0.68, 0.5, wall), 1.10, grime) * mix(0.86, 1.04, grain);
        let lum = dot(worn, vec3(0.2126, 0.7152, 0.0722));
        color = vec4(mix(worn, lum * vec3(1.10, 1.0, 0.84), 0.12 + 0.12 * grime), color.a);

        // Where there was fighting, the fields burned: a few at first, then
        // most. Each burned patch is black at heart and grey with ash at its
        // rim, and what the fire spared is trampled and dried out.
        let b = burned(p.xz);
        if b > 0.0 {
            let grey = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
            let trampled = mix(color.rgb, grey * vec3(1.06, 1.0, 0.88) * 0.85, 0.6 * smoothstep(0.0, 0.5, b));
            let fuel = 0.6 * fbm(p.xz * 0.55 + 13.0, 3) + 0.4 * fbm(p.xz * 1.7 + 5.0, 3);
            let front = 1.0 - 0.88 * b;
            // Stone walls only take the soot.
            let fire = smoothstep(front, front + 0.05, fuel) * mix(0.45, 1.0, smoothstep(0.3, 0.8, pbr.N.y));
            let deep = smoothstep(front + 0.08, front + 0.3, fuel);
            let ash = vec3(0.13, 0.125, 0.12) * (0.8 + 0.4 * grain);
            let char = vec3(0.034, 0.030, 0.027) * (0.8 + 0.5 * grain);
            color = vec4(mix(trampled, mix(ash, char, deep), fire), color.a);
        }
        pbr.material.base_color = color;
    }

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
            // On the river, uv holds how far downstream (x) and how far across
            // (y), and the ripples drift down it.
            var q = p.xz;
            @if(RIVER) {
                q = vec2(in.uv.y * 0.9, in.uv.x * 0.8 - t * 0.27);
            }
            let h = ripples(q);
            let slope = vec2(ripples(q + vec2(0.06, 0.0)) - h, ripples(q + vec2(0.0, 0.06)) - h) / 0.06;
            // Gusts roughen the water in patches and leave slicks between.
            var gust = 1.0;
            @if(!RIVER) {
                gust = 0.35 + 1.3 * smoothstep(0.3, 0.75, fbm(p.xz * 0.045 - vec2(0.03, 0.012) * t, 3));
            }
            let n = pbr.N - vec3(slope.x, 0.0, slope.y) * 0.16 * gust / (1.0 + far * 0.012);
            pbr.N = normalize(n);
            var foam = 0.0;
            // Faint streaks run with the current.
            @if(RIVER) {
                let streak = noise(vec2(in.uv.y * 2.5, in.uv.x * 0.35 - t * 0.22));
                foam = 0.22 * smoothstep(0.66, 0.92, streak) * (1.0 - abs(in.uv.y));
            }
            // uv.x is the distance to the shore; lakes, far from any, lie calm.
            @if(VERTEX_UVS_A && !RIVER)
            let d = in.uv.x;
            @if(VERTEX_UVS_A && !RIVER)
            if d < 14.0 {
                // Breakers roll in. Out at sea the swell's crests run straight,
                // coming from the west-northwest; only as the water shoals
                // do they bend toward the shore, and never wholly. So each
                // crest reaches the shore at different times along it, and
                // breaks hardest where the shore faces the swell.
                let swell_dir = normalize(vec2(0.94, 0.34));
                var out_to_sea = vec2(-1.0, 0.0);
                @if(VERTEX_UVS_B)
                out_to_sea = normalize(in.uv_b);
                let straight = -dot(swell_dir, p.xz);
                // Parallel to the shore, but keeping the swell's timing along it:
                // the two agree where the bending starts.
                const BENDS: f32 = 4.0;
                let shoaled = straight + (1.0 + dot(swell_dir, out_to_sea)) * (d - BENDS);
                let bend = 0.85 * (1.0 - smoothstep(0.3, BENDS, d));
                let crest = mix(straight, shoaled, bend);
                // The spacing wanders, and the line is ragged.
                let ragged = 1.2 * noise(p.xz * 0.7) + 0.5 * noise(p.xz * 2.3 + t * 0.14)
                    + 2.4 * noise(p.xz * 0.09 + 17.0);
                let phase = crest * 2.6 + t * 0.5 + ragged;
                let roll = 0.5 + 0.5 * sin(phase);
                // Waves come in sets: which crest this is decides how big it
                // is, so a few break big, most less, some hardly at all.
                let which = floor(phase / 6.2832);
                let big = 0.5 + 0.5 * sin(which * 0.9 + 3.0 * noise(vec2(which * 0.37, 2.0)));
                let size = mix(0.25, 1.15, big);
                // Each crest breaks along stretches, not all along its length.
                let along = vec2(-swell_dir.y, swell_dir.x);
                let reach = smoothstep(0.25, 0.6,
                    noise(vec2(dot(p.xz, along) * 0.22, which * 1.7) + noise(p.xz * 0.3) * 0.6));
                let faces = 0.55 + 0.6 * max(-dot(swell_dir, out_to_sea), 0.0);
                foam = smoothstep(0.84 - 0.06 * big, 0.97, roll) * exp(-max(d, 0.0) * mix(0.6, 0.35, big))
                    * faces * size * reach;
                let wash = 0.45 + 0.35 * sin(t * 0.4 + p.z * 0.35 + ragged)
                    + 0.25 * noise(p.xz * 0.15 - t * 0.02);
                foam = max(foam, 0.75 * (1.0 - smoothstep(wash - 0.25, wash + 0.1, d)));
            }
            @if(VERTEX_UVS_A && !RIVER)
            if d > 4.0 && d < 900.0 {
                // Now and then a whitecap rises and falls back, each in its own
                // time, drifting only a little.
                let cap = noise(p.xz * vec2(0.9, 0.5) + vec2(0.022, 0.009) * t);
                let rise = 0.5 + 0.5 * sin(t * 0.32 + 6.28 * noise(p.xz * 0.21 + 40.0));
                let crest = cap * rise * (0.85 + 0.12 * gust);
                if crest > 0.66 {
                    let lace = fbm(p.xz * vec2(3.0, 1.6) + vec2(0.14, 0.022) * t, 3);
                    foam = max(foam, 0.3 * smoothstep(0.66, 0.95, crest) * smoothstep(0.45, 0.75, lace)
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
        color = vec4(mix(color.rgb, beyond(p.xz, deep), e), mix(color.a, 1.0, e));
    }

    @if(CLOUD || SMOKE || DUST) {
        // Dense where it faces us, gone at the rim.
        let facing = max(dot(pbr.N, pbr.V), 0.0);
        let lit = mix(vec3(0.80, 0.86, 0.98), vec3(1.75, 1.68, 1.55), 0.5 + 0.5 * pbr.N.y);
        @if(CLOUD) {
            let a = 0.70 * pow(facing, 2.4) * smoothstep(7.0, 26.0, far) * (1.0 - edge(p.xz));
            if a < 0.01 {
                discard;
            }
            let wisp = fbm((p.xz - vec2(air.drift.x * t, 0.0)) * 0.32 + 0.022 * t, 4);
            color = vec4(lit, a * smoothstep(0.15, 0.65, wisp));
        }
        @if(SMOKE) {
            color = vec4(lit * 0.75, 0.22 * facing * facing);
        }
        @if(DUST) {
            // Fuzzy: thin toward the rim, and torn by eddies that roll
            // through it, so no ball shows.
            let q = p * 2.2 + vec3(0.0, -0.35 * t, 0.0);
            let eddy = fbm(q.xz + q.y * vec2(0.7, -0.5) + 1.4 * fbm(q.zx * 0.8 + 7.0, 2), 4);
            let a = 0.42 * pow(facing, 1.6) * smoothstep(0.30, 0.72, eddy);
            if a < 0.01 {
                discard;
            }
            color = vec4(vec3(0.66, 0.60, 0.52) * lit * 0.62, a);
        }
    }

    @if(MIST) {
        let offshore = in.uv.x;
        let where_ = smoothstep(0.5, 5.0, offshore) * (1.0 - smoothstep(26.0, 45.0, offshore));
        let bank = smoothstep(0.30, 0.85, noise(p.xz * 0.035 - vec2(0.009, 0.002) * t + 5.0));
        let a = 0.55 * bank * where_ * smoothstep(4.0, 16.0, far) * (1.0 - edge(p.xz));
        if a < 0.01 {
            discard;
        }
        let q = p.xz * vec2(0.10, 0.065) - vec2(0.016, 0.0054) * t + p.y * 2.0;
        let wisp = fbm(q + 1.3 * fbm(q * 1.7 + t * 0.009, 2), 4);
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
        color = vec4(beyond(p.xz, inside(p.xz)), 1.0);
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
