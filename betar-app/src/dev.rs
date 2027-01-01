//! Looking at the game without playing it:
//!
//!     betar --shot out.png [--cam x,z,dist,yaw,pitch] [--select Betar]
//!           [--months 3] [--help-open] [--wait seconds] [--trap] [--dilemma]
//!           [--after]
//!
//! plays some months by itself, saves a screenshot, and exits. With `--bench` it
//! first measures how fast it draws, as fast as it can, and when it hitched:
//! the frames that took over twice the median.

use crate::camera::View;
use crate::session::{Screen, Session};
use crate::{arg, has_flag};
use betar_rules::{Order, Posture, RegionId, preview};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, PrimaryWindow},
};

pub struct DevPlugin;

#[derive(Resource)]
struct Shot {
    path: String,
    /// Where the camera looks: x, z, distance, yaw, pitch.
    cam: Option<[f32; 5]>,
    select: Option<RegionId>,
    months: u32,
    help: bool,
    wait: f32,
    bench: bool,
    /// Lie in wait on a road a column is foretold to walk, before the shot.
    trap: bool,
    /// Leave the month's dilemma open over the map.
    dilemma: bool,
    /// Once the war is over, show what came after it.
    after: bool,
}

impl Plugin for DevPlugin {
    fn build(&self, app: &mut App) {
        let Some(path) = arg("--shot") else { return };
        let number = |flag| arg(flag).and_then(|v| v.parse().ok());
        let cam: Option<Vec<f32>> =
            arg("--cam").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect());
        let benching = has_flag("--bench");
        app.insert_resource(Shot {
            path,
            cam: cam.and_then(|v| v.try_into().ok()),
            select: arg("--select")
                .and_then(|v| RegionId::ALL.into_iter().find(|r| format!("{r:?}") == v)),
            months: number("--months").map_or(0, |m: f32| m as u32),
            wait: number("--wait").unwrap_or(4.0),
            bench: benching,
            help: has_flag("--help-open"),
            trap: has_flag("--trap"),
            dilemma: has_flag("--dilemma"),
            after: has_flag("--after"),
        })
        .add_systems(Update, (autoplay, stage, shoot).chain());
        if benching {
            app.insert_resource(Started(std::time::Instant::now()))
                .add_systems(Startup, unchain)
                .add_systems(Update, bench);
        }
    }
}

/// Whether the months to play by themselves are still going.
fn playing(shot: &Shot, session: &Session) -> bool {
    let s = session.state();
    s.month <= shot.months && s.outcome.is_none()
}

/// Plays the first months: answers each dilemma, sets every place to work,
/// and storms and mints wherever it can.
fn autoplay(shot: Res<Shot>, mut session: ResMut<Session>) {
    if !playing(&shot, &session) || !session.state().planning() {
        return;
    }
    if session.state().dilemma.is_some() {
        session.answer(0);
        if session.state().dilemma.is_some() {
            session.answer(1);
        }
    }
    for r in RegionId::ALL {
        let reg = session.state().region(r);
        if reg.fighters > 0 {
            let p = if reg.support >= 2 {
                Posture::Recruit
            } else {
                Posture::Dig
            };
            session.posture(r, p);
        }
    }
    for order in [Order::Storm, Order::Proclaim] {
        for r in RegionId::ALL {
            if preview(session.state(), r, order).is_ok() {
                session.order(r, order);
            }
        }
    }
    session.end_month();
}

/// Sets up what the shot shows, once the months are played.
fn stage(
    shot: Res<Shot>,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut view: Single<&mut View>,
    mut done: Local<bool>,
) {
    if let Some([x, z, dist, yaw, pitch]) = shot.cam {
        view.focus = Vec2::new(x, z);
        (view.dist, view.yaw, view.pitch) = (dist, yaw, pitch);
    }
    screen.set_if_neq(Screen {
        selected: if playing(&shot, &session) {
            None
        } else {
            shot.select
        },
        show_help: shot.help,
        dilemma_aside: !shot.dilemma,
        aftermath: shot.after,
    });
    if *done || playing(&shot, &session) {
        return;
    }
    *done = true;
    if shot.trap {
        let s = session.state();
        let trap = session.forecast().iter().find_map(|i| {
            let to = i.to?;
            [(to, i.from), (i.from, to)]
                .into_iter()
                .find(|&(r, road)| preview(s, r, Order::Trap { road }).is_ok())
        });
        if let Some((r, road)) = trap {
            session.order(r, Order::Trap { road });
        }
    }
}

/// Saves the screenshot once things have settled, then quits.
fn shoot(
    mut commands: Commands,
    shot: Res<Shot>,
    session: Res<Session>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
    mut ready_at: Local<Option<f32>>,
    mut taken: Local<bool>,
) {
    if playing(&shot, &session) {
        return;
    }
    let now = time.elapsed_secs();
    let settle = if shot.bench {
        WARM_UP + MEASURE
    } else {
        shot.wait
    };
    let at = *ready_at.get_or_insert(now + settle);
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
