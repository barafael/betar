//! Where the Romans will march, drawn on the roads while the rebels plan.

use crate::session::Session;
use crate::terrain::{height, road};
use betar_rules::{Phase, ROADS, RegionId, rome};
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

#[derive(Resource)]
struct Ink(Handle<StandardMaterial>);

#[derive(Component)]
struct Arrow;

fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Ink(materials.add(StandardMaterial {
        base_color: Color::srgba(0.70, 0.08, 0.06, 0.8),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None::<Face>,
        depth_bias: 50.0,
        ..default()
    })));
}

/// The road from one place to the next, in the direction of travel.
fn way(from: RegionId, to: RegionId) -> Option<Vec<Vec2>> {
    ROADS.iter().find_map(|&(a, b)| {
        if (a, b) == (from, to) {
            Some(road(a, b))
        } else if (b, a) == (from, to) {
            Some(road(a, b).into_iter().rev().collect())
        } else {
            None
        }
    })
}

/// Chevrons along a road, leaving the ends free for the places themselves.
fn chevrons(points: &[Vec2]) -> Mesh {
    const GAP: f32 = 1.1;
    let (mut pos, mut idx) = (vec![], vec![]);
    let mut walked = 0.0;
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut next = 3.0;
    for w in points.windows(2) {
        let step = w[0].distance(w[1]);
        while next <= walked + step && next < total - 3.0 {
            let p = w[0].lerp(w[1], (next - walked) / step);
            let dir = (w[1] - w[0]).normalize();
            let side = dir.perp();
            let at = |q: Vec2| [q.x, height(q.x, q.y) + 0.25, q.y];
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
    for intent in rome::forecast(s) {
        let Some(points) = intent.to.and_then(|to| way(intent.from, to)) else {
            continue;
        };
        commands.spawn((
            Mesh3d(meshes.add(chevrons(&points))),
            MeshMaterial3d(ink.0.clone()),
            bevy::light::NotShadowCaster,
            Arrow,
        ));
    }
}
