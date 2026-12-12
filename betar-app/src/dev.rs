//! Looking at the game without playing it:
//!
//!     betar --shot out.png [--cam x,z,dist,yaw,pitch] [--select Betar]
//!           [--months 3] [--help-open] [--wait seconds]
//!
//! plays some months by itself, saves a screenshot, and exits. With `--bench` it
//! first measures how fast it draws, as fast as it can, and when it hitched:
//! the frames that took over twice the median.

use crate::camera::View;
use crate::session::Session;
use betar_rules::{Order, Phase, RegionId, preview};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, PrimaryWindow},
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
    bench: bool,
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
            bench: args.iter().any(|a| a == "--bench"),
            help: args.iter().any(|a| a == "--help-open"),
        })
        .add_systems(Update, shoot);
        if args.iter().any(|a| a == "--bench") {
            app.insert_resource(Started(std::time::Instant::now()))
                .add_systems(Startup, unchain)
                .add_systems(Update, bench);
        }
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
    let at = *ready_at.get_or_insert(
        now + if shot.bench {
            WARM_UP + MEASURE
        } else {
            shot.wait
        },
    );
    if now >= at && !*taken {
        *taken = true;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()));
    }
    if now > at + 2.0 {
        exit.write(AppExit::Success);
    }
}

const WARM_UP: f32 = 3.0;
const MEASURE: f32 = 8.0;

#[derive(Resource)]
struct Started(std::time::Instant);

/// Draw without waiting for the screen.
fn unchain(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.present_mode = PresentMode::AutoNoVsync;
}

fn bench(
    started: Res<Started>,
    time: Res<Time<Real>>,
    mut launch: Local<Option<f32>>,
    mut frames: Local<Vec<(f32, f32)>>,
    mut done: Local<bool>,
) {
    let now = started.0.elapsed().as_secs_f32();
    let launch = *launch.get_or_insert(now);
    if now < launch + WARM_UP || *done {
        return;
    }
    frames.push((time.delta_secs() * 1000.0, now - launch));
    if now < launch + WARM_UP + MEASURE - 0.5 {
        return;
    }
    *done = true;
    let mut ms: Vec<f32> = frames.iter().map(|f| f.0).collect();
    let mean = ms.iter().sum::<f32>() / ms.len() as f32;
    ms.sort_by(f32::total_cmp);
    let at = |q: f32| ms[((ms.len() - 1) as f32 * q) as usize];
    let mut hitches: Vec<_> = frames.iter().filter(|f| f.0 > 2.0 * at(0.5)).collect();
    let count = hitches.len();
    hitches.sort_by(|a, b| b.0.total_cmp(&a.0));
    let worst: Vec<String> = hitches
        .iter()
        .take(6)
        .map(|(d, t)| format!("{d:.0} ms at {t:.1} s"))
        .collect();
    let memory = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let memory = memory
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .unwrap_or("?")
        .trim();
    info!(
        "BENCH fps {:.0} median {:.1} ms p99 {:.1} ms launch {launch:.2} s memory {memory}",
        1000.0 / mean,
        at(0.5),
        at(0.99),
    );
    info!("BENCH {count} hitches; worst: {}", worst.join(", "));
}
