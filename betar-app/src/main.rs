//! The Bar Kokhba revolt: a small 3D strategy prototype. See README.md.

mod air;
mod buildings;
mod camera;
mod dev;
mod intent;
mod lowpoly;
mod scene;
mod session;
mod terrain;
mod ui;
mod units;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Betar: the Bar Kokhba revolt".into(),
                name: Some("betar".into()),
                resolution: (1600, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_plugins((
            session::SessionPlugin,
            scene::ScenePlugin,
            air::AirPlugin,
            camera::CameraPlugin,
            units::UnitsPlugin,
            intent::IntentPlugin,
            ui::UiPlugin,
            dev::DevPlugin,
        ))
        .run();
}
