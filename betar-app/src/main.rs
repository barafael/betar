//! The Bar Kokhba revolt: a small 3D strategy prototype. See README.md.

mod air;
mod bar;
mod buildings;
mod camera;
mod clock;
mod dev;
mod dialogs;
mod film;
mod hud;
mod intent;
mod keys;
mod labels;
mod lowpoly;
mod panels;
mod report;
mod scene;
mod session;
mod terrain;
mod ui;
mod units;

use bevy::prelude::*;

/// The word after `flag` on the command line.
pub fn arg(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != flag);
    args.next()?;
    args.next()
}

/// Whether `flag` is on the command line.
pub fn has_flag(flag: &str) -> bool {
    std::env::args().any(|a| a == flag)
}

fn main() {
    // Under Wayland (seen with KWin on an AMD iGPU), presenting a frame now and
    // then stalls for a tenth of a second or more, and the screen can flash
    // black. Through XWayland it does not, so go that way unless told
    // otherwise: BETAR_WAYLAND=1 keeps the native Wayland window.
    #[cfg(target_os = "linux")]
    if std::env::var_os("BETAR_WAYLAND").is_none() {
        // SAFETY: the first thing the program does, before any other thread
        // exists that could read the environment.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Betar: The Bar Kokhba Revolt".into(),
                name: Some("betar".into()),
                resolution: (1600, 900).into(),
                // In the browser: the page's canvas, as large as the page.
                canvas: Some("#betar".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                // Else the page shows through wherever the interface blends.
                composite_alpha_mode: bevy::window::CompositeAlphaMode::Opaque,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            session::SessionPlugin,
            scene::ScenePlugin,
            air::AirPlugin,
            camera::CameraPlugin,
            units::UnitsPlugin,
            intent::IntentPlugin,
            ui::UiPlugin,
        ))
        .add_plugins((
            labels::LabelsPlugin,
            clock::ClockPlugin,
            hud::HudPlugin,
            bar::BarPlugin,
            dialogs::DialogsPlugin,
            panels::PanelsPlugin,
            dev::DevPlugin,
            keys::KeysPlugin,
            film::FilmPlugin,
            report::ReportPlugin,
        ))
        .run();
}
