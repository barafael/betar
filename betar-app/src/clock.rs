//! The water clock: on native, the game opens on the same loading page as on
//! the web, for a few seconds, while the world is built behind it. Water
//! runs from the vessel into the basin; when the vessel is empty, the page
//! fades and the war shows. On the web the page itself does this, before the
//! game has even arrived.

use crate::hud::Fonts;
use crate::ui::{FADED, INK};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;

pub struct ClockPlugin;

impl Plugin for ClockPlugin {
    fn build(&self, app: &mut App) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        app.add_systems(Startup, spawn)
            .add_systems(Update, run)
            .add_systems(
                PreUpdate,
                hush.after(bevy::input::InputSystems)
                    .run_if(any_with_component::<Page>),
            );
    }
}

/// How long the water runs, and how long the page takes to fade after.
const RUNS: f32 = 3.0;
const FADES: f32 = 0.45;

/// The vessel is drawn in a box of 200 by 250; on screen it is this scale.
const SCALE: f32 = 0.75;

const PAPER: Color = Color::srgb_u8(0xe9, 0xdc, 0xc0);
const WATER: Color = Color::srgba(0.365, 0.522, 0.565, 0.85);

#[derive(Component)]
struct Page {
    t: f32,
}

#[derive(Component)]
struct High;

#[derive(Component)]
struct Low;

#[derive(Component)]
struct Bead(f32);

/// Each thing on the page, with how opaque it is before the fade.
#[derive(Component)]
struct Fades(f32);

fn px(v: f32) -> Val {
    Val::Px(v * SCALE)
}

/// A box placed on the vessel's own drawing, in its units.
fn at(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    }
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>, mut images: ResMut<Assets<Image>>) {
    let vessel = Image::from_buffer(
        include_bytes!("../../assets/ui/clepsydra.png"),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the water clock's picture is a PNG");
    let vessel = images.add(vessel);
    commands
        .spawn((
            Page { t: 0.0 },
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(PAPER),
            Fades(1.0),
            GlobalZIndex(500),
        ))
        .with_children(|p| {
            p.spawn(Node {
                width: px(200.0),
                height: px(250.0),
                ..default()
            })
            .with_children(|c| {
                // The water, beneath the vessel's picture, which hides all of
                // it but what lies inside the vessel and the basin.
                c.spawn((
                    High,
                    at(20.0, 40.0, 160.0, 128.0),
                    BackgroundColor(WATER),
                    Fades(0.85),
                ));
                c.spawn((
                    Low,
                    at(50.0, 244.0, 100.0, 4.0),
                    BackgroundColor(WATER),
                    Fades(0.85),
                ));
                c.spawn((
                    at(0.0, 0.0, 200.0, 250.0),
                    ImageNode::new(vessel),
                    Fades(1.0),
                ));
                for k in 0..3 {
                    c.spawn((
                        Bead(k as f32 / 3.0),
                        Node {
                            border_radius: BorderRadius::MAX,
                            ..at(97.4, 187.0, 5.2, 5.2)
                        },
                        BackgroundColor(WATER),
                        Fades(0.9),
                    ));
                }
            });
            p.spawn((
                Text::new("Judea, 132 CE"),
                fonts.text(false, 24.0),
                TextColor(INK),
                Fades(1.0),
            ));
            p.spawn((
                Text::new("The water runs."),
                fonts.text(false, 15.0),
                TextColor(FADED),
                Fades(1.0),
            ));
        });
}

#[allow(clippy::type_complexity)]
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut page: Query<(Entity, &mut Page)>,
    mut high: Query<&mut Node, (With<High>, Without<Low>, Without<Bead>)>,
    mut low: Query<&mut Node, (With<Low>, Without<High>, Without<Bead>)>,
    mut drops: Query<(&Bead, &mut Node, &mut BackgroundColor), (Without<High>, Without<Low>)>,
    mut fading: Query<
        (
            &Fades,
            Option<&mut BackgroundColor>,
            Option<&mut ImageNode>,
            Option<&mut TextColor>,
        ),
        Without<Bead>,
    >,
) {
    let Ok((entity, mut page)) = page.single_mut() else {
        return;
    };
    // The first frames take long, building the world: the clock counts from
    // when they have passed, at most a tenth of a second at a time.
    page.t += time.delta_secs().min(0.1);
    let t = page.t;
    let run = (t / RUNS).clamp(0.0, 1.0);
    let shown = run * run * (3.0 - 2.0 * run);
    let top = 40.0 + 128.0 * shown;
    if let Ok(mut n) = high.single_mut() {
        n.top = px(top);
        n.height = px(168.0 - top);
    }
    if let Ok(mut n) = low.single_mut() {
        n.top = px(244.0 - 22.0 * shown);
        n.height = px(4.0 + 22.0 * shown);
    }
    // Beads of water fall while there is water; the fall quickens as it goes.
    for (drop, mut n, mut fill) in &mut drops {
        let f = (t / 0.9 + drop.0).fract();
        n.top = px(187.0 + 32.0 * f * f);
        let left = if run < 1.0 {
            0.9 * (1.0 - (f - 0.85).max(0.0) / 0.15)
        } else {
            0.0
        };
        fill.0.set_alpha(left);
    }
    if t < RUNS {
        return;
    }
    let left = 1.0 - ((t - RUNS) / FADES).min(1.0);
    for (fades, fill, image, text) in &mut fading {
        let a = fades.0 * left;
        if let Some(mut fill) = fill {
            fill.0.set_alpha(a);
        }
        if let Some(mut image) = image {
            image.color.set_alpha(a);
        }
        if let Some(mut text) = text {
            text.0.set_alpha(a);
        }
    }
    if left <= 0.0 {
        commands.entity(entity).despawn();
    }
}

/// While the page is up, keys and buttons reach nothing behind it.
fn hush(mut keys: ResMut<ButtonInput<KeyCode>>, mut buttons: ResMut<ButtonInput<MouseButton>>) {
    keys.reset_all();
    buttons.reset_all();
}
