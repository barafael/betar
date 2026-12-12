//! Builds vertex-colored meshes out of simple solids. Curved surfaces get smooth
//! normals, flat walls stay crisp, and each solid has one even shade.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub type Rgb = [f32; 3];

/// A mesh of triangles lying flat, facing up, to which colors or uvs can be
/// added.
pub fn flat_mesh(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// The most a blob may be subdivided.
const MOST_DETAIL: u32 = 11;

/// The points and triangles of a unit sphere subdivided `detail` times, made
/// once for each.
fn unit_sphere(detail: u32) -> &'static (Vec<Vec3>, Vec<u32>) {
    static SPHERES: [OnceLock<(Vec<Vec3>, Vec<u32>)>; MOST_DETAIL as usize + 1] =
        [const { OnceLock::new() }; MOST_DETAIL as usize + 1];
    SPHERES[detail as usize].get_or_init(|| {
        let ico = Sphere::new(1.0)
            .mesh()
            .ico(detail)
            .expect("few subdivisions");
        let points = match ico.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => {
                v.iter().map(|&p| Vec3::from(p).normalize()).collect()
            }
            _ => vec![],
        };
        let idx = ico.indices().expect("indexed").iter().map(|i| i as u32);
        (points, idx.collect())
    })
}

/// A cheap repeatable pseudo-random number in 0..1.
pub fn hash(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995;
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

pub struct Lp {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    xf: Mat4,
    /// What `xf` does to normals.
    turn: Mat3,
    /// The last color asked for, and the same in linear space.
    tint: (Rgb, Rgb),
    /// How much the brightness varies from one solid to the next.
    grain: f32,
    /// Save triangles, for something seen only from afar.
    pub coarse: bool,
    /// The most that any blob may be subdivided.
    pub most_detail: u32,
    /// How many solids have been built.
    solids: u32,
    /// How much the wind moves a point, growing along this direction. The shader
    /// reads it from what would be the color's alpha.
    sway: Vec3,
}

impl Default for Lp {
    fn default() -> Self {
        Self {
            pos: vec![],
            nor: vec![],
            col: vec![],
            idx: vec![],
            xf: Mat4::IDENTITY,
            turn: Mat3::IDENTITY,
            tint: ([0.0; 3], [0.0; 3]),
            grain: 0.07,
            coarse: false,
            most_detail: MOST_DETAIL,
            solids: 0,
            sway: Vec3::ZERO,
        }
    }
}

impl Lp {
    /// Build inside a moved, rotated or scaled frame.
    pub fn at(&mut self, t: Transform, f: impl FnOnce(&mut Self)) {
        let old = (self.xf, self.turn);
        self.xf = old.0 * t.to_matrix();
        self.turn = Mat3::from_mat4(self.xf).inverse().transpose();
        f(self);
        (self.xf, self.turn) = old;
    }

    /// Build something that bends in the wind, ever more along `sway`.
    pub fn swaying(&mut self, sway: Vec3, f: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.sway, sway);
        f(self);
        self.sway = old;
    }

    /// The color of the next solid: its own slight variation.
    fn shade(&mut self, color: Rgb) -> Rgb {
        self.solids += 1;
        let k = 1.0 + (hash(self.solids) - 0.5) * self.grain;
        color.map(|c| c * k)
    }

    pub fn vert(&mut self, p: Vec3, normal: Vec3, color: Rgb) -> u32 {
        if self.tint.0 != color {
            let l = Color::srgb(color[0], color[1], color[2]).to_linear();
            self.tint = (color, [l.red, l.green, l.blue]);
        }
        let [red, green, blue] = self.tint.1;
        let n = self.turn * normal;
        self.pos.push(self.xf.transform_point3(p).to_array());
        self.nor.push(n.normalize_or(Vec3::Y).to_array());
        let give = if self.sway == Vec3::ZERO {
            0.0
        } else {
            self.sway.dot(p).max(0.0).powf(1.5).min(0.9)
        };
        self.col.push([red, green, blue, 1.0 - give]);
        self.pos.len() as u32 - 1
    }

    /// A triangle wound to face the way its normals point.
    pub fn face(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.pos[i as usize]);
        let n = |i: u32| Vec3::from(self.nor[i as usize]);
        let cross = (p(b) - p(a)).cross(p(c) - p(a));
        if cross.length_squared() < 1e-14 {
            return;
        }
        if cross.dot(n(a) + n(b) + n(c)) >= 0.0 {
            self.idx.extend([a, b, c]);
        } else {
            self.idx.extend([a, c, b]);
        }
    }

    fn flat(&mut self, points: &[Vec3], normal: Vec3, color: Rgb) {
        let v: Vec<u32> = points
            .iter()
            .map(|&p| self.vert(p, normal, color))
            .collect();
        for i in 1..v.len() - 1 {
            self.face(v[0], v[i], v[i + 1]);
        }
    }

    /// A flat side facing away from `center`.
    fn quad_out(&mut self, q: [Vec3; 4], center: Vec3, color: Rgb) {
        let n = (q[2] - q[0]).cross(q[3] - q[1]);
        if n.length_squared() < 1e-12 {
            return;
        }
        let mid = q.iter().sum::<Vec3>() / 4.0;
        let n = n.normalize() * if n.dot(mid - center) < 0.0 { -1.0 } else { 1.0 };
        self.flat(&q, n, color);
    }

    /// A triangle visible from both sides.
    pub fn leaf(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Rgb) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        self.flat(&[a, b, c], n, color);
        self.flat(&[a, b, c], -n, color);
    }

    /// A smooth curved sheet through `f(u, v)` for u and v in 0..1, facing away
    /// from `center`.
    pub fn surface(
        &mut self,
        (nu, nv): (u32, u32),
        center: Vec3,
        color: Rgb,
        f: impl Fn(f32, f32) -> Vec3,
    ) {
        let color = self.shade(color);
        let (nu, nv) = if self.coarse {
            (nu.div_ceil(2), nv.div_ceil(2))
        } else {
            (nu, nv)
        };
        let normal = |u: f32, v: f32| {
            const E: f32 = 0.004;
            // Stay off the edges, where a sheet may pinch to a point.
            let (u, v) = (
                u.clamp(2.0 * E, 1.0 - 2.0 * E),
                v.clamp(2.0 * E, 1.0 - 2.0 * E),
            );
            (f(u + E, v) - f(u - E, v))
                .cross(f(u, v + E) - f(u, v - E))
                .normalize_or(Vec3::Y)
        };
        let flip = if normal(0.37, 0.41).dot(f(0.37, 0.41) - center) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let first = self.pos.len() as u32;
        for i in 0..=nu {
            for j in 0..=nv {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                self.vert(f(u, v), normal(u, v) * flip, color);
            }
        }
        for i in 0..nu {
            for j in 0..nv {
                let a = first + i * (nv + 1) + j;
                let c = a + nv + 1;
                self.face(a, a + 1, c);
                self.face(a + 1, c + 1, c);
            }
        }
    }

    /// A curved sheet visible from both sides; `far` is any point off to one side.
    pub fn cloth(&mut self, n: (u32, u32), far: Vec3, color: Rgb, f: impl Fn(f32, f32) -> Vec3) {
        self.surface(n, far, color, &f);
        self.surface(n, -far, color, &f);
    }

    /// A shape turned around a vertical axis, smooth along its (radius, height)
    /// outline.
    pub fn lathe(&mut self, base: Vec3, outline: &[(f32, f32)], color: Rgb) {
        let last = outline.len() - 1;
        let wide = outline.iter().map(|o| o.0).fold(0.0, f32::max);
        let low = base + Vec3::Y * (outline[0].1 + outline[last].1) / 2.0;
        let at = |i: isize| Vec2::from(outline[i.clamp(0, last as isize) as usize]);
        self.surface((segments(wide), last as u32 * 2), low, color, |u, v| {
            let t = v * last as f32;
            let i = (t as usize).min(last - 1) as isize;
            let t = t - i as f32;
            // Catmull-Rom through the outline.
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let p = 0.5
                * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            let (sin, cos) = (TAU * u).sin_cos();
            base + Vec3::new(cos * p.x.max(0.0), p.y, sin * p.x.max(0.0))
        });
    }

    /// A curved wall from angle `a0` to `a1`, standing on `base`.
    pub fn arc(
        &mut self,
        base: Vec3,
        (r0, r1): (f32, f32),
        h: f32,
        (a0, a1): (f32, f32),
        color: Rgb,
    ) {
        let n = segments(r1);
        let p = |u: f32, r: f32, y: f32| {
            let a = a0 + (a1 - a0) * u;
            base + Vec3::new(a.cos() * r, y, a.sin() * r)
        };
        let mid = p(0.37, (r0 + r1) / 2.0, h / 2.0);
        let color = self.shade(color);
        let grain = std::mem::take(&mut self.grain);
        self.surface((n, 1), mid, color, |u, v| p(u, r1, h * v));
        self.surface((n, 1), mid, color, |u, v| p(u, r0, h * v));
        self.surface((n, 1), mid, color, |u, v| p(u, r0 + (r1 - r0) * v, h));
        for u in [0.0, 1.0] {
            let inside = p(0.5, r1, h / 2.0);
            let q = [p(u, r0, 0.), p(u, r1, 0.), p(u, r1, h), p(u, r0, h)];
            self.quad_out(q, inside, color);
        }
        self.grain = grain;
    }

    /// A convex solid with a bottom and a top quad.
    pub fn hexa(&mut self, bottom: [Vec3; 4], top: [Vec3; 4], color: Rgb) {
        let color = self.shade(color);
        let center = bottom.iter().chain(&top).sum::<Vec3>() / 8.0;
        self.quad_out(bottom, center, color);
        self.quad_out(top, center, color);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad_out([bottom[i], bottom[j], top[j], top[i]], center, color);
        }
    }

    fn rect(base: Vec3, w: f32, d: f32) -> [Vec3; 4] {
        let (w, d) = (w / 2.0, d / 2.0);
        [(-w, -d), (w, -d), (w, d), (-w, d)].map(|(x, z)| base + Vec3::new(x, 0.0, z))
    }

    /// A box standing on `base`.
    pub fn cuboid(&mut self, base: Vec3, size: Vec3, color: Rgb) {
        self.hexa(
            Self::rect(base, size.x, size.z),
            Self::rect(base + Vec3::Y * size.y, size.x, size.z),
            color,
        );
    }

    /// A pitched roof with its ridge along x.
    pub fn gable(&mut self, base: Vec3, size: Vec3, color: Rgb) {
        self.hexa(
            Self::rect(base, size.x, size.z),
            Self::rect(base + Vec3::Y * size.y, size.x, 0.0),
            color,
        );
    }

    /// A round solid standing on `base`; `r1` may be 0 for a cone.
    pub fn frustum(&mut self, base: Vec3, r0: f32, r1: f32, h: f32, color: Rgb) {
        let color = self.shade(color);
        let n = segments(r0.max(r1)) / if self.coarse { 2 } else { 1 };
        let up = Vec3::Y * h;
        let (low, high): (Vec<u32>, Vec<u32>) = (0..=n)
            .map(|i| {
                let (sin, cos) = (TAU * i as f32 / n as f32).sin_cos();
                let out = Vec3::new(cos, 0.0, sin);
                let normal = out * h + Vec3::Y * (r0 - r1);
                (
                    self.vert(base + out * r0, normal, color),
                    self.vert(base + up + out * r1, normal, color),
                )
            })
            .unzip();
        let cap: Vec<u32> = high
            .iter()
            .map(|&i| {
                // Already transformed, so copy rather than place again.
                self.pos.push(self.pos[i as usize]);
                self.col.push(self.col[i as usize]);
                let y = self.turn * Vec3::Y;
                self.nor.push(y.normalize_or(Vec3::Y).to_array());
                self.pos.len() as u32 - 1
            })
            .collect();
        for i in 0..n as usize {
            self.face(low[i], low[i + 1], high[i]);
            self.face(low[i + 1], high[i + 1], high[i]);
            self.face(cap[0], cap[i], cap[i + 1]);
        }
    }

    /// A gently lumpy boulder or leaf ball around `c`.
    pub fn blob(&mut self, c: Vec3, r: Vec3, color: Rgb, seed: u32) {
        self.boulder(c, r, 2.0, color, seed);
    }

    /// A blob that gets boxier, with rounded edges, as `power` rises above 2.
    pub fn boulder(&mut self, c: Vec3, r: Vec3, power: f32, color: Rgb, seed: u32) {
        let color = self.shade(color);
        // Spend triangles only where they would be seen.
        let detail = match r.max_element() * self.xf.x_axis.length() {
            b if self.coarse => u32::from(b > 0.07),
            b if b < 0.07 => 1,
            b if b < 0.22 => 2,
            b if b < 0.5 => 4,
            _ => 11,
        }
        .min(self.most_detail);
        let (points, idx) = unit_sphere(detail);
        let h = |k: u32| hash(seed.wrapping_mul(13).wrapping_add(k)) * TAU;
        let surface = |d: Vec3| {
            let d = d.normalize();
            let a = d.abs();
            let round = (a.x.powf(power) + a.y.powf(power) + a.z.powf(power)).powf(-1.0 / power);
            let lumps = 0.09 * (2.6 * d.x + h(1)).sin()
                + 0.09 * (2.9 * d.z + h(2)).sin()
                + 0.06 * (4.1 * d.y + 2.0 * d.x + h(3)).sin();
            d * r * round * (1.0 + lumps)
        };
        let first = self.pos.len() as u32;
        for &d in points {
            let (s, t) = d.any_orthonormal_pair();
            const E: f32 = 0.02;
            let n = (surface(d + s * E) - surface(d - s * E))
                .cross(surface(d + t * E) - surface(d - t * E));
            let n = if n.dot(d) < 0.0 { -n } else { n };
            self.vert(c + surface(d), n.normalize_or(d), color);
        }
        for t in idx.chunks(3) {
            self.face(first + t[0], first + t[1], first + t[2]);
        }
    }

    pub fn build(self) -> Mesh {
        flat_mesh(self.pos, self.idx)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
    }
}

/// How many sides make a circle of this radius look round.
fn segments(r: f32) -> u32 {
    (10.0 + 45.0 * r).clamp(10.0, 72.0) as u32
}
