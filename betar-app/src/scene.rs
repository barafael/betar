//! Land, sea, buildings, ships and light.

use crate::air::{self, AirMaterial, Kind, Paint};
use crate::lowpoly::Lp;
use crate::{buildings, terrain};
use betar_rules::RegionId;
use bevy::{
    asset::RenderAssetUsages,
    light::{CascadeShadowConfigBuilder, GlobalAmbientLight},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::PI;

pub const HAZE: Color = Color::srgb(0.74, 0.73, 0.69);

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(HAZE))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.84, 0.85, 0.90),
                brightness: 420.0,
                ..default()
            })
            .add_systems(Startup, setup)
            .add_systems(Update, bob);
    }
}

#[derive(Component)]
struct Ship {
    yaw: f32,
    /// Northward, or 0 at anchor.
    speed: f32,
    /// How far from the coast it sails.
    off: f32,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AirMaterial>>,
    paint: Res<Paint>,
    clean: Res<air::Clean>,
    old_map: Res<air::OldMap>,
) {
    commands.spawn((
        DirectionalLight {
            illuminance: 11_500.0,
            color: Color::srgb(1.0, 0.93, 0.80),
            shadow_maps_enabled: true,
            // Keeps jagged edges off the smooth dunes.
            shadow_normal_bias: 3.0,
            ..default()
        },
        CascadeShadowConfigBuilder {
            first_cascade_far_bound: 28.0,
            maximum_distance: 130.0,
            ..default()
        }
        .build(),
        // Late afternoon light from over the sea.
        Transform::from_translation(terrain::SUN).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let land = terrain::meshes().into_iter();
    for mesh in land.chain([terrain::roads_mesh()]) {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(paint.0.clone()),
            bevy::light::NotShadowCaster,
        ));
    }
    // Closer than this, plants and rocks show all their detail.
    const NEAR: f32 = 34.0;
    for tile in terrain::scatter() {
        for (mesh, from, to) in [(tile.fine, 0.0, NEAR), (tile.coarse, NEAR, f32::MAX)] {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(paint.0.clone()),
                Transform::from_translation(tile.center),
                bevy::camera::visibility::VisibilityRange::abrupt(from, to),
            ));
        }
    }
    for r in RegionId::ALL {
        commands.spawn((
            Mesh3d(meshes.add(buildings::mesh(r))),
            MeshMaterial3d(paint.0.clone()),
            Transform::from_translation(terrain::region_pos(r))
                .with_scale(Vec3::splat(terrain::BUILD)),
        ));
    }
    for (n, c) in terrain::villages().into_iter().enumerate() {
        commands.spawn((
            Mesh3d(meshes.add(buildings::village(c, n as u32))),
            MeshMaterial3d(paint.0.clone()),
        ));
    }

    let water = materials.add(air::material(
        Kind::Water,
        &old_map,
        StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.25,
            reflectance: 0.4,
            ..default()
        },
    ));
    let river = materials.add(air::material(
        Kind::River,
        &old_map,
        StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.25,
            reflectance: 0.4,
            ..default()
        },
    ));
    commands.spawn((
        Mesh3d(meshes.add(terrain::jordan_mesh())),
        MeshMaterial3d(river),
        bevy::light::NotShadowCaster,
    ));
    let med = sea((-104.0, 0.0), (-122.0, 66.0), 1.2, SWELL, |x, z| {
        let offshore = -terrain::inland(x, z);
        let t = (offshore / 13.0).clamp(0.0, 1.0);
        let color = Color::srgba(
            0.30 - 0.20 * t,
            0.46 - 0.24 * t,
            0.46 - 0.16 * t,
            0.62 + 0.38 * t,
        );
        (color, offshore)
    });
    let calm = |_: f32, _: f32| (Color::srgba(0.30, 0.40, 0.40, 0.85), CALM);
    let salt = sea((22.0, 50.0), (-18.0, 52.0), 1.5, 0.02, calm);
    let g = terrain::galilee_pos();
    let (xs, zs) = ((g.x - 7.5, g.x + 7.5), (g.y - 11.0, g.y + 11.0));
    let lake = sea(xs, zs, 1.5, 0.02, calm);
    let waters = [
        (med, 0.0),
        (salt, terrain::DEAD_SEA_LEVEL),
        (lake, terrain::jordan_level(g.y)),
    ];
    for (mesh, level) in waters {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(water.clone()),
            Transform::from_xyz(0.0, level, 0.0),
            bevy::light::NotShadowCaster,
        ));
    }

    let ship = meshes.add(ship_mesh());
    let mut launch = |x: f32, z: f32, ship_: Ship| {
        commands.spawn((
            Mesh3d(ship.clone()),
            MeshMaterial3d(clean.0.clone()),
            Transform::from_xyz(x, 0.0, z).with_scale(Vec3::splat(terrain::BUILD)),
            ship_,
        ));
    };
    for (x, z, yaw) in [(-30.4, -20.3, 0.9), (-45.0, 1.0, 2.2)] {
        launch(
            x,
            z,
            Ship {
                yaw,
                speed: 0.0,
                off: 0.0,
            },
        );
    }
    for (off, z, speed) in [(13.0, -8.0, 0.22), (20.0, -2.0, 0.18), (16.0, -45.0, -0.2)] {
        let x = terrain::coast(z) - off;
        launch(
            x,
            z,
            Ship {
                yaw: 0.0,
                speed,
                off,
            },
        );
    }
}

/// How high the sea swells.
const SWELL: f32 = 0.09;
/// What lakes have for a distance offshore: too far for any breakers.
const CALM: f32 = 999.0;

/// A sheet of water for the shader to wave. Its uv holds how far offshore each
/// point lies, for the breakers, and how high the swell runs; its second uv,
/// which way is out to sea. `look` gives the color and the distance offshore.
fn sea(
    (x0, x1): (f32, f32),
    (z0, z1): (f32, f32),
    step: f32,
    swell: f32,
    look: impl Fn(f32, f32) -> (Color, f32),
) -> Mesh {
    let (nx, nz) = (((x1 - x0) / step) as u32, ((z1 - z0) / step) as u32);
    let mut flat = vec![];
    let mut colors = vec![];
    let mut uvs = vec![];
    let mut seaward = vec![];
    for i in 0..=nx {
        for j in 0..=nz {
            let (x, z) = (x0 + i as f32 * step, z0 + j as f32 * step);
            flat.push(Vec3::new(x, 0.0, z));
            let (color, offshore) = look(x, z);
            colors.push(color.to_linear().to_f32_array());
            uvs.push([offshore, swell]);
            let h = 0.5;
            let out = -Vec2::new(
                terrain::inland(x + h, z) - terrain::inland(x - h, z),
                terrain::inland(x, z + h) - terrain::inland(x, z - h),
            );
            seaward.push(out.normalize_or(Vec2::NEG_X).to_array());
        }
    }
    let mut idx = vec![];
    for i in 0..nx {
        for j in 0..nz {
            let a = i * (nz + 1) + j;
            let b = a + nz + 1;
            let p = flat[a as usize];
            if terrain::inside(p.x, p.z) > -2.0 {
                idx.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }
    let positions: Vec<[f32; 3]> = flat.iter().map(Vec3::to_array).collect();
    let normals = vec![[0.0, 1.0, 0.0]; flat.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, seaward)
    .with_inserted_indices(Indices::U32(idx))
}

fn bob(time: Res<Time>, mut ships: Query<(&Ship, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    for (ship, mut tf) in &mut ships {
        let mut yaw = ship.yaw;
        if ship.speed != 0.0 {
            // Follow the trend of the coast, and come back around through the mist.
            let mut z = tf.translation.z - ship.speed * time.delta_secs();
            if !(-88.0..2.0).contains(&z) {
                z = if z < 0.0 { 2.0 } else { -88.0 };
            }
            let x = |z: f32| {
                (-3..=3)
                    .map(|k| terrain::coast(z + 5.0 * k as f32))
                    .sum::<f32>()
                    / 7.0
                    - ship.off
            };
            tf.translation.x = x(z);
            tf.translation.z = z;
            let step = -ship.speed.signum();
            yaw = (-step).atan2((x(z + step) - x(z)) * 1.0);
        }
        let p = tf.translation;
        tf.translation.y = SWELL * air::swell(p.x, p.z, t);
        tf.rotation = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(0.06 * (t * 0.5 + p.x).sin())
            * Quat::from_rotation_z(0.04 * (t * 0.4 + p.z).sin());
    }
}

/// A Roman merchantman.
fn ship_mesh() -> Mesh {
    let mut l = Lp::default();
    let v = Vec3::new;
    let wood = [0.38, 0.29, 0.21];
    // The hull swells amidships and sweeps up to bow and stern.
    let wide = |x: f32| 0.23 * (1.0 - x * x).max(0.0).sqrt();
    let rail = |x: f32| 0.15 + 0.22 * x.powi(4);
    let hull = |u: f32, t: f32| {
        let x = 2.0 * u - 1.0;
        let (sin, cos) = (PI * t).sin_cos();
        v(
            0.95 * x,
            rail(x) - 0.3 * sin * (1.0 - 0.5 * x * x),
            -cos * wide(x),
        )
    };
    l.surface((24, 12), v(0., 0.3, 0.), wood, hull);
    l.surface((24, 1), v(0., -1., 0.), [0.48, 0.38, 0.28], |u, t| {
        let x = 2.0 * u - 1.0;
        v(0.95 * x, rail(x) - 0.01, wide(x) * (2.0 * t - 1.0))
    });
    l.cuboid(v(-0.4, 0.14, 0.0), v(0.25, 0.14, 0.24), [0.55, 0.44, 0.32]);
    l.frustum(v(0.05, 0.1, 0.0), 0.03, 0.02, 1.0, wood);
    l.cuboid(v(0.05, 1.0, 0.0), v(0.03, 0.03, 0.8), wood);
    // A sail bellied by the wind, with a red stripe.
    let sail = |t: f32, y: f32| {
        let belly = 0.16 * (PI * t).sin() * (PI * (0.1 + 0.8 * y)).sin();
        v(
            0.08 + belly,
            0.38 + 0.62 * y,
            (2.0 * t - 1.0) * (0.34 + 0.04 * y),
        )
    };
    let far = Vec3::X * 50.0;
    let cream = [0.78, 0.74, 0.65];
    for (y0, y1, c) in [
        (0.0, 0.4, cream),
        (0.4, 0.62, [0.52, 0.18, 0.14]),
        (0.62, 1.0, cream),
    ] {
        l.cloth((12, 4), far, c, |t, y| sail(t, y0 + (y1 - y0) * y));
    }
    l.build()
}
