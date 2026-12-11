//! Low-poly landmarks. Each is built around the region's center at y = 0.
//!
//! The Temple itself is absent on purpose: it was destroyed in 70 CE, two
//! generations before the revolt. Jerusalem shows its ruined platform.

use crate::lowpoly::{Lp, Rgb, hash};
use crate::terrain::{BUILD, aqueduct, bush, cypress, ground, olive, palm, region_pos, rocks};
use betar_rules::RegionId;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const LIMESTONE: Rgb = [0.93, 0.86, 0.72];
const MARBLE: Rgb = [0.97, 0.95, 0.90];
const MUDBRICK: Rgb = [0.85, 0.70, 0.49];
const WALL: Rgb = [0.84, 0.75, 0.58];
const TILE: Rgb = [0.78, 0.36, 0.22];
const DARK: Rgb = [0.22, 0.16, 0.12];
const WOOD: Rgb = [0.48, 0.33, 0.20];
const POOL: Rgb = [0.25, 0.66, 0.74];
const LEATHER: Rgb = [0.72, 0.50, 0.32];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn put(x: f32, z: f32, yaw: f32) -> Transform {
    Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(yaw))
}

pub fn mesh(r: RegionId) -> Mesh {
    let mut l = Lp::default();
    match r {
        RegionId::Caesarea => caesarea(&mut l),
        RegionId::Shephelah => shephelah(&mut l),
        RegionId::Betar => betar(&mut l),
        RegionId::Jerusalem => jerusalem(&mut l),
        RegionId::Herodium => herodium(&mut l),
        RegionId::EinGedi => ein_gedi(&mut l),
        RegionId::BethHoron => beth_horon(&mut l),
    }
    l.build()
}

/// A flat-roofed Judean house with a parapet, a roof room and outside stairs.
fn house(l: &mut Lp, x: f32, z: f32, yaw: f32, s: f32, color: Rgb) {
    l.at(put(x, z, yaw).with_scale(Vec3::splat(s)), |l| {
        l.cuboid(v(0., -0.3, 0.), v(0.62, 0.65, 0.52), color);
        for (c, size) in [
            (v(0., 0.35, 0.24), v(0.62, 0.06, 0.04)),
            (v(0., 0.35, -0.24), v(0.62, 0.06, 0.04)),
            (v(0.29, 0.35, 0.), v(0.04, 0.06, 0.44)),
            (v(-0.29, 0.35, 0.), v(0.04, 0.06, 0.44)),
        ] {
            l.cuboid(c, size, color);
        }
        l.cuboid(v(-0.14, 0.35, -0.08), v(0.28, 0.2, 0.28), color);
        l.cuboid(v(0.08, 0., 0.26), v(0.13, 0.22, 0.02), DARK);
        l.cuboid(v(-0.15, 0.18, 0.26), v(0.07, 0.07, 0.02), DARK);
        l.cuboid(v(0.31, 0.18, 0.05), v(0.02, 0.07, 0.07), DARK);
        for i in 0..4 {
            let h = 0.35 - 0.08 * i as f32;
            l.cuboid(v(-0.36, 0., -0.2 + 0.1 * i as f32), v(0.1, h, 0.1), color);
        }
    });
}

/// A cluster of houses on the open ground around `c`.
pub fn village(c: Vec2, seed: u32) -> Mesh {
    let mut l = Lp::default();
    let h = |k: u32| hash(seed * 101 + k);
    let count = 6 + (h(0) * 5.0) as u32;
    for i in 0..count {
        // Spread like seeds on a sunflower head, loosely.
        let a = i as f32 * 2.4 + h(i + 10);
        let r = 0.42 * (i as f32 + 0.15).sqrt() + 0.08 * h(i + 30);
        let p = c + Vec2::new(a.cos(), a.sin()) * r;
        let size = 0.42 + 0.14 * h(i + 50);
        let low = [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)]
            .map(|(x, z)| ground(p.x + x, p.y + z).y)
            .into_iter()
            .fold(f32::MAX, f32::min);
        let color = if h(i + 70) < 0.5 { LIMESTONE } else { MUDBRICK };
        l.at(Transform::from_xyz(p.x, low + 0.06, p.y), |l| {
            house(l, 0., 0., h(i + 90) * 1.2 - 0.6, size, color)
        });
    }
    l.build()
}

/// A Roman town house with a tiled roof.
fn villa(l: &mut Lp, x: f32, z: f32, yaw: f32, s: f32) {
    l.at(put(x, z, yaw).with_scale(Vec3::splat(s)), |l| {
        l.cuboid(v(0., -0.2, 0.), v(0.7, 0.5, 0.45), MARBLE);
        l.gable(v(0., 0.3, 0.), v(0.8, 0.2, 0.58), TILE);
        l.cuboid(v(0., 0., 0.23), v(0.12, 0.2, 0.02), DARK);
        for k in [-0.22, 0.22] {
            l.cuboid(v(k, 0.12, 0.23), v(0.08, 0.09, 0.02), DARK);
        }
    });
}

fn column(l: &mut Lp, p: Vec3, h: f32, r: f32) {
    l.cuboid(p, v(r * 2.8, h * 0.06, r * 2.8), MARBLE);
    l.frustum(p, r, r * 0.82, h, MARBLE);
    l.cuboid(
        p + Vec3::Y * h * 0.93,
        v(r * 2.8, h * 0.07, r * 2.8),
        MARBLE,
    );
}

/// A columned temple on a podium, facing +z.
fn temple(l: &mut Lp) {
    l.cuboid(v(0., -0.1, 0.), v(1.5, 0.4, 2.1), LIMESTONE);
    for i in 0..4 {
        let d = 0.08 * i as f32;
        l.cuboid(v(0., -0.1, 1.09 + d), v(1.0, 0.36 - d, 0.1), LIMESTONE);
    }
    l.cuboid(v(0., 0.3, -0.15), v(0.8, 0.75, 1.3), [0.95, 0.89, 0.79]);
    l.cuboid(v(0., 0.3, 0.51), v(0.26, 0.5, 0.02), DARK);
    for i in 0..6 {
        let x = -0.62 + 0.248 * i as f32;
        for z in [-0.92, 0.92] {
            column(l, v(x, 0.3, z), 0.75, 0.055);
        }
    }
    for j in 1..7 {
        let z = -0.92 + 0.263 * j as f32;
        for x in [-0.62, 0.62] {
            column(l, v(x, 0.3, z), 0.75, 0.055);
        }
    }
    l.cuboid(v(0., 1.05, 0.), v(1.45, 0.12, 2.05), MARBLE);
    l.at(
        Transform::from_xyz(0., 1.17, 0.).with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
        |l| {
            l.gable(Vec3::ZERO, v(2.0, 0.36, 1.3), MARBLE);
            l.gable(v(0., 0.05, 0.), v(1.9, 0.36, 1.5), TILE);
        },
    );
    l.frustum(v(0., 1.56, 1.0), 0.05, 0.0, 0.16, [0.95, 0.78, 0.3]);
}

/// A crenellated wall from a to b.
fn wall(l: &mut Lp, a: Vec3, b: Vec3, h: f32, color: Rgb) {
    let d = b - a;
    let len = d.length();
    let t = Transform::from_translation(a).with_rotation(Quat::from_rotation_y(-d.z.atan2(d.x)));
    l.at(t, |l| {
        l.cuboid(v(len / 2., -0.4, 0.), v(len, h + 0.4, 0.14), color);
        let n = (len / 0.16) as usize;
        for i in 0..n {
            let x = (i as f32 + 0.5) * len / n as f32;
            l.cuboid(v(x, h, 0.05), v(0.08, 0.08, 0.05), color);
        }
    });
}

fn tower(l: &mut Lp, p: Vec3, w: f32, h: f32, color: Rgb) {
    l.cuboid(p - Vec3::Y * 0.4, v(w, h + 0.4, w), color);
    l.cuboid(p + Vec3::Y * h, v(w + 0.08, 0.06, w + 0.08), color);
    for sx in [-1.0, 0.0, 1.0] {
        for sz in [-1.0, 0.0, 1.0] {
            if sx != 0.0 || sz != 0.0 {
                let o = v(sx, 0., sz) * w * 0.46;
                l.cuboid(p + o + Vec3::Y * (h + 0.06), v(0.08, 0.09, 0.08), color);
            }
        }
    }
    l.cuboid(p + v(0., h * 0.6, w / 2.), v(0.04, 0.12, 0.02), DARK);
    l.cuboid(p + v(w / 2., h * 0.6, 0.), v(0.02, 0.12, 0.04), DARK);
}

fn gate(l: &mut Lp, p: Vec3, yaw: f32) {
    l.at(
        Transform::from_translation(p).with_rotation(Quat::from_rotation_y(yaw)),
        |l| {
            tower(l, v(-0.3, 0., 0.), 0.28, 0.8, WALL);
            tower(l, v(0.3, 0., 0.), 0.28, 0.8, WALL);
            l.cuboid(v(0., 0.42, 0.), v(0.4, 0.22, 0.2), WALL);
            l.cuboid(v(0., 0., 0.), v(0.34, 0.42, 0.16), DARK);
            l.cuboid(v(0., 0., 0.09), v(0.26, 0.36, 0.02), WOOD);
        },
    );
}

/// One arch of an aqueduct: two piers, the curve, and the channel above.
fn arch(l: &mut Lp, p: Vec3, w: f32, h: f32) {
    let (pier, depth) = (0.14, 0.2);
    l.at(Transform::from_translation(p), |l| {
        for z in [-w / 2., w / 2.] {
            l.cuboid(v(0., -0.6, z), v(depth, h + 0.6, pier), LIMESTONE);
        }
        let r = w / 2. - pier / 2.;
        let top = h + 0.06;
        for i in 0..14 {
            let q = |k: usize| {
                let a = PI * k as f32 / 14.0;
                (-a.cos() * r, h - r + a.sin() * r)
            };
            let ((z0, y0), (z1, y1)) = (q(i), q(i + 1));
            let x = depth / 2.;
            l.hexa(
                [v(-x, y0, z0), v(x, y0, z0), v(x, y1, z1), v(-x, y1, z1)],
                [v(-x, top, z0), v(x, top, z0), v(x, top, z1), v(-x, top, z1)],
                LIMESTONE,
            );
        }
        l.cuboid(v(0., top, 0.), v(depth + 0.06, 0.1, w), WALL);
        l.cuboid(v(0., top + 0.08, 0.), v(0.1, 0.04, w), POOL);
    });
}

/// A half-round theater, open toward +z.
fn theater(l: &mut Lp) {
    for tier in 0..6 {
        let (r0, r1) = (0.36 + 0.12 * tier as f32, 0.48 + 0.12 * tier as f32);
        let h = 0.1 + 0.1 * tier as f32;
        l.arc(
            v(0., -0.2, 0.),
            (r0, r1),
            h + 0.2,
            (PI, TAU),
            if tier % 2 == 0 { MARBLE } else { LIMESTONE },
        );
    }
    l.cuboid(v(0., -0.1, 0.2), v(1.3, 0.2, 0.3), WOOD);
    l.cuboid(v(0., -0.1, 0.38), v(1.5, 0.65, 0.1), LIMESTONE);
    for i in 0..6 {
        column(l, v(-0.55 + 0.22 * i as f32, 0.1, 0.28), 0.42, 0.035);
    }
}

fn caesarea(l: &mut Lp) {
    // Pavement that frays into the surrounding fields.
    l.surface((64, 12), Vec3::Y * -50.0, [0.88, 0.82, 0.70], |u, t| {
        let a = TAU * u;
        let r =
            2.35 + 0.22 * (3.0 * a + 0.5).sin() + 0.14 * (5.0 * a).sin() + 0.08 * (9.0 * a).sin();
        let drop = 0.5 * ((t - 0.94) / 0.06).max(0.0);
        v(-0.15 + r * t * a.cos(), 0.02 - drop, -0.2 + r * t * a.sin())
    });
    // The temple of Augustus and Roma looked out over the harbor.
    l.at(put(-1.1, -0.1, -FRAC_PI_2), temple);
    l.at(put(1.0, 1.1, -0.5), theater);
    for (x, z, yaw, s) in [
        (0.9, -1.9, 0.1, 0.9),
        (0.6, -1.0, 1.6, 0.8),
        (1.6, -1.0, 0.0, 0.8),
        (-0.7, -1.8, 0.0, 0.9),
        (1.5, -0.1, 1.5, 0.7),
        (-1.6, -1.9, 1.5, 0.8),
        (-1.4, 1.5, 0.2, 0.8),
        (-0.4, 1.5, 0.0, 0.75),
    ] {
        villa(l, x, z, yaw, s);
    }
    for (x, z) in [(0.2, -0.9), (0.2, 0.5), (0.15, -1.5), (1.9, -1.7)] {
        l.at(put(x, z, 0.), cypress);
    }
    // Sebastos: the harbor moles and the lighthouse.
    let mut mole = |x: f32, z: f32, w: f32, d: f32| {
        l.cuboid(v(x, -1.6, z), v(w, 1.6, d), [0.80, 0.74, 0.62]);
    };
    mole(-4.1, -2.0, 3.6, 0.45);
    mole(-5.8, -0.9, 0.5, 2.6);
    mole(-3.7, 1.7, 2.6, 0.45);
    for i in 0..9 {
        l.blob(
            v(-6.2, -0.45, -2.2 + 0.35 * i as f32),
            Vec3::splat(0.25),
            [0.66, 0.58, 0.46],
            i,
        );
    }
    for (x, z) in [(-4.6, -2.05), (-3.4, -2.05), (-5.85, -1.4)] {
        l.cuboid(v(x, 0., z), v(0.6, 0.3, 0.3), LIMESTONE);
        l.gable(v(x, 0.3, z), v(0.66, 0.12, 0.38), TILE);
    }
    let p = v(-5.8, 0., 0.2);
    l.cuboid(p, v(0.46, 0.75, 0.46), MARBLE);
    l.cuboid(p + Vec3::Y * 0.75, v(0.54, 0.06, 0.54), LIMESTONE);
    l.frustum(p + Vec3::Y * 0.8, 0.18, 0.14, 0.6, MARBLE);
    l.frustum(p + Vec3::Y * 1.4, 0.2, 0.2, 0.05, LIMESTONE);
    l.frustum(p + Vec3::Y * 1.45, 0.1, 0.0, 0.28, [1.0, 0.65, 0.2]);
    // The aqueduct comes down the coast from the north.
    for i in 0..48 {
        let c = region_pos(RegionId::Caesarea);
        let at = |k: f32| {
            let z = c.z - 2.0 - 0.5 * k;
            (v(aqueduct(z), 0., z) - v(c.x, 0., c.z)) / BUILD
        };
        let (p, q) = (at(i as f32 - 0.5), at(i as f32 + 0.5));
        let mid = (p + q) / 2.0;
        // The channel keeps its level while the ground under it rolls.
        let t = Transform::from_translation(mid)
            .with_rotation(Quat::from_rotation_y((q.x - p.x).atan2(q.z - p.z)));
        let (gx, gz) = (c.x + mid.x * BUILD, c.z + mid.z * BUILD);
        let low = ground(gx, gz).y.min(0.4) - 0.4;
        l.at(t, |l| {
            arch(l, v(0., low * 0.2, 0.), p.distance(q) + 0.03, 0.85)
        });
    }
}

/// Walls around a town, with a tower at each corner and one side broken by a gate.
fn ring_wall(
    l: &mut Lp,
    ring: &[Vec3],
    gate_side: usize,
    gate_yaw: f32,
    h: f32,
    (tower_w, tower_h): (f32, f32),
) {
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if i == gate_side {
            let m = (a + b) / 2.;
            let dir = (b - a).normalize();
            wall(l, a, m - dir * 0.4, h, WALL);
            wall(l, m + dir * 0.4, b, h, WALL);
            gate(l, m, gate_yaw);
        } else {
            wall(l, a, b, h, WALL);
        }
        tower(l, a, tower_w, tower_h, WALL);
    }
}

fn jerusalem(l: &mut Lp) {
    let ring = [
        (-2.0, -1.1),
        (-0.9, -1.9),
        (0.9, -2.0),
        (2.1, -1.5),
        (2.2, 0.5),
        (1.5, 1.7),
        (-0.2, 2.0),
        (-1.8, 1.4),
        (-2.2, 0.2),
    ]
    .map(|(x, z)| v(x, 0., z));
    ring_wall(l, &ring, 6, 0.35, 0.5, (0.36, 0.85));
    // The ruined platform of the Temple.
    l.at(put(1.1, -0.6, 0.08), |l| {
        l.cuboid(v(0., -0.2, 0.), v(1.5, 0.62, 1.7), LIMESTONE);
        l.cuboid(v(0., 0.42, 0.), v(1.35, 0.03, 1.55), [0.80, 0.72, 0.56]);
        l.cuboid(v(0., 0.44, -0.1), v(0.7, 0.07, 0.8), LIMESTONE);
        for i in 0..7 {
            let h = [0.5, 0.2, 0.34, 0.1, 0.45, 0.15, 0.28][i];
            l.frustum(
                v(-0.58, 0.44, -0.66 + 0.22 * i as f32),
                0.05,
                0.045,
                h,
                MARBLE,
            );
        }
        for k in 0..14 {
            let (a, b) = (hash(k) - 0.5, hash(k + 50) - 0.5);
            l.blob(
                v(a * 1.0, 0.5, b * 1.1),
                Vec3::splat(0.05 + 0.06 * hash(k + 9)),
                WALL,
                k,
            );
        }
        l.cuboid(v(0.15, 0.5, -0.35), v(0.5, 0.35, 0.1), LIMESTONE);
        l.cuboid(v(-0.12, 0.5, -0.2), v(0.1, 0.2, 0.35), LIMESTONE);
    });
    // The camp of the Tenth Legion.
    l.at(put(-1.0, -0.5, 0.12), |l| {
        l.cuboid(v(0., -0.1, 0.), v(0.8, 0.45, 0.6), MARBLE);
        l.gable(v(0., 0.35, 0.), v(0.9, 0.24, 0.75), TILE);
        for i in 0..4 {
            column(l, v(-0.3 + 0.2 * i as f32, 0., 0.42), 0.35, 0.03);
        }
        for i in 0..4 {
            for j in 0..2 {
                let p = v(-0.7 + 0.36 * i as f32, 0., 0.75 + 0.36 * j as f32);
                l.gable(p, v(0.26, 0.2, 0.28), LEATHER);
                l.cuboid(p + v(0.13, 0., 0.), v(0.01, 0.1, 0.07), DARK);
            }
        }
    });
    column(l, v(0.1, 0., 1.0), 1.1, 0.08);
    l.cuboid(v(0.1, 1.1, 1.0), v(0.1, 0.2, 0.08), [0.9, 0.72, 0.3]);
    for (x, z, yaw, s) in [
        (0.7, 1.2, 0.3, 0.75),
        (1.3, 0.8, 1.2, 0.75),
        (-0.1, -1.4, 0.2, 0.7),
        (-1.5, 0.5, 1.5, 0.7),
    ] {
        house(l, x, z, yaw, s, LIMESTONE);
    }
    for (x, z) in [(0.15, -0.6), (0.2, 0.2), (1.7, 1.1)] {
        l.at(put(x, z, 0.), cypress);
    }
    // The Mount of Olives.
    for i in 0..10 {
        l.at(
            put(2.7 + 0.9 * hash(i), -2.3 + 4.2 * hash(i + 33), 0.),
            |l| olive(l, i),
        );
    }
}

fn betar(l: &mut Lp) {
    // Stepped farming terraces held by dry-stone walls.
    for (r, y, h) in [(2.35, -0.2, 0.45), (1.95, 0.25, 0.3), (1.55, 0.55, 0.3)] {
        l.frustum(v(0., y, 0.), r, r - 0.06, h, [0.78, 0.67, 0.48]);
        l.frustum(
            v(0., y + h, 0.),
            r - 0.08,
            r - 0.12,
            0.02,
            [0.54, 0.66, 0.28],
        );
    }
    for i in 0..26 {
        let (r, y) = if i % 2 == 0 {
            (2.12, 0.25)
        } else {
            (1.73, 0.55)
        };
        let a = TAU * i as f32 / 26.0 + 0.1;
        let t = put(a.cos() * r, a.sin() * r, a).with_scale(Vec3::splat(0.7));
        let t = Transform {
            translation: t.translation + Vec3::Y * y,
            ..t
        };
        l.at(t, |l| if i % 5 == 0 { cypress(l) } else { olive(l, i) });
    }
    l.at(Transform::from_xyz(0., 0.85, 0.), |l| {
        let p = |i: usize| {
            let a = TAU * i as f32 / 8.0 + 0.39;
            v(a.cos() * 1.32, 0., a.sin() * 1.32)
        };
        ring_wall(
            l,
            &std::array::from_fn::<_, 8, _>(p),
            1,
            0.0,
            0.45,
            (0.32, 0.75),
        );
        // The keep.
        l.cuboid(v(-0.1, 0., -0.45), v(0.8, 0.75, 0.55), LIMESTONE);
        tower(l, v(-0.5, 0., -0.5), 0.36, 1.35, LIMESTONE);
        l.cuboid(v(0.05, 0., -0.17), v(0.16, 0.3, 0.02), DARK);
        for (x, z, yaw, s) in [
            (0.6, -0.1, 1.4, 0.65),
            (0.45, 0.5, 0.2, 0.6),
            (-0.5, 0.35, 0.1, 0.65),
            (-0.75, -0.0, 1.5, 0.5),
        ] {
            house(l, x, z, yaw, s, MUDBRICK);
        }
    });
}

fn shephelah(l: &mut Lp) {
    for (x, z, yaw, s) in [
        (0.1, -0.3, 0.1, 1.0),
        (0.9, -0.5, 0.4, 0.85),
        (-0.6, 0.2, 1.5, 0.9),
        (0.3, 0.6, -0.2, 0.9),
        (1.1, 0.4, 1.3, 0.8),
        (-0.3, -1.1, 0.2, 0.8),
        (0.7, -1.4, 0.0, 0.75),
    ] {
        house(l, x, z, yaw, s, if s > 0.85 { LIMESTONE } else { MUDBRICK });
    }
    // Vineyard and barley.
    for i in 0..9u32 {
        for j in 0..5u32 {
            let k = i * 9 + j;
            // Rows that follow the slope, with gaps where vines have died.
            let a = 3.35 + 0.1 * i as f32 + 0.03 * hash(k);
            let r = 1.75 + 0.24 * j as f32 + 0.06 * hash(k + 70);
            if hash(k + 30) < 0.12 || (j == 4 && i < 2) {
                continue;
            }
            let p = v(a.cos() * r + 0.1, 0.07, a.sin() * r - 0.2);
            l.blob(p, v(0.11, 0.1, 0.11), [0.36, 0.58, 0.22], k);
        }
    }
    for i in 0..7u32 {
        let c = if i % 2 == 0 {
            [0.95, 0.80, 0.36]
        } else {
            [0.88, 0.71, 0.28]
        };
        let r = 1.35 + 0.17 * i as f32;
        let (a0, a1) = (2.2 + 0.16 * hash(i + 5), 2.85 + 0.2 * hash(i + 11));
        l.arc(v(-0.1, -0.1, 0.), (r, r + 0.17), 0.17, (a0, a1), c);
    }
    // Olive press.
    l.frustum(v(-0.75, 0., -0.6), 0.22, 0.22, 0.12, LIMESTONE);
    l.at(
        Transform::from_xyz(-0.75, 0.22, -0.6).with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
        |l| l.frustum(v(0., -0.06, 0.), 0.13, 0.13, 0.12, WALL),
    );
    // Chalk hills with the mouths of the hiding complexes.
    for (x, z, s, seed) in [
        (2.1, -1.4, 0.8, 3),
        (1.8, -2.2, 0.6, 8),
        (2.5, -0.6, 0.5, 5),
    ] {
        l.blob(
            v(x, 0.05, z),
            v(1.0, 0.75, 0.9) * s,
            [0.92, 0.86, 0.70],
            seed,
        );
        l.cuboid(
            v(x - 0.3 * s, 0., z + 0.84 * s),
            v(0.24, 0.26, 0.1) * s,
            DARK,
        );
    }
    // A columbarium tower for doves.
    l.frustum(v(1.5, 0., 1.3), 0.26, 0.23, 0.75, LIMESTONE);
    for i in 0..9 {
        let a = TAU * (i as f32 + 0.5) / 9.0;
        for y in [0.3, 0.48] {
            l.cuboid(
                v(1.5 + a.cos() * 0.235, y, 1.3 + a.sin() * 0.235),
                v(0.06, 0.06, 0.06),
                DARK,
            );
        }
    }
    for i in 0..8 {
        let a = 0.8 * i as f32;
        l.at(put(a.cos() * 2.5 + 0.4, -a.sin() * 2.2 - 0.6, a), |l| {
            if i % 3 == 0 { cypress(l) } else { olive(l, i) }
        });
    }
}

fn herodium(l: &mut Lp) {
    let sand = [0.86, 0.66, 0.37];
    l.lathe(
        Vec3::ZERO,
        &[
            (2.75, -0.35),
            (2.35, -0.02),
            (2.0, 0.42),
            (1.7, 0.82),
            (1.35, 1.33),
            (1.12, 1.72),
            (0.95, 1.87),
            (0.0, 1.88),
        ],
        sand,
    );
    l.at(Transform::from_xyz(0., 1.85, 0.), |l| {
        // A round double wall with four towers, the eastern one a full keep.
        l.arc(Vec3::ZERO, (0.82, 1.0), 0.55, (0.0, TAU), LIMESTONE);
        l.frustum(v(0.92, -0.1, 0.), 0.36, 0.34, 1.35, LIMESTONE);
        l.frustum(v(0.92, 1.25, 0.), 0.4, 0.4, 0.08, WALL);
        l.frustum(v(0.92, 1.33, 0.), 0.4, 0.0, 0.3, TILE);
        for a in [FRAC_PI_2, PI, -FRAC_PI_2] {
            let p = v(a.cos() * 0.95, -0.1, a.sin() * 0.95);
            l.frustum(p, 0.27, 0.25, 0.95, LIMESTONE);
            l.frustum(p + Vec3::Y * 0.95, 0.3, 0.3, 0.07, WALL);
        }
        // The garden court.
        l.frustum(v(0., 0.02, 0.), 0.8, 0.8, 0.06, [0.50, 0.64, 0.28]);
        for i in 0..8 {
            let a = TAU * i as f32 / 8.0;
            column(l, v(a.cos() * 0.58, 0.08, a.sin() * 0.58), 0.35, 0.03);
        }
        l.at(Transform::from_xyz(0.1, 0.08, 0.1), cypress);
    });
    // The steep stairway.
    for i in 0..16 {
        let t = i as f32 / 15.0;
        let (a, r, y) = (1.15f32, 2.35 - 1.3 * t, 0.0 + 1.85 * t);
        l.at(put(a.cos() * r, a.sin() * r, -a), |l| {
            l.cuboid(v(0., y - 0.45, 0.), v(0.2, 0.5, 0.3), MARBLE)
        });
    }
    // Lower Herodium: the great pool with its round pavilion.
    l.at(Transform::from_xyz(-3.0, 0., -1.0), |l| {
        l.cuboid(v(0., -0.3, 0.), v(1.5, 0.36, 1.1), LIMESTONE);
        l.cuboid(v(0., 0.02, 0.), v(1.25, 0.06, 0.85), POOL);
        l.frustum(v(0., 0., 0.), 0.22, 0.22, 0.14, MARBLE);
        for i in 0..6 {
            let a = TAU * i as f32 / 6.0;
            column(l, v(a.cos() * 0.17, 0.14, a.sin() * 0.17), 0.3, 0.025);
        }
        l.frustum(v(0., 0.44, 0.), 0.25, 0.0, 0.2, TILE);
        for (x, z) in [(-0.85, 0.6), (0.85, 0.6), (-0.85, -0.6), (0.85, -0.6)] {
            l.at(put(x, z, 0.), |l| palm(l, 4));
        }
    });
}

fn ein_gedi(l: &mut Lp) {
    // The cliff and its waterfall.
    let cliff = [0.74, 0.54, 0.36];
    for (x, z, w, h, d) in [
        (-1.9, -2.2, 1.3, 2.3, 1.2),
        (-0.9, -2.5, 1.0, 1.9, 1.0),
        (-2.6, -1.1, 1.1, 1.9, 1.2),
        (0.1, -2.7, 1.1, 1.3, 0.9),
        (-2.8, 0.0, 0.9, 1.2, 1.0),
    ] {
        l.at(put(x, z, x * 2.0), |l| {
            l.boulder(
                v(0., h * 0.3, 0.),
                v(w * 0.56, h * 0.7, d * 0.56),
                4.0,
                cliff,
                1,
            );
        });
    }
    l.surface((16, 6), v(-1.1, -2., -4.), [0.75, 0.92, 0.97], |t, w| {
        let w = 2.0 * w - 1.0;
        let x = -1.15 + w * (0.13 + 0.07 * t);
        v(x, 1.75 - 1.75 * t * t, -2.0 + 0.8 * t.sqrt() - 0.06 * w * w)
    });
    l.frustum(v(-1.05, -0.02, -0.95), 0.5, 0.48, 0.05, POOL);
    for k in 0..9 {
        let a = TAU * k as f32 / 9.0;
        l.blob(
            v(-1.05 + a.cos() * 0.54, 0., -0.95 + a.sin() * 0.54),
            Vec3::splat(0.12),
            cliff,
            k,
        );
    }
    // A stream down to the Dead Sea.
    l.surface((30, 2), Vec3::Y * -50.0, POOL, |t, w| {
        let bend = 0.12 * (t * 9.0).sin();
        v(
            -0.7 + 2.5 * t,
            0.035,
            -0.85 + 0.45 * t + bend + 0.17 * (w - 0.5),
        )
    });
    // The synagogue.
    l.at(put(0.2, 0.5, 0.15), |l| {
        l.cuboid(v(0., -0.1, 0.), v(1.0, 0.6, 0.7), LIMESTONE);
        l.gable(v(0., 0.5, 0.), v(1.1, 0.22, 0.85), [0.83, 0.62, 0.38]);
        for k in [-0.3, 0.0, 0.3] {
            l.cuboid(v(k, 0., 0.36), v(0.14, 0.32, 0.02), DARK);
        }
    });
    for (x, z, yaw, s) in [
        (-0.9, 0.5, 0.3, 0.8),
        (-0.4, 1.4, 0.1, 0.7),
        (1.2, -0.2, 1.4, 0.7),
        (0.9, 1.4, -0.2, 0.7),
    ] {
        house(l, x, z, yaw, s, MUDBRICK);
    }
    // Balsam terraces.
    for i in 0..7u32 {
        for j in 0..3u32 {
            let k = i * 5 + j;
            let a = 2.15 + 0.11 * i as f32 + 0.04 * hash(k);
            let r = 1.6 + 0.26 * j as f32 + 0.05 * hash(k + 20);
            l.blob(
                v(a.cos() * r, 0.06, a.sin() * r),
                Vec3::splat(0.07 + 0.03 * hash(k + 40)),
                [0.40, 0.62, 0.30],
                k,
            );
        }
    }
    for i in 0..20 {
        let a = hash(i) * TAU;
        let r = 1.2 + 1.2 * hash(i + 40);
        let (x, z) = (a.cos() * r * 0.8 + 0.3, a.sin() * r * 0.8 - 0.1);
        if z > 1.7 {
            continue;
        }
        let t = put(x, z, a).with_scale(Vec3::splat(0.8 + 0.4 * hash(i + 80)));
        l.at(t, |l| if i % 5 == 0 { bush(l, i) } else { palm(l, i) });
    }
    l.at(put(2.0, 1.4, 0.), |l| rocks(l, 2));
}

/// Upper and lower Beth Horon on the road, and a Roman road station between.
fn beth_horon(l: &mut Lp) {
    // The road climbs from the lower village (west) to the upper one (east).
    for (x, z, yaw, s, color) in [
        (-2.3, 0.6, 0.2, 0.7, MUDBRICK),
        (-2.9, -0.3, -0.3, 0.6, MUDBRICK),
        (-1.7, -0.5, 0.5, 0.65, LIMESTONE),
        (2.0, -0.6, 0.1, 0.7, LIMESTONE),
        (2.7, 0.3, -0.4, 0.65, LIMESTONE),
        (2.2, 0.9, 0.9, 0.6, MUDBRICK),
    ] {
        house(l, x, z, yaw, s, color);
    }
    // The station: a small walled yard with a watchtower over the road.
    let h = 0.5;
    for (a, b) in [
        (v(-0.6, 0., -1.0), v(0.6, 0., -1.0)),
        (v(0.6, 0., -1.0), v(0.6, 0., -2.0)),
        (v(0.6, 0., -2.0), v(-0.6, 0., -2.0)),
        (v(-0.6, 0., -2.0), v(-0.6, 0., -1.0)),
    ] {
        wall(l, a, b, h, WALL);
    }
    tower(l, v(-0.6, 0., -1.0), 0.42, 1.5, WALL);
    l.cuboid(v(0.15, 0., -1.5), v(0.5, 0.35, 0.4), TILE);
    // Scrub on the slopes.
    for k in 0..7u32 {
        let x = -2.6 + 0.85 * k as f32;
        let z = if k % 2 == 0 { 2.0 } else { -2.6 };
        l.at(Transform::from_xyz(x, 0., z), |l| bush(l, k + 60));
    }
}
