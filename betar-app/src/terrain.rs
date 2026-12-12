//! The land of Judea, squeezed: the Mediterranean in the west (-x), green
//! plains, the hill country, and the desert falling to the Dead Sea in the east.

use crate::lowpoly::{Lp, Rgb, flat_mesh, hash};
use betar_rules::{ROADS, RegionId, TRACKS};
use bevy::tasks::ComputeTaskPool;
use bevy::{platform::collections::HashMap, prelude::*};
use std::sync::OnceLock;

const STEP: f32 = 0.4;
/// How large buildings stand on the map.
pub const BUILD: f32 = 0.8;
pub const DEAD_SEA_LEVEL: f32 = -0.6;
/// Still water: the lakes, and the Jordan that joins them.
pub const CALM_WATER: Color = Color::srgba(0.30, 0.40, 0.40, 0.85);

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn noise(x: f32, z: f32) -> f32 {
    // Turned askew, so that its grid never lines up with the map.
    let (x, z) = (x * 0.80 + z * 0.60, z * 0.80 - x * 0.60);
    let (fx, fz) = (x.floor(), z.floor());
    let at = |i: f32, j: f32| {
        hash((i as i32 as u32).wrapping_mul(7919) ^ (j as i32 as u32).wrapping_mul(104_729))
    };
    // Quintic, so that no crease shows where cells meet.
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - fx), ease(z - fz));
    let top = at(fx, fz) * (1.0 - u) + at(fx + 1.0, fz) * u;
    let bot = at(fx, fz + 1.0) * (1.0 - u) + at(fx + 1.0, fz + 1.0) * u;
    top * (1.0 - v) + bot * v
}

/// The old map turns the coast toward Egypt at Gaza, level with Jerusalem;
/// truly it runs on south-southwest past Gaza, and turns only at Raphia. So
/// the coast below Caesarea, and the old map with it, is drawn out southward.
/// The same as `southward` in `air.wesl`.
fn southward(z: f32) -> f32 {
    z - 18.0 * smooth(-16.0, 24.0, z)
}

pub fn coast(z: f32) -> f32 {
    let z = southward(z);
    let s = z / 2.0;
    // Bays and headlands, but leave the harbor of Caesarea where it is.
    let wild = smooth(2.5, 8.0, (s + 10.0).abs());
    let bays = 1.4 * (s * 0.23 + 0.4).sin()
        + 0.8 * (s * 0.51 + 2.0).sin()
        + 2.2 * (noise(s * 0.33, 11.0) - 0.5)
        + 0.9 * (noise(s * 0.8, 17.0) - 0.5);
    // Toward Phoenicia the shore leans east, and below Gaza it turns to Egypt.
    let trend = 13.0 * smooth(-68.0, -92.0, z) - 58.0 * smooth(2.0, 30.0, z)
        + 2.6 * smooth(4.0, 14.0, z) * (z * 0.55).sin();
    trend + 2.0 * (-14.3 - (s + 10.0) * 0.03 + wild * bays) + 0.5 * wild * (noise(z, 5.0) - 0.5)
}

/// How far inland, or below 0 out at sea, allowing for a slanting coast.
pub fn inland(x: f32, z: f32) -> f32 {
    let slant = (coast(z + 3.0) - coast(z - 3.0)) / 6.0;
    (x - coast(z)) / (1.0 + slant * slant).sqrt()
}

/// Below 1 inside the Dead Sea.
pub fn dead_sea(x: f32, z: f32) -> f32 {
    // Leave dry ground around Ein Gedi.
    let from = region_pos(RegionId::EinGedi).xz().distance(Vec2::new(x, z));
    let oasis = (-(from / 3.2).powi(2)).exp();
    let wobble = 0.7 * (noise(x * 0.14 + 5.0, z * 0.14) - 0.5)
        + 0.25 * (noise(x * 0.4, z * 0.4) - 0.5)
        + 0.06 * (noise(x, z) - 0.5);
    // The Lisan, a tongue of land from the east.
    let lisan = (-((x - 43.0) / 4.8).powi(2) - ((z - 26.0) / 3.4).powi(2)).exp();
    (((x - 35.6) / 8.4).powi(2) + ((z - 18.0) / 22.0).powi(2)).sqrt()
        + wobble
        + 0.75 * lisan
        + 0.35 * oasis
}

/// The middle of the Sea of Galilee.
pub fn galilee_pos() -> Vec2 {
    Vec2::new(jordan(-76.0), -76.0)
}

/// Below 1 inside the Sea of Galilee.
fn galilee(x: f32, z: f32) -> f32 {
    // Its shores reach no further south.
    if z > -50.0 {
        return f32::MAX;
    }
    let c = galilee_pos();
    let wobble = 0.5 * (noise(x * 0.25, z * 0.25 + 40.0) - 0.5);
    (((x - c.x) / 5.0).powi(2) + ((z - c.y) / 7.5).powi(2)).sqrt() + wobble
}

/// Where the Jordan runs, from the Sea of Galilee to the Dead Sea.
pub fn jordan(z: f32) -> f32 {
    let wild = smooth(0.0, -10.0, z);
    35.6 + wild * (3.2 * (z * 0.11).sin() + 1.1 * (z * 0.475 + 1.0).sin() + 0.6 * (z * 1.05).sin())
}

const JORDAN_MOUTH: f32 = -5.2;
const JORDAN_SOURCE: f32 = -70.0;

/// How far the Jordan reaches to either side of its middle: narrow in the
/// gorges, wider in the flats, and widest where it spreads into the Dead Sea.
fn jordan_wide(z: f32) -> f32 {
    0.2 + 0.24 * noise(z * 0.3, 77.0)
        + 0.1 * noise(z * 0.9, 13.0)
        + 0.35 * smooth(-11.0, JORDAN_MOUTH, z)
}

pub fn jordan_level(z: f32) -> f32 {
    DEAD_SEA_LEVEL + 0.75 * smooth(JORDAN_MOUTH, -20.0, z)
}

fn near_jordan(x: f32, z: f32) -> f32 {
    if z < JORDAN_SOURCE || z > JORDAN_MOUTH + 1.0 {
        f32::MAX
    } else {
        (x - jordan(z)).abs()
    }
}

/// How far the land's north-south bands wander from their straight course.
fn wander(x: f32, z: f32) -> f32 {
    12.0 * (noise(x * 0.06 + 7.0, z * 0.08) - 0.5)
        + 5.0 * (noise(x * 0.2, z * 0.2 + 31.0) - 0.5)
        + 1.5 * (noise(x * 0.6, z * 0.6 + 3.0) - 0.5)
}

/// Center and ground height of a region.
pub fn region_pos(r: RegionId) -> Vec3 {
    match r {
        RegionId::Caesarea => Vec3::new(-26.4, 0.35, -20.0),
        RegionId::Shephelah => Vec3::new(-14.0, 0.55, 11.0),
        RegionId::Betar => Vec3::new(-1.0, 1.5, 4.0),
        RegionId::Jerusalem => Vec3::new(8.0, 2.1, -11.0),
        RegionId::Herodium => Vec3::new(11.0, 1.3, 15.0),
        RegionId::EinGedi => Vec3::new(24.6, 0.1, 26.0),
        RegionId::BethHoron => Vec3::new(-4.0, 1.6, -14.0),
    }
}

const JERICHO: Vec2 = Vec2::new(29.0, -14.0);

/// Towns and villages that are only scenery.
pub fn villages() -> [Vec2; 16] {
    let shore = |z: f32, inland: f32| Vec2::new(coast(z) + inland, z);
    [
        JERICHO,
        shore(-3.0, 2.6),                     // Joppa
        shore(6.0, 3.5),                      // Azotus
        shore(14.0, 8.0),                     // Ascalon
        shore(-52.0, 3.5),                    // Dora
        Vec2::new(-16.0, -6.0),               // Lydda
        Vec2::new(-5.5, -9.0),                // Emmaus
        Vec2::new(4.0, -21.0),                // Gophna
        Vec2::new(1.0, -35.0),                // Neapolis
        Vec2::new(-6.0, -46.0),               // Samaria
        Vec2::new(27.0, -50.0),               // Scythopolis
        Vec2::new(6.0, -66.0),                // Nazareth
        galilee_pos() + Vec2::new(-7.5, 0.0), // Tiberias
        Vec2::new(4.0, 25.0),                 // Hebron
        Vec2::new(-4.0, 44.0),                // Beersheba
        Vec2::new(-11.0, 24.0),               // Beth Guvrin
    ]
}

/// The world is a disk.
pub const CENTER: Vec2 = Vec2::new(2.0, -18.0);
pub const RADIUS: f32 = 100.0;

/// The square that holds it.
const HALF: f32 = RADIUS + 2.0;
const X: (f32, f32) = (CENTER.x - HALF, CENTER.x + HALF);
const Z: (f32, f32) = (CENTER.y - HALF, CENTER.y + HALF);

/// Distance inside the edge of the world, below 0 beyond it. By the time this
/// reaches 0, the land has wholly turned into the old map; see `air.wesl`.
pub fn inside(x: f32, z: f32) -> f32 {
    RADIUS - Vec2::new(x, z).distance(CENTER)
}

/// The land levels out toward its edge, so that it lies flush with the old map.
fn raw_height(x: f32, z: f32) -> f32 {
    let h = open_height(x, z);
    h.min(0.1) + (h - h.min(0.1)) * smooth(2.0, 26.0, inside(x, z))
}

fn open_height(x: f32, z: f32) -> f32 {
    let d = inland(x, z);
    if d < 0.0 {
        return (d * 0.35).max(-1.6);
    }
    let plain = 0.4 + 0.15 * noise(x * 0.4, z * 0.4);
    let w = x + wander(x, z);
    let ridge = smooth(-12.0, 2.0, w) * (1.0 - smooth(12.0, 24.0, w));
    let hills = ridge
        * (0.5
            + 2.2 * noise(x * 0.2, z * 0.2)
            + 1.5 * noise(x * 0.4, z * 0.4)
            + 0.4 * noise(x * 0.9, z * 0.9));
    let moab = smooth(42.0, 54.0, w) * (3.0 + 3.5 * noise(x * 0.17, z * 0.17));
    // The slopes of Hermon close off the north.
    let hermon = smooth(-88.0, -106.0, z) * (4.0 + 7.0 * noise(x * 0.1, z * 0.1));
    let mut h = plain + hills + hermon + moab
        - 0.45 * smooth(18.0, 26.0, w) * (1.0 - smooth(42.0, 50.0, w));
    for r in RegionId::ALL {
        let c = region_pos(r);
        let k = 1.0 - smooth(2.2, 4.6, c.xz().distance(Vec2::new(x, z)));
        h += (c.y - h) * k;
    }
    h += pass_walls(x, z);
    // Banks high enough to hold the Sea of Galilee.
    let g = galilee(x, z);
    h += (h.max(0.4) - h) * (1.0 - smooth(1.8, 3.0, g));
    h += (-0.7 - h) * (1.0 - smooth(0.8, 1.2, g));
    let off = near_jordan(x, z);
    if off < 4.0 {
        let k = jordan_wide(z) / 0.45;
        // Never below the Dead Sea, whose water would show in the bed.
        let bed = (jordan_level(z) + 0.12 - 0.5 * (1.0 - smooth(0.3 * k, 1.0 * k, off)))
            .max(DEAD_SEA_LEVEL + 0.03);
        h = h.min(h + (bed - h) * (1.0 - smooth(0.9, 4.0, off)));
    }
    let s = dead_sea(x, z);
    h += (-1.5 - h) * (1.0 - smooth(0.85, 1.1, s));
    // Rise from the sea without a step.
    h * smooth(-0.1, 1.2, d)
}

/// The ascent of Beth Horon: two ridges close in on the road to Jerusalem.
fn pass_walls(x: f32, z: f32) -> f32 {
    let c = region_pos(RegionId::BethHoron).xz();
    let dir =
        (region_pos(RegionId::Jerusalem).xz() - region_pos(RegionId::Caesarea).xz()).normalize();
    let q = Vec2::new(x, z) - c;
    let (along, across) = (q.dot(dir), q.dot(dir.perp()).abs());
    let ridge = smooth(1.5, 2.8, across) * (1.0 - smooth(4.2, 7.5, across));
    let length = (-(along / 5.5).powi(2)).exp();
    2.0 * ridge * length * (0.75 + 0.5 * noise(x * 0.7 + 3.0, z * 0.7))
}

/// Height of the ground, exactly as drawn.
pub fn height(x: f32, z: f32) -> f32 {
    let (gx, gz) = ((x - X.0) / STEP, (z - Z.0) / STEP);
    let grid = 0.0..(NX - 1) as f32;
    if !grid.contains(&gx) || !grid.contains(&gz) {
        return raw_height(x, z);
    }
    let (i, j, u, v) = (gx as usize, gz as usize, gx.fract(), gz.fract());
    let h = |di: usize, dj: usize| relief().heights[(i + di) * NZ + j + dj];
    if u + v <= 1.0 {
        h(0, 0) * (1.0 - u - v) + h(1, 0) * u + h(0, 1) * v
    } else {
        h(1, 1) * (u + v - 1.0) + h(0, 1) * (1.0 - u) + h(1, 0) * (1.0 - v)
    }
}

pub fn ground(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

/// How green the land is, 0..1.
pub fn lushness(x: f32, z: f32) -> f32 {
    let d = inland(x, z);
    let patch = 0.6 * noise(x * 0.3 + 40.0, z * 0.3) + 0.4 * noise(x * 0.7, z * 0.7);
    let w = x + wander(x, z) + 4.0 * (patch - 0.5);
    let north = smooth(-22.0, -60.0, z);
    // The green plain dries up toward the Negev.
    let plain = smooth(0.8, 2.4, d)
        * (1.0 - smooth(-11.0, 3.0, w))
        * (1.0 - 0.9 * smooth(16.0, 46.0, z + 10.0 * (patch - 0.5)));
    let bank = 2.0 + 4.0 * noise(z * 0.15, 21.0);
    let jordan = (1.0 - near_jordan(x, z) / bank).max(0.0)
        * (1.0 - smooth(-10.0, -3.0, z + 8.0 * (patch - 0.5)));
    let lake = 1.0 - smooth(1.1, 2.4, galilee(x, z));
    let ragged = 0.65 + 0.8 * noise(x * 0.5 + 90.0, z * 0.5);
    let near = |c: Vec2, rad: f32| {
        let rad = rad * ragged;
        1.0 - smooth(rad * 0.5, rad, c.distance(Vec2::new(x, z)))
    };
    let springs = near(region_pos(RegionId::EinGedi).xz(), 3.6)
        .max(near(region_pos(RegionId::Betar).xz(), 5.0) * 0.8)
        .max(near(JERICHO, 5.0))
        .max(lake * 0.9);
    // The hills grow greener toward Galilee.
    let hills = (0.5 + 0.4 * north)
        * smooth(0.55 - 0.3 * north, 0.85 - 0.3 * north, patch)
        * (1.0 - smooth(6.0 + 10.0 * north, 18.0 + 10.0 * north, w));
    (plain * (0.55 + 0.6 * patch))
        .max(jordan * 1.6)
        .max(springs)
        .max(hills)
        .min(1.0)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

const SEABED: Rgb = [0.50, 0.50, 0.43];
const BEACH: Rgb = [0.84, 0.79, 0.67];
const DESERT: Rgb = [0.71, 0.66, 0.55];
const OCHRE: Rgb = [0.60, 0.52, 0.41];
const ROCK: Rgb = [0.58, 0.55, 0.50];
const GRASS: Rgb = [0.60, 0.58, 0.40];
const LUSH: Rgb = [0.38, 0.43, 0.27];
/// The red clay of the hills, where the scrub is thin.
const TERRA_ROSSA: Rgb = [0.56, 0.40, 0.31];

fn color(p: Vec3, steep: f32) -> Rgb {
    let d = inland(p.x, p.z);
    let salt = 1.0 - {
        let rim = 1.04 + 0.16 * noise(p.x * 0.6, p.z * 0.6 + 50.0);
        smooth(rim, rim + 0.12, dead_sea(p.x, p.z))
    };
    let dry = mix(DESERT, OCHRE, {
        let (x, z) = (p.x, p.z);
        0.65 * noise(x * 0.2, z * 0.2 + 9.0) + 0.35 * noise(x * 0.6 + 33.0, z * 0.6)
    });
    let g = lushness(p.x, p.z);
    let green = mix(GRASS, LUSH, smooth(0.5, 0.95, g));
    let land = mix(dry, green, smooth(0.15, 0.55, g));
    // Bare clay shows through in patches, most where the scrub is thin.
    let clay = noise(p.x * 0.45 + 70.0, p.z * 0.45) * (1.0 - 0.6 * smooth(0.6, 1.0, g));
    let land = mix(
        land,
        TERRA_ROSSA,
        0.55 * smooth(0.55, 0.8, clay) * smooth(0.05, 0.3, g),
    );
    let land = mix(land, ROCK, smooth(0.45, 1.5, steep));
    let land = mix(land, [0.84, 0.83, 0.78], salt);
    mix(
        SEABED,
        mix(BEACH, land, smooth(0.5, 1.5, d)),
        smooth(-0.8, 0.1, d),
    )
}

/// Toward the sun, late in the afternoon over the sea.
pub const SUN: Vec3 = Vec3::new(-9.0, 11.0, 6.0);

const NX: usize = ((X.1 - X.0) / STEP) as usize + 1;
const NZ: usize = ((Z.1 - Z.0) / STEP) as usize + 1;

/// The shape of the land on a grid, and how the light falls on it.
struct Relief {
    heights: Vec<f32>,
    /// Smoothed, so that no triangle shows in the shading.
    normals: Vec<Vec3>,
    /// 1 in the sun, 0 in the shadow of a hill. The land casts no shadow of its
    /// own in the renderer, where its triangles would give it a jagged edge.
    sun: Vec<f32>,
}

/// Each cell averaged with its neighbors, as `(1 2 1) / 4` along both axes.
fn blur<T>(cells: &[T]) -> Vec<T>
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>,
{
    let pass = |cells: &[T], di: usize, dj: usize| -> Vec<T> {
        let at = |i: usize, j: usize| cells[i.min(NX - 1) * NZ + j.min(NZ - 1)];
        (0..NX * NZ)
            .map(|c| {
                let (i, j) = (c / NZ, c % NZ);
                at(i, j) * 0.5
                    + (at(i.saturating_sub(di), j.saturating_sub(dj)) + at(i + di, j + dj)) * 0.25
            })
            .collect()
    };
    pass(&pass(cells, 1, 0), 0, 1)
}

/// `cells` at any point, between the points of the grid.
fn between<T>(cells: &[T], x: f32, z: f32) -> T
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>,
{
    let gx = ((x - X.0) / STEP).clamp(0.0, (NX - 1) as f32 - 0.001);
    let gz = ((z - Z.0) / STEP).clamp(0.0, (NZ - 1) as f32 - 0.001);
    let (i, j) = (gx as usize, gz as usize);
    let (u, v) = (gx.fract(), gz.fract());
    let at = |i: usize, j: usize| cells[i * NZ + j];
    (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v)
        + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
}

/// `f` of every point of the grid, shared among all processors. Uses threads of
/// its own: a task pool might run something that itself waits for the relief.
fn everywhere<T: Send>(f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = (NX * NZ).div_ceil(threads);
    let f = &f;
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..threads)
            .map(|t| {
                let cells = t * share..((t + 1) * share).min(NX * NZ);
                s.spawn(move || cells.map(f).collect::<Vec<_>>())
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("no panic"))
            .collect()
    })
}

fn relief() -> &'static Relief {
    static RELIEF: OnceLock<Relief> = OnceLock::new();
    RELIEF.get_or_init(|| {
        let spot = |c: usize| (X.0 + (c / NZ) as f32 * STEP, Z.0 + (c % NZ) as f32 * STEP);
        let heights = everywhere(|c| {
            let (x, z) = spot(c);
            raw_height(x, z)
        });
        let rounded = blur(&blur(&heights));
        let h = |i: usize, j: usize| rounded[i.min(NX - 1) * NZ + j.min(NZ - 1)];
        let normals = (0..NX * NZ)
            .map(|c| {
                let (i, j) = (c / NZ, c % NZ);
                let dx = h(i.saturating_sub(1), j) - h(i + 1, j);
                let dz = h(i, j.saturating_sub(1)) - h(i, j + 1);
                // Gentler than it is, so that no slope turns its back to the sun:
                // that would end the gradient in a hard line.
                Vec3::new(dx, 3.2 * STEP, dz)
            })
            .collect::<Vec<_>>();
        // How far the sun stands above the horizon of hills, at each point.
        let flat = SUN.xz().normalize();
        let climb = SUN.y / SUN.xz().length();
        let sun = everywhere(|c| {
            let (x, z) = spot(c);
            let horizon = (2..40)
                .map(|k| {
                    let d = 0.4 * k as f32;
                    (between(&rounded, x + flat.x * d, z + flat.y * d) - rounded[c]) / d
                })
                .fold(f32::MIN, f32::max);
            smooth(-0.35, 0.35, climb - horizon)
        });
        Relief {
            heights,
            normals: blur(&blur(&blur(&normals))),
            sun: blur(&blur(&blur(&sun))),
        }
    })
}

/// Which way the land faces.
fn normal(x: f32, z: f32) -> Vec3 {
    between(&relief().normals, x, z).normalize()
}

/// `color` in the light that falls here.
fn lit(color: Rgb, x: f32, z: f32) -> Rgb {
    let sun = between(&relief().sun, x, z);
    // What is left in the shade is bluer.
    let shade = [0.40, 0.41, 0.47];
    std::array::from_fn(|i| color[i] * (shade[i] + (1.0 - shade[i]) * sun))
}

/// The land, in square pieces so that those out of sight cost nothing.
pub fn meshes() -> Vec<Mesh> {
    const CELLS: usize = 60;
    let relief = relief();
    let piece = &|i0: usize, j0: usize| {
        let (i1, j1) = ((i0 + CELLS).min(NX - 1), (j0 + CELLS).min(NZ - 1));
        let at = |i: usize, j: usize| (X.0 + i as f32 * STEP, Z.0 + j as f32 * STEP);
        let inside = |i: usize, j: usize| {
            let (x, z) = at(i, j);
            // Nor does the bed of the open sea show.
            inside(x, z) >= -1.0 && inland(x, z) > -18.0
        };
        if !(i0..=i1).any(|i| (j0..=j1).any(|j| inside(i, j))) {
            return None;
        }
        let mut lp = Lp::default();
        for i in i0..=i1 {
            for j in j0..=j1 {
                let (x, z) = at(i, j);
                let n = normal(x, z);
                let p = Vec3::new(x, relief.heights[i * NZ + j], z);
                lp.vert(p, n, lit(color(p, (1.0 - n.y) * 4.0), x, z));
            }
        }
        let row = (j1 - j0 + 1) as u32;
        for i in i0..i1 {
            for j in j0..j1 {
                if !inside(i, j) {
                    continue;
                }
                let a = (i - i0) as u32 * row + (j - j0) as u32;
                let b = a + row;
                lp.face(a, a + 1, b);
                lp.face(b, a + 1, b + 1);
            }
        }
        Some(lp.build())
    };
    let pieces = ComputeTaskPool::get_or_init(Default::default).scope(|s| {
        for i0 in (0..NX - 1).step_by(CELLS) {
            for j0 in (0..NZ - 1).step_by(CELLS) {
                s.spawn(async move { piece(i0, j0) });
            }
        }
    });
    pieces.into_iter().flatten().collect()
}

/// Points along a road, gently winding.
pub fn road(a: RegionId, b: RegionId) -> Vec<Vec2> {
    let (p, q) = (region_pos(a).xz(), region_pos(b).xz());
    let side = (q - p).perp().normalize();
    let n = (p.distance(q) / 0.12) as usize;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let s = |k: f32| (t * k * std::f32::consts::PI).sin();
            let turn = hash(a as u32 * 7 + b as u32) - 0.5;
            p.lerp(q, t)
                + side * (0.9 * s(2.0) + 1.8 * turn * s(3.0) + 0.4 * s(5.0) + 0.18 * s(11.0))
        })
        .collect()
}

/// The road or track from one place to the next, in the direction of travel.
pub fn way(from: RegionId, to: RegionId) -> Option<Vec<Vec2>> {
    ROADS.iter().chain(&TRACKS).find_map(|&(a, b)| {
        if (a, b) == (from, to) {
            Some(road(a, b))
        } else if (b, a) == (from, to) {
            Some(road(a, b).into_iter().rev().collect())
        } else {
            None
        }
    })
}

/// The roads, and fainter and narrower, the hill tracks.
pub fn roads_mesh() -> Mesh {
    const ACROSS: [f32; 5] = [-0.18, -0.09, 0.0, 0.09, 0.18];
    let mut lp = Lp::default();
    let links = ROADS.iter().map(|&l| (l, 1.0, [0.71, 0.66, 0.57]));
    let tracks = TRACKS.iter().map(|&l| (l, 0.45, [0.64, 0.58, 0.48]));
    for ((a, b), narrow, color) in links.chain(tracks) {
        let mut last: Option<Vec<u32>> = None;
        for w in road(a, b).windows(2) {
            let [a, b] = [a, b].map(|r| region_pos(r).xz().distance(w[0]));
            let end = a.min(b);
            if end <= 2.0 {
                last = None;
                continue;
            }
            let side = (w[1] - w[0]).perp().normalize();
            // Peter out toward either end.
            let wide = smooth(1.9, 2.9, end);
            let row: Vec<u32> = ACROSS
                .iter()
                .map(|&k| {
                    let p = w[0] + side * k * wide * narrow;
                    // The outer edges dip into the ground.
                    let lift = if k.abs() > 0.15 { -0.02 } else { 0.05 };
                    let at = ground(p.x, p.y) + Vec3::Y * lift;
                    lp.vert(at, normal(p.x, p.y), lit(color, p.x, p.y))
                })
                .collect();
            if let Some(old) = last {
                for i in 0..ACROSS.len() - 1 {
                    lp.face(old[i], old[i + 1], row[i]);
                    lp.face(old[i + 1], row[i + 1], row[i]);
                }
            }
            last = Some(row);
        }
    }
    lp.build()
}

/// The water of the Jordan, the color of the seas it joins, and gone where it
/// meets them. Its uv holds how far downstream (x) and how far across, -1..1 (y).
pub fn jordan_mesh() -> Mesh {
    const ROWS: usize = 500;
    const ACROSS: usize = 4;
    let long = JORDAN_MOUTH - JORDAN_SOURCE;
    let (mut pos, mut colors, mut uvs, mut idx) = (vec![], vec![], vec![], vec![]);
    let mut down = 0.0;
    let mut last = Vec2::new(jordan(JORDAN_SOURCE), JORDAN_SOURCE);
    for i in 0..=ROWS {
        let z = JORDAN_SOURCE + long * i as f32 / ROWS as f32;
        let mid = Vec2::new(jordan(z), z);
        down += mid.distance(last);
        last = mid;
        let wide = jordan_wide(z);
        // Into the open water, it fades away rather than ending.
        let open = (dead_sea(mid.x, mid.y) - 1.05).min(galilee(mid.x, mid.y) - 1.12);
        let shown = smooth(0.0, 0.16, open);
        for j in 0..=ACROSS {
            let w = 2.0 * j as f32 / ACROSS as f32 - 1.0;
            let x = mid.x + w * wide;
            // Over the Dead Sea's own water where they meet.
            pos.push([x, (jordan_level(z) - 0.02).max(DEAD_SEA_LEVEL + 0.06), z]);
            let water = CALM_WATER.with_alpha(CALM_WATER.alpha() * shown);
            colors.push(water.to_linear().to_f32_array());
            uvs.push([down, w]);
        }
    }
    let row = ACROSS as u32 + 1;
    for i in 0..ROWS as u32 {
        for j in 0..ACROSS as u32 {
            let a = i * row + j;
            idx.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    flat_mesh(pos, idx)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// How close to a road nothing grows.
const VERGE: f32 = 0.45;

/// The points of a road, and the box around them and their verges.
struct Verge {
    bounds: Rect,
    points: Vec<Vec2>,
}

impl Verge {
    fn new(points: Vec<Vec2>) -> Self {
        let bounds = points
            .iter()
            .fold(Rect::EMPTY, |b, &p| b.union_point(p))
            .inflate(VERGE);
        Self { bounds, points }
    }
}

fn on_road(p: Vec2, roads: &[Verge]) -> bool {
    roads.iter().any(|r| {
        r.bounds.contains(p)
            && r.points
                .iter()
                .any(|q| q.distance_squared(p) < VERGE * VERGE)
    })
}

/// Trees, bushes and rocks on a square of land.
pub struct Scatter {
    pub center: Vec3,
    /// For close up.
    pub fine: Mesh,
    /// The very same plants with fewer triangles, for far away.
    pub coarse: Mesh,
}

/// All that grows or lies about, in tiles so that those out of sight cost nothing.
pub fn scatter() -> Vec<Scatter> {
    const TILE: f32 = 12.0;
    /// What stands where, how it is built, and its seed.
    type Thing = (Transform, fn(&mut Lp, u32), u32);
    let mut tiles: HashMap<(i32, i32), Vec<Thing>> = HashMap::default();
    let roads: Vec<_> = ROADS
        .iter()
        .chain(&TRACKS)
        .map(|&(a, b)| Verge::new(road(a, b)))
        .collect();
    let villages = villages();
    for n in 0..115_000u32 {
        let r = |k: u32| hash(n * 8 + k);
        let (x, z) = (-75.0 + r(0) * 167.0, -108.0 + r(1) * 180.0);
        if inside(x, z) < 12.0 {
            continue;
        }
        let by_river = near_jordan(x, z) < 1.0 || galilee(x, z) < 1.25;
        let d = inland(x, z);
        if d < 1.0 || dead_sea(x, z) < 1.14 || by_river {
            continue;
        }
        let p2 = Vec2::new(x, z);
        if RegionId::ALL
            .iter()
            .any(|&c| region_pos(c).xz().distance(p2) < 3.0)
            || villages.iter().any(|v| v.distance(p2) < 1.5)
        {
            continue;
        }
        let g = lushness(x, z);
        let p = ground(x, z) - Vec3::Y * 0.03;
        let t = Transform::from_translation(p)
            .with_rotation(Quat::from_rotation_y(r(2) * 6.3))
            .with_scale(Vec3::splat(0.55 + 0.42 * r(3)));
        let kind = r(4);
        let tile = ((x / TILE).floor() as i32, (z / TILE).floor() as i32);
        // Groves and clearings.
        let grove = 0.2 + 1.2 * smooth(0.3, 0.65, noise(x * 0.3 + 70.0, z * 0.3));
        let build: fn(&mut Lp, u32) = if r(5) < g * 0.6 * grove {
            if (x > 18.0 && (near_jordan(x, z) < 5.0 || z > -18.0)) || (d < 3.0 && kind < 0.5) {
                palm
            } else if kind < 0.3 {
                |l, _| cypress(l)
            } else if kind < 0.75 {
                olive
            } else {
                bush
            }
        } else if r(5) > 0.975 - 0.05 * (1.0 - g) {
            rocks
        } else if g < 0.4 && r(5) > 0.72 && kind < 0.35 {
            scrub
        } else {
            continue;
        };
        // Last, as it takes the longest.
        if !on_road(p2, &roads) {
            tiles.entry(tile).or_default().push((t, build, n));
        }
    }
    let build = &|center: Vec3, things: &[Thing], coarse: bool| {
        let mut lp = Lp::default();
        lp.coarse = coarse;
        lp.at(Transform::from_translation(-center), |l| {
            for (t, build, seed) in things {
                l.at(*t, |l| build(l, *seed));
            }
        });
        lp.build()
    };
    let tiles: Vec<_> = tiles.into_iter().collect();
    // Enough work to share among all processors.
    ComputeTaskPool::get_or_init(Default::default).scope(|s| {
        for ((i, j), things) in &tiles {
            s.spawn(async move {
                let center = Vec3::new(*i as f32 + 0.5, 0.0, *j as f32 + 0.5) * TILE;
                Scatter {
                    center,
                    fine: build(center, things, false),
                    coarse: build(center, things, true),
                }
            });
        }
    })
}

const BARK: Rgb = [0.36, 0.29, 0.23];

pub fn cypress(l: &mut Lp) {
    l.swaying(Vec3::Y * 0.25, |l| {
        l.frustum(Vec3::ZERO, 0.04, 0.03, 0.15, BARK);
        l.lathe(
            Vec3::ZERO,
            &[
                (0.02, 0.1),
                (0.11, 0.18),
                (0.15, 0.36),
                (0.11, 0.66),
                (0.05, 0.92),
                (0.0, 1.06),
            ],
            [0.17, 0.25, 0.17],
        );
    });
}

pub fn olive(l: &mut Lp, seed: u32) {
    l.swaying(Vec3::Y * 0.27, |l| {
        l.frustum(Vec3::ZERO, 0.06, 0.04, 0.25, BARK);
        l.blob(
            Vec3::new(0.0, 0.38, 0.0),
            Vec3::new(0.25, 0.18, 0.25),
            [0.42, 0.46, 0.34],
            seed,
        );
        l.blob(
            Vec3::new(0.13, 0.47, 0.06),
            Vec3::splat(0.15),
            [0.50, 0.53, 0.41],
            seed + 1,
        );
    });
}

pub fn bush(l: &mut Lp, seed: u32) {
    l.swaying(Vec3::Y * 0.5, |l| {
        l.blob(
            Vec3::Y * 0.1,
            Vec3::new(0.2, 0.15, 0.2),
            [0.33, 0.39, 0.24],
            seed,
        );
    });
}

pub fn palm(l: &mut Lp, seed: u32) {
    l.swaying(Vec3::Y * 0.3, |l| {
        let lean = 0.06 + 0.08 * hash(seed);
        let p = Vec3::new(lean * 2.8, 0.96, 0.0);
        l.surface((10, 8), Vec3::Y * 0.4, [0.58, 0.43, 0.27], |u, t| {
            let (sin, cos) = (u * std::f32::consts::TAU).sin_cos();
            let r = 0.055 - 0.023 * t;
            Vec3::new(
                lean * 2.8 * t * (0.4 + 0.6 * t) + cos * r,
                0.98 * t,
                sin * r,
            )
        });
        for i in 0..8 {
            let a = i as f32 * 0.785 + hash(seed + 3);
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(-a.sin(), 0.0, a.cos());
            let c = [0.33, 0.43 - 0.06 * (i % 2) as f32, 0.25];
            l.cloth((5, 2), Vec3::Y * -50.0, c, |t, w| {
                let w = 2.0 * w - 1.0;
                let wide = 0.08 * (t.sqrt() * std::f32::consts::PI).sin().max(0.0);
                let rise = 0.46 * t - 0.60 * t * t - 0.25 * w.abs() * wide;
                p + dir * 0.5 * t + side * w * wide + Vec3::Y * rise
            });
        }
        l.blob(
            p - Vec3::Y * 0.05,
            Vec3::splat(0.06),
            [0.52, 0.32, 0.16],
            seed,
        ); // dates
    });
}

pub fn rocks(l: &mut Lp, seed: u32) {
    let c = mix(ROCK, [0.66, 0.63, 0.57], hash(seed));
    let k = 0.5 + hash(seed + 5);
    l.blob(Vec3::Y * 0.06, Vec3::new(0.25, 0.2, 0.2) * k, c, seed);
    l.blob(
        Vec3::new(0.25, 0.03, 0.1) * k,
        Vec3::splat(0.13) * k,
        c,
        seed + 1,
    );
    l.blob(
        Vec3::new(-0.1, 0.02, 0.26) * k,
        Vec3::splat(0.1) * k,
        c,
        seed + 2,
    );
}

/// Desert scrub.
fn scrub(l: &mut Lp, seed: u32) {
    l.blob(
        Vec3::Y * 0.04,
        Vec3::new(0.11, 0.07, 0.11),
        [0.52, 0.50, 0.36],
        seed,
    );
}
