//! Fighters, legionaries, banners and the dust of battle.

use crate::air::Palette;
use crate::lowpoly::{Lp, Rgb, hash};
use crate::session::{Marching, NewGame, Session};
use crate::terrain::{BUILD, ground, region_pos, way};
use betar_rules::{ColumnId, Holder, Kind, RegionId};
use bevy::light::NotShadowCaster;
use bevy::{math::vec3 as v, prelude::*};
use std::collections::VecDeque;

pub struct UnitsPlugin;

impl Plugin for UnitsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load)
            .add_systems(Startup, spawn_places)
            .add_systems(
                Update,
                (
                    (sync_regions, sync_columns, dust).run_if(resource_changed::<Session>),
                    march,
                    stand,
                    flutter,
                    float_dust,
                )
                    .chain(),
            );
    }
}

#[derive(Resource)]
struct Figures {
    legionary: Handle<Mesh>,
    wagon: Handle<Mesh>,
    rebel: Handle<Mesh>,
    standard: Handle<Mesh>,
    tunnel: Handle<Mesh>,
    flag_roman: Handle<Mesh>,
    flag_rebel: Handle<Mesh>,
    puff: Handle<Mesh>,
}

const SKIN: Rgb = [0.72, 0.50, 0.35];
const RED: Rgb = [0.58, 0.15, 0.11];
const IRON: Rgb = [0.62, 0.64, 0.68];
const GOLD: Rgb = [0.76, 0.60, 0.30];
const BLUE: Rgb = [0.20, 0.28, 0.50];
const WHITE: Rgb = [0.82, 0.79, 0.71];
const SHAFT: Rgb = [0.40, 0.28, 0.17];

/// Figures are drawn larger than life next to the buildings.
const SCALE: f32 = 1.05;

/// Figures face +z.
fn legionary() -> Mesh {
    let mut l = Lp::default();
    for x in [-0.035, 0.035] {
        l.cuboid(v(x, 0., 0.), v(0.04, 0.12, 0.045), SKIN);
    }
    l.frustum(v(0., 0.1, 0.), 0.1, 0.075, 0.12, RED);
    l.frustum(v(0., 0.2, 0.), 0.08, 0.085, 0.13, IRON);
    l.blob(v(0., 0.365, 0.), Vec3::splat(0.05), SKIN, 1);
    l.frustum(v(0., 0.375, 0.), 0.06, 0.03, 0.06, IRON);
    l.cuboid(v(0., 0.425, 0.), v(0.02, 0.045, 0.11), RED);
    l.cuboid(v(-0.06, 0.1, 0.1), v(0.14, 0.24, 0.025), RED);
    l.cuboid(v(-0.06, 0.2, 0.115), v(0.04, 0.04, 0.02), GOLD);
    l.frustum(v(0.1, 0.05, 0.04), 0.009, 0.005, 0.5, SHAFT);
    l.build()
}

/// An ox cart heaped with sacks, facing +z.
fn wagon() -> Mesh {
    let mut l = Lp::default();
    l.cuboid(v(0., 0.1, -0.05), v(0.24, 0.08, 0.4), SHAFT);
    for (x, z) in [(-0.14, -0.15), (0.14, -0.15)] {
        let side = Transform::from_xyz(x - 0.015, 0.11, z)
            .with_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2));
        l.at(side, |l| {
            l.frustum(Vec3::ZERO, 0.11, 0.11, 0.03, [0.30, 0.20, 0.12])
        });
    }
    for (k, (x, z)) in [(-0.05, -0.15), (0.06, -0.02), (-0.03, 0.08), (0.05, -0.18)]
        .into_iter()
        .enumerate()
    {
        l.blob(
            v(x, 0.24, z),
            v(0.08, 0.07, 0.08),
            [0.86, 0.78, 0.60],
            k as u32,
        );
    }
    l.cuboid(v(0., 0.12, 0.22), v(0.02, 0.02, 0.16), SHAFT);
    l.blob(
        v(0., 0.15, 0.36),
        v(0.07, 0.07, 0.13),
        [0.55, 0.42, 0.30],
        7,
    );
    l.blob(
        v(0., 0.19, 0.5),
        v(0.04, 0.045, 0.05),
        [0.45, 0.33, 0.24],
        8,
    );
    for x in [-0.04, 0.04] {
        for z in [0.28, 0.44] {
            l.cuboid(v(x, 0., z), v(0.025, 0.1, 0.025), [0.45, 0.33, 0.24]);
        }
    }
    l.build()
}

fn rebel() -> Mesh {
    let mut l = Lp::default();
    l.frustum(v(0., 0., 0.), 0.1, 0.07, 0.32, WHITE);
    l.cuboid(v(0., 0.17, 0.), v(0.17, 0.035, 0.15), BLUE);
    l.cuboid(v(0.05, 0.2, -0.02), v(0.06, 0.13, 0.16), BLUE);
    l.frustum(v(0., 0.32, 0.), 0.045, 0.045, 0.06, SKIN);
    l.frustum(v(0., 0.36, 0.), 0.055, 0.035, 0.04, BLUE);
    l.cuboid(v(0., 0.315, 0.035), v(0.05, 0.04, 0.03), [0.25, 0.16, 0.1]);
    l.frustum(v(0.11, 0.0, 0.03), 0.01, 0.008, 0.46, SHAFT);
    l.frustum(v(0.11, 0.46, 0.03), 0.022, 0.0, 0.07, IRON);
    l.at(
        Transform::from_xyz(-0.09, 0.2, 0.07).with_rotation(Quat::from_rotation_x(1.57)),
        |l| l.frustum(Vec3::ZERO, 0.075, 0.06, 0.02, [0.60, 0.42, 0.24]),
    );
    l.build()
}

fn standard() -> Mesh {
    let mut l = Lp::default();
    l.frustum(Vec3::ZERO, 0.02, 0.015, 0.95, SHAFT);
    l.cuboid(v(0., 0.82, 0.), v(0.3, 0.02, 0.02), GOLD);
    l.cuboid(v(0., 0.56, 0.), v(0.26, 0.26, 0.015), RED);
    l.blob(v(0., 1.0, 0.), v(0.06, 0.06, 0.04), GOLD, 1);
    l.leaf(v(0., 0.97, 0.), v(0.16, 1.1, 0.), v(0.04, 1.04, 0.), GOLD);
    l.leaf(v(0., 0.97, 0.), v(-0.16, 1.1, 0.), v(-0.04, 1.04, 0.), GOLD);
    l.build()
}

fn tunnel() -> Mesh {
    let mut l = Lp::default();
    l.blob(v(0., 0.0, -0.1), v(0.55, 0.35, 0.35), [0.66, 0.59, 0.48], 4);
    l.cuboid(v(0., 0., 0.2), v(0.28, 0.24, 0.12), [0.10, 0.07, 0.05]);
    l.cuboid(v(0., 0.24, 0.2), v(0.38, 0.06, 0.16), SHAFT);
    l.build()
}

/// A pole with a cloth streaming toward +x.
fn flag(cloth: Rgb, badge: Rgb) -> Mesh {
    let mut l = Lp::default();
    l.frustum(Vec3::ZERO, 0.035, 0.025, 2.1, SHAFT);
    l.blob(v(0., 2.12, 0.), Vec3::splat(0.06), GOLD, 2);
    let wave = |x: f32, y: f32| v(x, 1.42 + 0.6 * y, 0.07 * (x * 8.5).sin());
    let side = Vec3::Z * 50.0;
    l.swaying(Vec3::X * 0.3, |l| {
        l.cloth((14, 1), side, cloth, |s, t| wave(0.72 * s, t));
        l.cloth((4, 1), side, badge, |s, t| wave(0.72 + 0.18 * s, t));
    });
    l.build()
}

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Figures {
        legionary: meshes.add(legionary()),
        wagon: meshes.add(wagon()),
        rebel: meshes.add(rebel()),
        standard: meshes.add(standard()),
        tunnel: meshes.add(tunnel()),
        flag_roman: meshes.add(flag(RED, GOLD)),
        flag_rebel: meshes.add(flag(WHITE, BLUE)),
        puff: meshes.add(Sphere::new(0.45).mesh().ico(3).expect("few subdivisions")),
    });
}

/// Offsets from a region's center.
fn rebel_spot(r: RegionId) -> Vec2 {
    match r {
        RegionId::EinGedi => Vec2::new(-2.6, 2.3),
        // Up on the heights over the road.
        RegionId::BethHoron => Vec2::new(-0.6, 2.9),
        _ => Vec2::new(-1.3, 3.0),
    }
}

fn column_spot(r: RegionId) -> Vec2 {
    match r {
        RegionId::EinGedi => Vec2::new(-0.2, 3.2),
        // Down on the road in the defile.
        RegionId::BethHoron => Vec2::new(0.6, 0.3),
        _ => Vec2::new(1.8, 2.9),
    }
}

fn garrison_spot(r: RegionId) -> Vec2 {
    match r {
        RegionId::EinGedi => Vec2::new(1.5, 0.9),
        RegionId::BethHoron => Vec2::new(0.0, -1.5),
        _ => Vec2::new(2.85, 0.6),
    }
}

fn flag_spot(r: RegionId) -> Vec2 {
    match r {
        RegionId::EinGedi => Vec2::new(0.7, 2.1),
        RegionId::Shephelah => Vec2::new(0.2, 1.6),
        RegionId::BethHoron => Vec2::new(-1.3, -1.2),
        _ => Vec2::new(0.4, 2.7),
    }
}

fn spot(r: RegionId, offset: Vec2) -> Vec2 {
    region_pos(r).xz() + offset * BUILD
}

fn on_ground(r: RegionId, offset: Vec2) -> Vec3 {
    let p = spot(r, offset);
    ground(p.x, p.y)
}

/// What a region looked like when its figures were last built.
type Look = (i32, bool, i32, bool);

/// A place, whose children are the figures there: fighters, garrison, flag.
#[derive(Component)]
struct Place {
    at: RegionId,
    look: Option<Look>,
}

#[derive(Component)]
struct Flag;

fn spawn_places(mut commands: Commands) {
    for at in RegionId::ALL {
        commands.spawn((
            Place { at, look: None },
            Transform::default(),
            Visibility::default(),
        ));
    }
}

fn sync_regions(
    session: Res<Session>,
    mut commands: Commands,
    figures: Res<Figures>,
    palette: Res<Palette>,
    mut places: Query<(Entity, &mut Place)>,
) {
    for (e, mut seen) in &mut places {
        let r = seen.at;
        let reg = session.state().region(r);
        let look = (reg.fighters, reg.hidden(), reg.garrison, reg.free);
        if seen.look == Some(look) {
            continue;
        }
        seen.look = Some(look);
        commands.entity(e).despawn_children();
        let mut place = |mesh: &Handle<Mesh>, p: Vec3, yaw: f32, scale: f32| {
            commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(palette.clean.clone()),
                    Transform::from_translation(p)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::splat(scale)),
                    ChildOf(e),
                ))
                .id()
        };
        if reg.fighters > 0 && reg.hidden() {
            place(
                &figures.tunnel,
                on_ground(r, rebel_spot(r) - Vec2::Y * 0.2),
                0.0,
                SCALE,
            );
        }
        for i in 0..reg.fighters.min(14) as u32 {
            let k = r.idx() as u32 * 100 + i;
            let (a, b) = (hash(k), hash(k + 7));
            // Hidden fighters peer out of the ground around a tunnel mouth.
            let o = Vec2::new(
                (i % 5) as f32 * 0.36 - 0.7 + a * 0.12,
                (i / 5) as f32 * 0.38 + 0.35 + b * 0.12,
            );
            let sink = if reg.hidden() { 0.27 } else { 0.0 };
            place(
                &figures.rebel,
                on_ground(r, rebel_spot(r) + o) - Vec3::Y * sink,
                a - 0.5,
                SCALE,
            );
        }
        for i in 0..reg.garrison.min(12) {
            let o = Vec2::new((i % 2) as f32 * 0.28, (i / 2) as f32 * 0.27 - 0.7);
            place(
                &figures.legionary,
                on_ground(r, garrison_spot(r) + o),
                0.9,
                SCALE,
            );
        }
        let flag = match reg.holder() {
            Holder::Rebels => &figures.flag_rebel,
            Holder::Romans => &figures.flag_roman,
            Holder::Nobody => continue,
        };
        let e = place(flag, on_ground(r, flag_spot(r)), 0.0, 0.68);
        commands.entity(e).insert(Flag);
    }
}

#[derive(Component)]
pub struct ColumnView {
    pub id: ColumnId,
    strength: i32,
    /// Where it last was told to be.
    at: RegionId,
    /// The way still to walk, the last point where it halts.
    route: VecDeque<Vec2>,
    walking: bool,
}

/// How fast a column walks, and turns.
const MARCH: f32 = 2.4;
const TURN: f32 = 2.6;
/// How far figures stand above the ground, so it does not show through.
const LIFT: f32 = 0.02;

/// The road from one place to another, without its ends inside either place,
/// where the column has its own spot to walk to.
fn route(from: RegionId, to: RegionId) -> Vec<Vec2> {
    let Some(points) = way(from, to) else {
        return vec![];
    };
    let (a, b) = (region_pos(from).xz(), region_pos(to).xz());
    points
        .into_iter()
        .filter(|p| p.distance(a) > 2.4 && p.distance(b) > 2.4)
        .collect()
}

fn sync_columns(
    session: Res<Session>,
    mut new_game: MessageReader<NewGame>,
    mut commands: Commands,
    figures: Res<Figures>,
    palette: Res<Palette>,
    mut views: Query<(Entity, &mut ColumnView)>,
) {
    // The columns of a new game start over where they stand, even those with
    // the same ids as before.
    let fresh = new_game.read().count() > 0;
    let columns = &session.state().columns;
    for (e, view) in &views {
        if fresh || columns.iter().all(|c| c.id != view.id) {
            commands.entity(e).despawn();
        }
    }
    for (i, c) in columns.iter().enumerate() {
        let before = columns[..i].iter().filter(|o| o.at == c.at).count() as f32;
        let goal = spot(c.at, column_spot(c.at) + Vec2::new(0.75, -0.95) * before);
        let found = views.iter_mut().find(|(_, w)| !fresh && w.id == c.id);
        let e = match found {
            Some((e, mut w)) => {
                if w.at != c.at {
                    // Take the road there, from wherever it has got to.
                    let road = route(w.at, c.at);
                    w.route.extend(road);
                    w.route.push_back(goal);
                    w.at = c.at;
                } else if let Some(last) = w.route.back_mut() {
                    *last = goal;
                } else {
                    w.route.push_back(goal);
                }
                if w.strength == c.strength {
                    continue;
                }
                w.strength = c.strength;
                commands.entity(e).despawn_children();
                e
            }
            None => commands
                .spawn((
                    ColumnView {
                        id: c.id,
                        strength: c.strength,
                        at: c.at,
                        route: VecDeque::new(),
                        walking: false,
                    },
                    Transform::from_translation(ground(goal.x, goal.y) + Vec3::Y * LIFT)
                        .with_scale(Vec3::splat(SCALE)),
                    Visibility::default(),
                ))
                .id(),
        };
        commands.entity(e).with_children(|p| {
            let mut add = |mesh: &Handle<Mesh>, x: f32, z: f32| {
                p.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(palette.clean.clone()),
                    Transform::from_xyz(x, 0.0, z),
                ));
            };
            if c.kind == Kind::Train {
                for k in 0..(c.strength + 1) / 2 {
                    add(
                        &figures.wagon,
                        (k % 2) as f32 * 0.32 - 0.16,
                        -0.62 * (k / 2) as f32,
                    );
                }
                return;
            }
            add(&figures.standard, 0.0, 0.3);
            for k in 0..c.strength.min(15) {
                add(
                    &figures.legionary,
                    (k % 3) as f32 * 0.25 - 0.25,
                    -0.27 * (k / 3) as f32,
                );
            }
        });
    }
}

/// Columns walk their road at a steady pace, and wheel at a steady pace.
fn march(
    time: Res<Time>,
    mut views: Query<(&mut ColumnView, &mut Transform)>,
    mut marching: ResMut<Marching>,
) {
    let dt = time.delta_secs();
    let mut any = false;
    for (mut view, mut tf) in &mut views {
        // Standing where it halted last frame too.
        if view.route.is_empty() && !view.walking {
            continue;
        }
        let mut here = tf.translation.xz();
        let mut left = MARCH * dt;
        let mut heading = None;
        while let Some(&next) = view.route.front() {
            let way = next - here;
            let d = way.length();
            if d > 1e-4 {
                heading = Some(way / d);
            }
            if d > left {
                here += way / d * left;
                break;
            }
            here = next;
            left -= d;
            view.route.pop_front();
        }
        view.walking = heading.is_some();
        any |= !view.route.is_empty();
        tf.translation = ground(here.x, here.y) + Vec3::Y * LIFT;
        if let Some(dir) = heading {
            let face = Quat::from_rotation_y(dir.x.atan2(dir.y));
            tf.rotation = tf.rotation.rotate_towards(face, TURN * dt);
        }
    }
    marching.set_if_neq(Marching(any));
}

/// A column that walked, or whose men were raised anew.
type Moved = Or<(Changed<Transform>, Changed<Children>)>;

/// Each man of a column stands on the ground under him, not on the column's,
/// and on the march steps along a little out of time with the next.
fn stand(
    time: Res<Time>,
    views: Query<(&ColumnView, &Transform, &Children), Moved>,
    mut men: Query<&mut Transform, Without<ColumnView>>,
) {
    let t = time.elapsed_secs_wrapped();
    for (view, tf, children) in &views {
        for &child in children {
            let Ok(mut man) = men.get_mut(child) else {
                continue;
            };
            let flat = Vec3::new(man.translation.x, 0.0, man.translation.z);
            let at = tf.transform_point(flat);
            let step = if view.walking {
                0.015
                    * (t * 6.0 + 1.7 * man.translation.x + 2.3 * man.translation.z)
                        .sin()
                        .abs()
            } else {
                0.0
            };
            man.translation.y =
                (ground(at.x, at.z).y + LIFT + step - tf.translation.y) / tf.scale.y;
        }
    }
}

fn flutter(time: Res<Time>, mut flags: Query<&mut Transform, With<Flag>>) {
    for mut tf in &mut flags {
        let t = time.elapsed_secs() * 0.9 + tf.translation.x;
        tf.rotation = Quat::from_rotation_y(-0.4 + 0.18 * t.sin());
    }
}

#[derive(Component)]
struct Puff {
    age: f32,
    drift: Vec3,
}

/// Raise dust wherever fighting just broke out.
fn dust(
    session: Res<Session>,
    mut new_game: MessageReader<NewGame>,
    mut commands: Commands,
    figures: Res<Figures>,
    palette: Res<Palette>,
    mut seen: Local<usize>,
) {
    if new_game.read().count() > 0 {
        *seen = 0;
    }
    let clashes = &session.state().clashes;
    for (n, &r) in clashes.iter().enumerate().skip(*seen) {
        let base = on_ground(r, Vec2::new(0.3, 3.0));
        for i in 0..26u32 {
            let h = |k: u32| hash(n as u32 * 997 + i * 13 + k) - 0.5;
            commands.spawn((
                Mesh3d(figures.puff.clone()),
                MeshMaterial3d(palette.dust.clone()),
                NotShadowCaster,
                Transform::from_translation(base + v(h(0) * 3.2, 0.1, h(1) * 1.5)),
                Puff {
                    age: -0.6 * (h(5) + 0.5),
                    drift: v(h(2), 0.6 + 0.5 * h(3), h(4)),
                },
            ));
        }
    }
    *seen = clashes.len();
}

fn float_dust(
    time: Res<Time>,
    mut commands: Commands,
    mut puffs: Query<(Entity, &mut Puff, &mut Transform)>,
) {
    const LIFE: f32 = 2.6;
    for (e, mut puff, mut tf) in &mut puffs {
        puff.age += time.delta_secs();
        if puff.age > LIFE {
            commands.entity(e).despawn();
            continue;
        }
        // Waiting its turn until its age is past 0.
        let t = (puff.age / LIFE).max(0.0);
        if t > 0.0 {
            tf.translation += puff.drift * 0.55 * time.delta_secs();
        }
        tf.scale = Vec3::splat((t * std::f32::consts::PI).sin() * 1.3);
    }
}
