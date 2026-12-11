//! Looking at the game without playing it:
//!
//!     betar --shot out.png [--cam x,z,dist,yaw,pitch] [--select Betar]
//!           [--months 3] [--help-open] [--wait seconds]
//!
//! plays some months by itself, saves a screenshot, and exits.

use crate::camera::View;
use crate::session::Session;
use betar_rules::{Order, Phase, RegionId, preview};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

pub struct DevPlugin;

#[derive(Resource)]
struct Shot {
    path: String,
    cam: Option<Vec<f32>>,
    select: Option<RegionId>,
    months: u32,
    help: bool,
    wait: f32,
}

impl Plugin for DevPlugin {
    fn build(&self, app: &mut App) {
        let args: Vec<String> = std::env::args().collect();
        let value = |flag: &str| {
            let i = args.iter().position(|a| a == flag)?;
            args.get(i + 1).cloned()
        };
        let Some(path) = value("--shot") else { return };
        app.insert_resource(Shot {
            path,
            cam: value("--cam").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()),
            select: value("--select")
                .and_then(|v| RegionId::ALL.into_iter().find(|r| format!("{r:?}") == v)),
            months: value("--months").and_then(|v| v.parse().ok()).unwrap_or(0),
            wait: value("--wait").and_then(|v| v.parse().ok()).unwrap_or(4.0),
            help: args.iter().any(|a| a == "--help-open"),
        })
        .add_systems(Update, shoot);
    }
}

#[allow(clippy::too_many_arguments)]
fn shoot(
    mut commands: Commands,
    shot: Res<Shot>,
    time: Res<Time>,
    mut session: ResMut<Session>,
    mut view: Single<&mut View>,
    mut exit: MessageWriter<AppExit>,
    mut ready_at: Local<Option<f32>>,
    mut taken: Local<bool>,
    mut frames: Local<u32>,
) {
    let now = time.elapsed_secs();
    session.show_help = shot.help;
    if let Some(&[x, z, dist, yaw, pitch]) = shot.cam.as_deref() {
        view.focus = Vec2::new(x, z);
        (view.dist, view.yaw, view.pitch) = (dist, yaw, pitch);
    }
    if session.state.month <= shot.months && session.state.outcome.is_none() {
        if session.state.phase == Phase::Rebels {
            for order in [Order::Storm, Order::Proclaim, Order::Recruit] {
                for r in RegionId::ALL {
                    if preview(&session.state, r, order).is_ok() {
                        session.order(r, order);
                    }
                }
            }
            session.end_month();
        }
        return;
    }
    session.selected = shot.select;
    let at = *ready_at.get_or_insert(now + shot.wait);
    *frames += 1;
    if now >= at && !*taken {
        *taken = true;
        info!("{:.0} frames per second", *frames as f32 / shot.wait);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()));
    }
    if now > at + 2.0 {
        exit.write(AppExit::Success);
    }
}
