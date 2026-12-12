//! Wind and weather: the shader that moves things, and what drifts on the air.

use crate::lowpoly::{Lp, Rgb, hash};
use crate::session::Session;
use crate::terrain;
use betar_rules::RegionId;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

/// A standard material that the wind blows on.
pub type AirMaterial = ExtendedMaterial<StandardMaterial, Air>;

/// What a material is. Each kind compiles its own variant of `air.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Paint,
    Water,
    /// Water that flows along its uv.
    River,
    Cloud,
    Mist,
    Storm,
    OldMap,
    Smoke,
    /// The dust of a fight.
    Dust,
}

impl Kind {
    /// What the shader calls it.
    fn name(self) -> &'static str {
        match self {
            Kind::Paint => "PAINT",
            Kind::Water => "WATER",
            Kind::River => "RIVER",
            Kind::Cloud => "CLOUD",
            Kind::Mist => "MIST",
            Kind::Storm => "STORM",
            Kind::OldMap => "OLD_MAP",
            Kind::Smoke => "SMOKE",
            Kind::Dust => "DUST",
        }
    }
}

#[derive(Clone, ShaderType)]
struct AirUniform {
    clouds: [Vec4; CLOUDS.len()],
    waves: [Vec4; WAVES.len()],
    /// The center (xy) and radius (z) of the world; w is 1 on what moves,
    /// which wears evenly, since noise fixed in the world would crawl over it.
    world: Vec4,
    /// Toward the sun.
    sun: Vec4,
    /// How fast clouds drift (x), how far before they start over (y), and from
    /// where (z).
    drift: Vec4,
    /// Where the war has burned the land, by region: the center (xy), how far
    /// the burning reaches (z), and how deep (w, 0..1).
    scars: [Vec4; RegionId::COUNT],
}

impl AirUniform {
    fn new() -> Self {
        Self {
            clouds: CLOUDS,
            waves: WAVES,
            world: terrain::CENTER.extend(terrain::RADIUS).extend(0.0),
            sun: terrain::SUN.extend(0.0),
            drift: DRIFT.extend(0.0),
            scars: [Vec4::ZERO; RegionId::COUNT],
        }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Kind)]
pub struct Air {
    #[uniform(100)]
    data: AirUniform,
    #[texture(101)]
    #[sampler(102)]
    old_map: Handle<Image>,
    kind: Kind,
}

impl From<&Air> for Kind {
    fn from(air: &Air) -> Kind {
        air.kind
    }
}

const SHADER: &str = "embedded://betar/shaders/air.wesl";

impl MaterialExtension for Air {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let kind = key.bind_group_data;
        // A river is water too.
        let names = match kind {
            Kind::River => &["WATER", "RIVER"][..],
            _ => &[kind.name()][..],
        };
        for &name in names {
            descriptor.vertex.shader_defs.push(name.into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push(name.into());
            }
        }
        // Only the far sides cast shadows. The near sides then never shadow
        // themselves, which would trace every triangle where the light grazes.
        if descriptor.label.as_deref() == Some("prepass_pipeline") {
            descriptor.primitive.cull_mode = Some(Face::Front);
        }
        Ok(())
    }
}

/// The old map that the country fades into.
#[derive(Resource, Clone)]
pub struct OldMap(pub Handle<Image>);

pub fn material(kind: Kind, old_map: &OldMap, base: StandardMaterial) -> AirMaterial {
    ExtendedMaterial {
        base,
        extension: Air {
            data: AirUniform::new(),
            old_map: old_map.0.clone(),
            kind,
        },
    }
}

/// Something see-through; a higher `bias` draws later.
fn haze(kind: Kind, old_map: &OldMap, bias: f32) -> AirMaterial {
    material(
        kind,
        old_map,
        StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            depth_bias: bias,
            ..default()
        },
    )
}

/// Where clouds start (xyz) and how big they are (w).
const CLOUDS: [Vec4; 6] = [
    Vec4::new(8.0, 14.0, -34.0, 6.5),
    Vec4::new(38.0, 15.5, 22.0, 5.5),
    Vec4::new(70.0, 13.5, -6.0, 5.0),
    Vec4::new(98.0, 15.0, -58.0, 7.0),
    Vec4::new(124.0, 14.5, 36.0, 6.0),
    Vec4::new(150.0, 16.0, -22.0, 5.5),
];

/// See [`AirUniform::drift`].
const DRIFT: Vec3 = Vec3::new(0.4, 170.0, -90.0);

/// The waves of the sea: how high (x), how tight along x and z (yz), how fast (w).
const WAVES: [Vec4; 5] = [
    Vec4::new(0.42, 0.84, 0.31, 0.5),
    Vec4::new(0.26, 0.12, 1.05, -0.36),
    Vec4::new(0.2, 0.9, 0.9, 0.76),
    Vec4::new(0.12, 1.7, -0.6, 1.07),
    Vec4::new(0.09, -0.5, 2.3, -1.22),
];

/// How the water heaves, as in `air.wesl`.
pub fn swell(x: f32, z: f32, time: f32) -> f32 {
    WAVES
        .iter()
        .map(|w| w.x * (w.y * x + w.z * z + w.w * time).sin())
        .sum()
}

/// The same path as in `air.wesl`.
fn cloud_at(c: Vec4, time: f32) -> Vec3 {
    let x = ((c.x + time * DRIFT.x) / DRIFT.y).fract() * DRIFT.y + DRIFT.z;
    Vec3::new(x, c.y, c.z)
}

/// The one matte material for everything with vertex colors that belongs to
/// the land, and so burns with it.
#[derive(Resource)]
pub struct Paint(pub Handle<AirMaterial>);

/// The same, for what only passes over the land: soldiers, ships, birds.
#[derive(Resource)]
pub struct Clean(pub Handle<AirMaterial>);

/// The dust raised by fighting: soft and see-through.
#[derive(Resource)]
pub struct Dust(pub Handle<AirMaterial>);

/// Reads the old map. Must come before any material is made.
fn load_old_map(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = Image::from_buffer(
        include_bytes!("../../assets/map/theatrum-historicum.jpg"),
        bevy::image::ImageType::Extension("jpg"),
        bevy::image::CompressedImageFormats::NONE,
        true,
        bevy::image::ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the old map is a valid image");
    commands.insert_resource(OldMap(images.add(image)));
}

fn make_paint(
    mut commands: Commands,
    mut materials: ResMut<Assets<AirMaterial>>,
    old_map: Res<OldMap>,
) {
    let paint = material(
        Kind::Paint,
        &old_map,
        StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.15,
            ..default()
        },
    );
    let mut clean = paint.clone();
    clean.extension.data.world.w = 1.0;
    commands.insert_resource(Clean(materials.add(clean)));
    commands.insert_resource(Paint(materials.add(paint)));
    commands.insert_resource(Dust(materials.add(haze(Kind::Dust, &old_map, 25.0))));
}

/// How far and how deep the land around each region has burned, from the
/// fighting there: each clash spreads it, and it never grows back.
fn scars_of(clashes: &[RegionId]) -> [Vec4; RegionId::COUNT] {
    RegionId::ALL.map(|r| {
        let n = clashes.iter().filter(|&&c| c == r).count() as f32;
        let c = terrain::region_pos(r).xz();
        let reach = if n > 0.0 {
            (3.0 + 2.0 * n.sqrt()).min(9.0)
        } else {
            0.0
        };
        Vec4::new(c.x, c.y, reach, 1.0 - (-n / 2.5).exp())
    })
}

/// The land burns where there was fighting, a little after the dust settles.
fn burn(
    session: Res<Session>,
    time: Res<Time>,
    paint: Res<Paint>,
    mut materials: ResMut<Assets<AirMaterial>>,
    mut shown: Local<Option<[Vec4; RegionId::COUNT]>>,
) {
    let goal = scars_of(&session.state.clashes);
    let now = shown.get_or_insert(goal);
    // A new game starts unburned at once.
    let fresh = goal.iter().zip(now.iter()).any(|(g, n)| g.w < n.w);
    for (n, g) in now.iter_mut().zip(goal) {
        if fresh {
            *n = g;
        } else {
            n.smooth_nudge(&g, 1.5, time.delta_secs());
            if n.distance(g) < 0.002 {
                *n = g;
            }
        }
    }
    // Only touched when it changes: that sends the material to the GPU again.
    if materials
        .get(&paint.0)
        .is_some_and(|m| m.extension.data.scars != *now)
        && let Some(mut m) = materials.get_mut(&paint.0)
    {
        m.extension.data.scars = *now;
    }
}

pub struct AirPlugin;

impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/air.wesl");
        app.add_plugins(MaterialPlugin::<AirMaterial>::default())
            .add_systems(PreStartup, (load_old_map, make_paint).chain())
            .add_systems(Startup, setup)
            .add_systems(Update, (drift, (fly, beat).chain(), smoke, signal, burn));
    }
}

#[derive(Component)]
struct Cloud(Vec4);

#[derive(Component)]
struct Gull {
    home: Vec3,
    phase: f32,
    /// How far the wings are raised, in radians; below 0 they beat down.
    beat: f32,
}

/// A gull's wing, on the left (-1) or right (1), hinged at its body.
#[derive(Component)]
struct Wing(f32);

#[derive(Component)]
struct Smoke {
    hearth: Vec3,
    phase: f32,
    size: f32,
}

/// Smoke over a place, as thick as the noise there.
#[derive(Component)]
struct Signal(RegionId);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AirMaterial>>,
    old_map: Res<OldMap>,
    clean: Res<Clean>,
) {
    let cloud = materials.add(haze(Kind::Cloud, &old_map, 60.0));
    for (n, c) in CLOUDS.into_iter().enumerate() {
        commands.spawn((
            Mesh3d(meshes.add(cloud_mesh(n as u32, c.w))),
            MeshMaterial3d(cloud.clone()),
            NotShadowCaster,
            Cloud(c),
            Transform::from_translation(cloud_at(c, 0.0)),
        ));
    }

    // Banks of mist lie on the sea in layers.
    let mist = materials.add(haze(Kind::Mist, &old_map, 20.0));
    let mist_mesh = meshes.add(mist_mesh());
    for y in [0.35, 0.75, 1.2] {
        commands.spawn((
            Mesh3d(mist_mesh.clone()),
            MeshMaterial3d(mist.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, y, 0.0),
        ));
    }

    let level = |y: f32| {
        Transform::from_xyz(terrain::CENTER.x, y, terrain::CENTER.y)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
    };
    // Beyond the edge: an old map under a sandstorm.
    let paper = materials.add(material(
        Kind::OldMap,
        &old_map,
        StandardMaterial {
            unlit: true,
            ..default()
        },
    ));
    commands.spawn((
        Mesh3d(meshes.add(surroundings(900.0))),
        MeshMaterial3d(paper),
        NotShadowCaster,
        level(0.0),
    ));
    let storm = materials.add(haze(Kind::Storm, &old_map, 40.0));
    let storm_mesh = meshes.add(surroundings(700.0));
    for y in [0.5, 3.0, 6.0, 10.0] {
        commands.spawn((
            Mesh3d(storm_mesh.clone()),
            MeshMaterial3d(storm.clone()),
            NotShadowCaster,
            level(y),
        ));
    }

    let gull = meshes.add(gull_body());
    let wings = [-1.0, 1.0].map(|s| (s, meshes.add(gull_wing(s))));
    for (f, (x, z)) in [
        (-33.0, -15.0),
        (-30.0, 12.0),
        (-27.0, -50.0),
        (31.0, 32.0),
        (36.0, -74.0),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..5 {
            let k = (f * 10 + i) as u32;
            commands
                .spawn((
                    Mesh3d(gull.clone()),
                    MeshMaterial3d(clean.0.clone()),
                    Transform::default(),
                    Gull {
                        home: Vec3::new(x, 3.0 + 1.5 * hash(k), z),
                        phase: 6.3 * hash(k + 50),
                        beat: 0.0,
                    },
                ))
                .with_children(|g| {
                    for (s, wing) in &wings {
                        g.spawn((
                            Mesh3d(wing.clone()),
                            MeshMaterial3d(clean.0.clone()),
                            Transform::from_xyz(0.0, 0.01, 0.0),
                            Wing(*s),
                        ));
                    }
                });
        }
    }

    let haze = materials.add(haze(Kind::Smoke, &old_map, 30.0));
    let puff = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("few subdivisions"));
    for (n, v) in terrain::villages().into_iter().enumerate().step_by(2) {
        for i in 0..6 {
            commands.spawn((
                Mesh3d(puff.clone()),
                MeshMaterial3d(haze.clone()),
                NotShadowCaster,
                Transform::from_scale(Vec3::ZERO),
                Smoke {
                    hearth: terrain::ground(v.x, v.y) + Vec3::Y * 0.3,
                    phase: i as f32 / 6.0 + 0.13 * n as f32,
                    size: 1.0,
                },
            ));
        }
    }
    for r in RegionId::ALL {
        let c = terrain::region_pos(r).xz() + Vec2::new(-0.6, -1.8) * terrain::BUILD;
        for i in 0..10 {
            commands.spawn((
                Mesh3d(puff.clone()),
                MeshMaterial3d(haze.clone()),
                NotShadowCaster,
                Transform::from_scale(Vec3::ZERO),
                Smoke {
                    hearth: terrain::ground(c.x, c.y) + Vec3::Y * 0.2,
                    phase: i as f32 / 10.0 + 0.37 * r.idx() as f32,
                    size: 0.0,
                },
                Signal(r),
            ));
        }
    }
}

/// A heap of soft lobes with a flat belly.
fn cloud_mesh(seed: u32, size: f32) -> Mesh {
    let mut l = Lp::default();
    l.most_detail = 4;
    for i in 0..9 {
        let h = |k: u32| hash(seed * 97 + i * 11 + k) - 0.5;
        let at = Vec3::new(h(0) * 2.2, 0.0, h(1) * 1.1) * size;
        // Smaller toward the rim.
        let r = size * (0.62 - 0.25 * at.length() / size) * (1.0 + 0.3 * h(2));
        l.blob(
            at + Vec3::Y * r * 0.25,
            Vec3::new(r * 1.25, r * 0.5, r),
            [1.0; 3],
            seed * 9 + i,
        );
    }
    l.build()
}

/// All around the world, but not under it, where nothing of it would be seen.
fn surroundings(reach: f32) -> Mesh {
    Annulus::new(terrain::RADIUS, reach)
        .mesh()
        .resolution(128)
        .build()
}

/// Strips along the coast whose uv.x is the distance offshore.
fn mist_mesh() -> Mesh {
    const OUT: [f32; 5] = [-1.0, 5.0, 15.0, 30.0, 48.0];
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    let rows = 60u32;
    for j in 0..=rows {
        let z = -124.0 + 180.0 * j as f32 / rows as f32;
        for d in OUT {
            pos.push([terrain::coast(z) - d, 0.0, z]);
            uv.push([d, 0.0]);
        }
    }
    let w = OUT.len() as u32;
    for j in 0..rows {
        for i in 0..w - 1 {
            let a = j * w + i;
            idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    let n = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

const GULL_WHITE: Rgb = [0.90, 0.89, 0.86];

fn gull_body() -> Mesh {
    let mut l = Lp::default();
    l.blob(Vec3::ZERO, Vec3::new(0.035, 0.012, 0.10), GULL_WHITE, 1);
    l.build()
}

/// One wing, from its root along the body out to the tip on side `s`.
fn gull_wing(s: f32) -> Mesh {
    let mut l = Lp::default();
    let v = Vec3::new;
    l.leaf(
        v(0.0, 0.0, -0.06),
        v(0.0, 0.0, 0.06),
        v(0.15 * s, 0.05, 0.02),
        GULL_WHITE,
    );
    l.leaf(
        v(0.15 * s, 0.05, 0.02),
        v(0.07 * s, 0.02, -0.05),
        v(0.30 * s, 0.02, -0.06),
        GULL_WHITE,
    );
    l.build()
}

fn drift(time: Res<Time>, mut clouds: Query<(&Cloud, &mut Transform)>) {
    for (c, mut tf) in &mut clouds {
        tf.translation = cloud_at(c.0, time.elapsed_secs_wrapped());
    }
}

/// Gulls wheel around, flapping now and then.
fn fly(time: Res<Time>, mut gulls: Query<(&mut Gull, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    for (mut g, mut tf) in &mut gulls {
        let a = g.phase + t * (0.16 + 0.014 * g.phase);
        let r = 2.0 + 0.4 * g.phase;
        let (sin, cos) = a.sin_cos();
        tf.translation = g.home
            + Vec3::new(
                cos * r * 1.3 + (t * 0.05 + g.phase).sin() * 2.0,
                0.4 * (t * 0.32 + g.phase).sin(),
                sin * r,
            );
        tf.rotation = Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.35);
        // Now and then a few wingbeats between glides.
        let flap = (t * 0.22 + g.phase).sin().max(0.0);
        g.beat = 0.12 + 0.6 * flap * (t * 4.0 + g.phase).sin();
    }
}

/// Wings beat about their roots, which turns their normals with them.
fn beat(gulls: Query<&Gull>, mut wings: Query<(&Wing, &ChildOf, &mut Transform)>) {
    for (wing, of, mut tf) in &mut wings {
        if let Ok(g) = gulls.get(of.parent()) {
            tf.rotation = Quat::from_rotation_z(wing.0 * g.beat);
        }
    }
}

/// Hearth smoke rises, spreads and leans with the wind.
fn smoke(time: Res<Time>, mut puffs: Query<(&Smoke, &mut Transform)>) {
    for (s, mut tf) in &mut puffs {
        let t = (time.elapsed_secs_wrapped() * 0.06 + s.phase).fract();
        let k = s.size.sqrt().max(0.5);
        tf.translation = s.hearth + Vec3::new(1.5 * t * t, 2.4 * t, 0.5 * t * t) * k;
        tf.scale = Vec3::splat((0.07 + 0.36 * t) * (1.0 - t * t * t) * s.size);
    }
}

/// Noisy places smoke, thicker the louder they are.
fn signal(session: Res<Session>, time: Res<Time>, mut puffs: Query<(&Signal, &mut Smoke)>) {
    for (Signal(r), mut s) in &mut puffs {
        let goal = session.state.region(*r).noise as f32 * 1.5;
        s.size.smooth_nudge(&goal, 2.0, time.delta_secs());
    }
}
