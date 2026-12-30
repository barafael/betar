//! Looking around, and picking regions.
//!
//! WASD/arrows or left-drag pan, right-drag (or Q/E) turns, the wheel zooms.

use crate::scene::HAZE;
use crate::session::{NewGame, Screen, Session};
use crate::terrain;
use betar_rules::RegionId;
use bevy::{
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    render::view::ColorGrading,
    window::PrimaryWindow,
};
use bevy_egui::EguiContexts;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(
            Update,
            (steer, pick, wear, jolt.run_if(resource_changed::<Session>)),
        );
    }
}

/// The mouse, and whether it is over the interface rather than the map.
#[derive(SystemParam)]
struct Pointer<'w, 's> {
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    egui: EguiContexts<'w, 's>,
    hover: Res<'w, bevy::picking::hover::HoverMap>,
    nodes: Query<'w, 's, (), With<Node>>,
}

impl Pointer<'_, '_> {
    /// Over a panel of egui's, or a label of Bevy's own interface.
    fn over_ui(&mut self) -> bool {
        let label = self
            .hover
            .values()
            .any(|hits| hits.keys().any(|&e| self.nodes.contains(e)));
        label || self.egui.ctx_mut().is_ok_and(|c| c.is_pointer_over_egui())
    }
}

/// How far from the center of the world the camera may look.
const REACH: f32 = terrain::RADIUS - 12.0;

#[derive(Component)]
pub struct View {
    pub focus: Vec2,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// The same four, gliding after them.
    shown: Option<(Vec2, f32, f32, f32)>,
    /// Seconds left of shaking.
    shake: f32,
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        View {
            focus: Vec2::new(2.5, 6.5),
            dist: 60.0,
            yaw: 0.0,
            pitch: 0.86,
            shown: None,
            shake: 0.0,
        },
        grade(0.0),
        DistanceFog {
            // Tone mapping darkens fog but not the sky behind it.
            color: (HAZE.to_linear() * 2.3).with_alpha(1.0).into(),
            ..default()
        },
    ));
}

/// A war-worn country, not a postcard: the sun bleaches what it hits, the
/// shadows sink into warm grey, and nothing is quite as green as it would be.
/// The longer the war, `0..1`, the more the color drains out of it.
fn grade(war: f32) -> ColorGrading {
    use bevy::render::view::{ColorGradingGlobal, ColorGradingSection};
    ColorGrading {
        global: ColorGradingGlobal {
            exposure: -0.38 - 0.12 * war,
            post_saturation: 0.88 - 0.22 * war,
            ..default()
        },
        shadows: ColorGradingSection {
            saturation: 0.80 - 0.2 * war,
            contrast: 1.12 + 0.06 * war,
            lift: -0.01 - 0.01 * war,
            ..default()
        },
        midtones: ColorGradingSection {
            saturation: 0.92,
            contrast: 1.2,
            ..default()
        },
        highlights: ColorGradingSection {
            saturation: 0.72,
            gain: 0.96,
            ..default()
        },
    }
}

/// How far the war has gone, 0..1, by the fighting so far.
fn war(clashes: usize) -> f32 {
    1.0 - (-(clashes as f32) / 24.0).exp()
}

/// The country wears down as the fighting goes on.
fn wear(
    session: Res<Session>,
    time: Res<Time>,
    mut new_game: MessageReader<NewGame>,
    mut grading: Single<&mut ColorGrading, With<View>>,
    mut shown: Local<f32>,
) {
    let goal = war(session.state().clashes.len());
    // A new game starts fresh at once.
    if new_game.read().count() > 0 {
        *shown = goal;
        **grading = grade(goal);
    }
    if *shown == goal {
        return;
    }
    shown.smooth_nudge(&goal, 0.8, time.delta_secs());
    if (goal - *shown).abs() < 0.001 {
        *shown = goal;
    }
    **grading = grade(*shown);
}

fn steer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut pointer: Pointer,
    cam: Single<(&mut View, &mut Transform, &mut DistanceFog)>,
    mut dragging: Local<bool>,
) {
    let (mut view, mut tf, mut fog) = cam.into_inner();
    let over_ui = pointer.over_ui();
    let (buttons, motion, scroll) = (&pointer.buttons, &pointer.motion, &pointer.scroll);
    let dt = time.delta_secs();
    if buttons.any_just_pressed([MouseButton::Left, MouseButton::Right]) {
        *dragging = !over_ui;
    }
    let axis = |neg: [KeyCode; 2], pos: [KeyCode; 2]| {
        f32::from(keys.any_pressed(pos)) - f32::from(keys.any_pressed(neg))
    };
    let mut pan = Vec2::new(
        axis(
            [KeyCode::KeyA, KeyCode::ArrowLeft],
            [KeyCode::KeyD, KeyCode::ArrowRight],
        ),
        axis(
            [KeyCode::KeyW, KeyCode::ArrowUp],
            [KeyCode::KeyS, KeyCode::ArrowDown],
        ),
    ) * view.dist
        * 0.8
        * dt;
    view.yaw += axis([KeyCode::KeyE; 2], [KeyCode::KeyQ; 2]) * 1.5 * dt;
    if *dragging && buttons.pressed(MouseButton::Right) {
        view.yaw -= motion.delta.x * 0.005;
        view.pitch = (view.pitch + motion.delta.y * 0.005).clamp(0.22, 1.45);
    } else if *dragging && buttons.pressed(MouseButton::Left) {
        pan -= motion.delta * view.dist * 0.0012;
    }
    let turn = Vec2::from_angle(-view.yaw);
    view.focus += turn.rotate(pan);
    // No further than the edge of the world, where the haze closes in.
    view.focus = terrain::CENTER + (view.focus - terrain::CENTER).clamp_length_max(REACH);
    if !over_ui {
        let notches = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        view.dist = (view.dist * (-notches * 0.1).exp()).clamp(6.0, 130.0);
    }

    // Glide toward where the player asked to look.
    let goal = (view.focus, view.dist, view.yaw, view.pitch);
    let mut s = view.shown.unwrap_or(goal);
    s.smooth_nudge(&goal, 10.0, dt);
    view.shown = Some(s);
    // Haze hides the edge of the world without dimming what is in view.
    fog.falloff = FogFalloff::Linear {
        start: (s.1 * 1.4).max(42.0),
        end: (s.1 * 2.1).max(78.0),
    };
    let target = Vec3::new(s.0.x, 0.8, s.0.y);
    let offset = Quat::from_rotation_y(s.2) * Quat::from_rotation_x(-s.3) * Vec3::Z * s.1;
    *tf = Transform::from_translation(target + offset).looking_at(target, Vec3::Y);
    if view.shake > 0.0 {
        let t = time.elapsed_secs();
        let jolt = Vec3::new((t * 53.0).sin(), (t * 41.0).sin(), (t * 61.0).sin());
        tf.translation += jolt * view.shake * s.1 * 0.006;
        view.shake = (view.shake - dt).max(0.0);
    }
}

/// The ground shakes when the supply train is hit.
fn jolt(
    session: Res<Session>,
    mut new_game: MessageReader<NewGame>,
    mut view: Single<&mut View>,
    mut last: Local<Option<i32>>,
) {
    if new_game.read().count() > 0 {
        *last = None;
    }
    let now = session.state().train().map(|t| t.strength);
    let hit = match (*last, now) {
        (Some(a), Some(b)) => b < a,
        // Gone: burned.
        (Some(_), None) => true,
        _ => false,
    };
    if hit {
        view.shake = 0.7;
    }
    *last = now;
}

/// A click, as opposed to a drag, selects the region under the pointer.
fn pick(
    mut pointer: Pointer,
    window: Single<&Window, With<PrimaryWindow>>,
    cam: Single<(&Camera, &GlobalTransform), With<View>>,
    mut screen: ResMut<Screen>,
    mut pressed_at: Local<Option<Vec2>>,
) {
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if pointer.buttons.just_pressed(MouseButton::Left) {
        *pressed_at = (!pointer.over_ui()).then_some(cursor);
    }
    if !pointer.buttons.just_released(MouseButton::Left)
        || pressed_at.take().is_none_or(|p| p.distance(cursor) > 6.0)
    {
        return;
    }
    let (camera, tf) = *cam;
    let Ok(ray) = camera.viewport_to_world(tf, cursor) else {
        return;
    };
    let hit = (0..2600)
        .map(|i| ray.origin + *ray.direction * i as f32 * 0.1)
        .find(|p| p.y < terrain::height(p.x, p.z).max(0.0));
    let region = hit.and_then(|p| {
        RegionId::ALL
            .into_iter()
            .find(|&r| terrain::region_pos(r).xz().distance(p.xz()) < 3.4)
    });
    screen.selected = region;
}
