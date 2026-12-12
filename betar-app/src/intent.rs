//! Where the Romans will march, drawn on the roads while the rebels plan, and
//! where the rebels lie in wait for them.

use crate::session::Session;
use crate::terrain::{height, way};
use betar_rules::{Phase, RegionId, rome};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::Face,
};

pub struct IntentPlugin;

impl Plugin for IntentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, show);
    }
}

/// Red for the chevrons, a pale band under them, and blue for a trap.
#[derive(Resource)]
struct Ink(
    Handle<StandardMaterial>,
    Handle<StandardMaterial>,
    Handle<StandardMaterial>,
);

#[derive(Component)]
struct Arrow;

fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let ink = materials.add(StandardMaterial {
        base_color: Color::srgba(0.66, 0.10, 0.07, 0.9),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None::<Face>,
        // Always over the band.
        depth_bias: 10.0,
        ..default()
    });
    let band = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.93, 0.87, 0.6),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None::<Face>,
        ..default()
    });
    let trap = materials.add(StandardMaterial {
        base_color: Color::srgba(0.16, 0.27, 0.47, 0.75),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None::<Face>,
        ..default()
    });
    commands.insert_resource(Ink(ink, band, trap));
}

/// Leave the ends of a road free for the places themselves.
const SPARE: f32 = 3.0;

/// A band along a road, `wide` to each side and `lift` above the ground,
/// fading in and out at its ends.
fn band(points: &[Vec2], wide: f32, lift: f32) -> Mesh {
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (mut pos, mut colors, mut idx) = (vec![], vec![], vec![]);
    let mut walked = 0.0;
    for (i, &p) in points.iter().enumerate() {
        if i > 0 {
            walked += p.distance(points[i - 1]);
        }
        let ahead = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
        let side = ahead.normalize_or_zero().perp();
        let from_end = (walked - SPARE + 0.6).min(total - SPARE + 0.6 - walked);
        let alpha = (from_end / 1.2).clamp(0.0, 1.0);
        for q in [p + side * wide, p - side * wide] {
            pos.push([q.x, height(q.x, q.y) + lift, q.y]);
            colors.push([1.0, 1.0, 1.0, alpha]);
        }
        if i > 0 {
            let n = 2 * i as u32;
            idx.extend([n - 2, n - 1, n, n - 1, n + 1, n]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(idx))
}

/// Chevrons along a road, on its band.
fn chevrons(points: &[Vec2]) -> Mesh {
    const GAP: f32 = 1.1;
    let (mut pos, mut idx) = (vec![], vec![]);
    let mut walked = 0.0;
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut next = SPARE;
    for w in points.windows(2) {
        let step = w[0].distance(w[1]);
        while next <= walked + step && next < total - SPARE {
            let p = w[0].lerp(w[1], (next - walked) / step);
            let dir = (w[1] - w[0]).normalize();
            let side = dir.perp();
            let at = |q: Vec2| [q.x, height(q.x, q.y) + 0.24, q.y];
            let n = pos.len() as u32;
            pos.extend([
                at(p + dir * 0.32),
                at(p - dir * 0.18 + side * 0.32),
                at(p - dir * 0.02),
                at(p - dir * 0.18 - side * 0.32),
            ]);
            idx.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
            next += GAP;
        }
        walked += step;
    }
    let normals = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(idx))
}

fn show(
    session: Res<Session>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    ink: Res<Ink>,
    old: Query<Entity, With<Arrow>>,
) {
    if !session.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    let s = &session.state;
    if s.phase != Phase::Rebels || s.outcome.is_some() {
        return;
    }
    // Traps: wider and lower, so a column foretold to walk into one shows it as
    // a blue rim around the march.
    for r in RegionId::ALL {
        let Some(road) = s.region(r).trap else {
            continue;
        };
        let Some(points) = way(r, road) else { continue };
        commands.spawn((
            Mesh3d(meshes.add(band(&points, 0.62, 0.19))),
            MeshMaterial3d(ink.2.clone()),
            bevy::light::NotShadowCaster,
            Arrow,
        ));
    }
    for intent in rome::forecast(s) {
        let Some(points) = intent.to.and_then(|to| way(intent.from, to)) else {
            continue;
        };
        commands.spawn((
            Mesh3d(meshes.add(band(&points, 0.42, 0.21))),
            MeshMaterial3d(ink.1.clone()),
            bevy::light::NotShadowCaster,
            Arrow,
        ));
        commands.spawn((
            Mesh3d(meshes.add(chevrons(&points))),
            MeshMaterial3d(ink.0.clone()),
            bevy::light::NotShadowCaster,
            Arrow,
        ));
    }
}
