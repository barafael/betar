//! Land, sea, buildings, ships and light.

use crate::air::{self, AirMaterial, Kind};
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

pub const HAZE: Color = Color::srgb(0.80, 0.85, 0.86);

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(HAZE))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.86, 0.90, 1.0),
                brightness: 550.0,
                ..default()
            })
            .add_systems(PreStartup, make_paint)
            .add_systems(Startup, setup)
            .add_systems(Update, (wave, bob));
    }
}

/// The one matte material for everything with vertex colors.
#[derive(Resource)]
pub struct Paint(pub Handle<AirMaterial>);

#[derive(Component)]
struct Sea {
    level: f32,
    swell: f32,
    /// The resting points that get waved.
    flat: Vec<Vec3>,
}

#[derive(Component)]
struct Ship {
    yaw: f32,
    /// Northward, or 0 at anchor.
    speed: f32,
    /// How far from the coast it sails.
    off: f32,
}

fn make_paint(mut commands: Commands, mut materials: ResMut<Assets<AirMaterial>>) {
    commands.insert_resource(Paint(materials.add(air::material(
        Kind::Paint,
        StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.15,
            ..default()
        },
    ))));
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AirMaterial>>,
    paint: Res<Paint>,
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

    let land = [terrain::mesh(), terrain::roads_mesh()];
    for mesh in land {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(paint.0.clone()),
            bevy::light::NotShadowCaster,
        ));
    }
    for mesh in terrain::scatter_meshes() {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.0.clone())));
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
        StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.25,
            reflectance: 0.4,
            ..default()
        },
    ));
    commands.spawn((
        Mesh3d(meshes.add(terrain::jordan_mesh())),
        MeshMaterial3d(water.clone()),
        bevy::light::NotShadowCaster,
    ));
    let med = sea((-102.0, -14.0), (-124.0, 70.0), 1.2, |x, z| {
        let t = ((terrain::coast(z) - x) / 13.0).clamp(0.0, 1.0);
        let l = Color::srgb(0.20 - 0.14 * t, 0.72 - 0.34 * t, 0.76 - 0.14 * t).to_linear();
        [l.red, l.green, l.blue, 0.62 + 0.38 * t]
    });
    let inland = |_: f32, _: f32| {
        let l = Color::srgb(0.22, 0.60, 0.68).to_linear();
        [l.red, l.green, l.blue, 0.8]
    };
    let salt = sea((22.0, 50.0), (-18.0, 52.0), 1.5, inland);
    let g = terrain::galilee_pos();
    let lake = sea(
        (g.x - 7.5, g.x + 7.5),
        (g.y - 11.0, g.y + 11.0),
        1.5,
        inland,
    );
    let waters = [
        (med, 0.0, 0.09),
        (salt, terrain::DEAD_SEA_LEVEL, 0.02),
        (lake, terrain::jordan_level(g.y), 0.02),
    ];
    for ((mesh, flat), level, swell) in waters {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(water.clone()),
            Sea { level, swell, flat },
            bevy::light::NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
        ));
    }

    let ship = meshes.add(ship_mesh());
    let mut launch = |x: f32, z: f32, ship_: Ship| {
        commands.spawn((
            Mesh3d(ship.clone()),
            MeshMaterial3d(paint.0.clone()),
            Transform::from_xyz(x, 0.0, z).with_scale(Vec3::splat(terrain::BUILD)),
            ship_,
        ));
    };
    for (x, z, yaw) in [(-30.4, -20.3, 0.9), (-39.0, 12.0, 2.2)] {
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
    for (off, z, speed) in [(13.0, -8.0, 0.5), (20.0, 30.0, 0.4), (16.0, -45.0, -0.45)] {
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

fn sea(
    (x0, x1): (f32, f32),
    (z0, z1): (f32, f32),
    step: f32,
    color: impl Fn(f32, f32) -> [f32; 4],
) -> (Mesh, Vec<Vec3>) {
    let (nx, nz) = (((x1 - x0) / step) as u32, ((z1 - z0) / step) as u32);
    let mut flat = vec![];
    let mut colors = vec![];
    // How far offshore, for the breakers; lakes have none.
    let mut uvs = vec![];
    for i in 0..=nx {
        for j in 0..=nz {
            let (x, z) = (x0 + i as f32 * step, z0 + j as f32 * step);
            flat.push(Vec3::new(x, 0.0, z));
            colors.push(color(x, z));
            let d = if x < 0.0 {
                terrain::coast(z) - x
            } else {
                999.0
            };
            uvs.push([d, 0.0]);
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
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(idx));
    (mesh, flat)
}

fn swell(x: f32, z: f32, t: f32) -> f32 {
    0.5 * (x * 0.9 + t * 1.1).sin()
        + 0.3 * (z * 1.1 - t * 0.8).sin()
        + 0.25 * ((x + z) * 0.9 + t * 1.7).sin()
}

/// The slope of `swell` along x and z.
fn swell_slope(x: f32, z: f32, t: f32) -> (f32, f32) {
    let both = 0.225 * ((x + z) * 0.9 + t * 1.7).cos();
    (
        0.45 * (x * 0.9 + t * 1.1).cos() + both,
        0.33 * (z * 1.1 - t * 0.8).cos() + both,
    )
}

fn wave(time: Res<Time>, seas: Query<(&Sea, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let t = time.elapsed_secs();
    for (sea, handle) in &seas {
        let Some(mut mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let (positions, normals): (Vec<[f32; 3]>, Vec<[f32; 3]>) = sea
            .flat
            .iter()
            .map(|p| {
                let (dx, dz) = swell_slope(p.x, p.z, t);
                (
                    [p.x, sea.level + sea.swell * swell(p.x, p.z, t), p.z],
                    Vec3::new(-dx * sea.swell, 1.0, -dz * sea.swell)
                        .normalize()
                        .to_array(),
                )
            })
            .unzip();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
}

fn bob(time: Res<Time>, mut ships: Query<(&Ship, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (ship, mut tf) in &mut ships {
        let mut yaw = ship.yaw;
        if ship.speed != 0.0 {
            // Follow the trend of the coast, and come back around through the mist.
            let mut z = tf.translation.z - ship.speed * time.delta_secs();
            if !(-100.0..60.0).contains(&z) {
                z = if z < 0.0 { 60.0 } else { -100.0 };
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
        tf.translation.y = 0.09 * swell(p.x, p.z, t);
        tf.rotation = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(0.06 * (t * 1.1 + p.x).sin())
            * Quat::from_rotation_z(0.04 * (t * 0.9 + p.z).sin());
    }
}

/// A Roman merchantman.
fn ship_mesh() -> Mesh {
    let mut l = Lp::default();
    let v = Vec3::new;
    let wood = [0.50, 0.33, 0.18];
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
    l.surface((24, 1), v(0., -1., 0.), [0.60, 0.43, 0.26], |u, t| {
        let x = 2.0 * u - 1.0;
        v(0.95 * x, rail(x) - 0.01, wide(x) * (2.0 * t - 1.0))
    });
    l.cuboid(v(-0.4, 0.14, 0.0), v(0.25, 0.14, 0.24), [0.72, 0.52, 0.3]);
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
    let cream = [0.93, 0.88, 0.76];
    for (y0, y1, c) in [
        (0.0, 0.4, cream),
        (0.4, 0.62, [0.72, 0.18, 0.14]),
        (0.62, 1.0, cream),
    ] {
        l.cloth((12, 4), far, c, |t, y| sail(t, y0 + (y1 - y0) * y));
    }
    l.build()
}
