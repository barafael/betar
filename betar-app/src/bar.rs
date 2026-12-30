//! The top bar, and the button that ends the month, in Bevy's own interface.
//! Each is built again from what it shows whenever that changes: the bar's
//! items come and go (the supply train, silver, the dilemma set aside), and
//! a few entities spawned anew now and then cost nothing.

use crate::film::Film;
use crate::hud::{self, Fonts, Lit, Panel, Tip};
use crate::session::{Screen, Session};
use crate::ui::{self, FADED, INK, JUDEAN, PAPER, ROMAN};
use betar_rules::{Goal, MINT_COST, ORDERS, TARGET};
use bevy::prelude::*;
use bevy_egui::egui::Color32;

pub struct BarPlugin;

impl Plugin for BarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (top, end));
    }
}

#[derive(Component)]
struct Top;

#[derive(Component)]
struct End;

fn spawn(mut commands: Commands) {
    commands.spawn((
        Top,
        Panel("top"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(14.0),
            top: Val::Px(10.0),
            height: Val::Px(44.0),
            padding: UiRect::axes(Val::Px(16.0), Val::Px(0.0)),
            column_gap: Val::Px(7.0),
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.5)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(hud::color(PAPER.gamma_multiply(0.96))),
        BorderColor::all(hud::color(ui::EDGE)),
    ));
    commands.spawn((
        End,
        Panel("end"),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(14.0),
            bottom: Val::Px(14.0),
            ..default()
        },
    ));
}

/// One thing in the top bar.
#[derive(Clone, PartialEq)]
enum Bit {
    /// Bold, as the month and the values.
    Bold(String, Color32, f32),
    Plain(String, Color32),
    /// A name and its value, with what is said of them.
    Stat(&'static str, String, Color32, Option<String>),
    Line,
    /// Orders left, of those of the month.
    Pips(i32),
    Decide(String),
    Help,
}

fn bits(session: &Session, screen: &Screen) -> Vec<Bit> {
    let s = session.state();
    let last = s.last_month();
    let mut bits = vec![
        Bit::Bold(format!("Month {} of {last}", s.month.min(last)), INK, 19.0),
        Bit::Line,
    ];
    if let Some(t) = s.train() {
        bits.push(Bit::Stat(
            "Supply train",
            format!("{} at {}", t.strength, t.at.name()),
            ROMAN,
            Some("Destroy it before it reaches Jerusalem".into()),
        ));
    } else {
        bits.push(Bit::Stat(
            "Legitimacy",
            format!("{} / {TARGET}", s.legitimacy),
            JUDEAN,
            None,
        ));
        bits.push(Bit::Stat(
            "",
            format!("{:+}", s.legitimacy_income()),
            FADED,
            Some("Each month, from the places where your banner flies".into()),
        ));
    }
    bits.push(Bit::Line);
    let net = s.grain_income() - s.upkeep();
    bits.push(Bit::Stat("Grain", s.grain.to_string(), INK, None));
    bits.push(Bit::Stat(
        "",
        format!("{net:+}"),
        if net < 0 { ROMAN } else { FADED },
        Some(format!(
            "Harvest {}, eaten {}",
            s.grain_income(),
            s.upkeep()
        )),
    ));
    bits.push(Bit::Line);
    bits.push(Bit::Stat(
        "Weapons",
        s.arms.to_string(),
        INK,
        Some("Taken from fallen Romans. Recruits need them.".into()),
    ));
    bits.push(Bit::Line);
    if s.goal == Goal::War {
        bits.push(Bit::Stat(
            "Silver",
            s.silver.to_string(),
            INK,
            Some(format!(
                "Taken from fallen Romans, and overstruck as your own coins: \
                 minting costs {MINT_COST}."
            )),
        ));
        bits.push(Bit::Line);
    }
    bits.push(Bit::Stat("Fighters", s.fighters().to_string(), INK, None));
    bits.push(Bit::Line);
    bits.push(Bit::Plain("Orders".into(), INK));
    bits.push(Bit::Pips(s.orders));
    bits.push(Bit::Line);
    if let Some(p) = s
        .dilemma
        .filter(|_| screen.dilemma_aside && s.outcome.is_none())
    {
        bits.push(Bit::Decide(format!("Decide: {}", p.title())));
        bits.push(Bit::Line);
    }
    bits.push(Bit::Help);
    bits
}

fn top(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    screen: Res<Screen>,
    bar: Single<Entity, With<Top>>,
    mut shown: Local<Vec<Bit>>,
) {
    let now = bits(&session, &screen);
    if *shown == now {
        return;
    }
    let mut bar = commands.entity(*bar);
    bar.despawn_children();
    bar.with_children(|p| {
        for bit in &now {
            spawn_bit(p, &fonts, bit);
        }
    });
    *shown = now;
}

fn text(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color32) -> impl Bundle {
    (
        Text::new(s),
        fonts.text(bold, size),
        TextColor(hud::color(c)),
    )
}

fn spawn_bit(p: &mut ChildSpawnerCommands, fonts: &Fonts, bit: &Bit) {
    match bit {
        Bit::Bold(s, c, size) => {
            p.spawn(text(fonts, s, true, *size, *c));
        }
        Bit::Plain(s, c) => {
            p.spawn(text(fonts, s, false, 17.0, *c));
        }
        Bit::Stat(name, value, c, tip) => {
            let mut group = p.spawn(Node {
                column_gap: Val::Px(7.0),
                align_items: AlignItems::Center,
                ..default()
            });
            if let Some(tip) = tip {
                group.insert(Tip(tip.clone()));
            }
            group.with_children(|g| {
                if !name.is_empty() {
                    g.spawn(text(fonts, name, false, 17.0, INK));
                }
                // The value bold, a change beside it plain.
                let bold = !value.starts_with(['+', '-']);
                let size = if bold { 19.0 } else { 17.0 };
                g.spawn(text(fonts, value, bold, size, *c));
            });
        }
        Bit::Line => {
            p.spawn((
                Node {
                    width: Val::Px(1.0),
                    height: Val::Px(24.0),
                    margin: UiRect::horizontal(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(hud::color(ui::EDGE).with_alpha(0.7)),
            ));
        }
        Bit::Pips(n) => {
            p.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|g| {
                for i in 0..ORDERS {
                    let full = i < *n;
                    g.spawn((
                        Node {
                            width: Val::Px(9.0),
                            height: Val::Px(9.0),
                            border: UiRect::all(Val::Px(if full { 0.0 } else { 1.0 })),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(if full {
                            hud::color(JUDEAN)
                        } else {
                            Color::NONE
                        }),
                        BorderColor::all(hud::color(ui::EDGE)),
                    ));
                }
            });
        }
        Bit::Decide(s) => {
            p.spawn(hud::button(
                Lit::strong(ROMAN),
                UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
            ))
            .with_child(text(fonts, s, false, 17.0, PAPER))
            .observe(|_: On<PointerClick>, mut screen: ResMut<Screen>| {
                screen.dilemma_aside = false;
            });
        }
        Bit::Help => {
            p.spawn((
                hud::button(Lit::plain(), UiRect::axes(Val::Px(8.0), Val::Px(2.0))),
                Tip("How the war is fought (F1)".into()),
            ))
            .with_child(text(fonts, "?", false, 17.0, INK))
            .observe(|_: On<PointerClick>, mut screen: ResMut<Screen>| {
                screen.show_help = true;
            });
        }
    }
}

/// What stands in the corner: the button that ends the month, or word that
/// the Romans are on the move.
#[derive(Clone, Copy, PartialEq)]
enum Corner {
    Empty,
    Moving,
    Button,
}

fn end(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    film: Option<Res<Film>>,
    corner: Single<Entity, With<End>>,
    mut shown: Local<Option<Corner>>,
) {
    let s = session.state();
    let now = if s.romans_moving() {
        Corner::Moving
    } else if film.is_none() && s.outcome.is_none() {
        Corner::Button
    } else {
        Corner::Empty
    };
    if *shown == Some(now) {
        return;
    }
    *shown = Some(now);
    let mut corner = commands.entity(*corner);
    corner.despawn_children();
    match now {
        Corner::Empty => {}
        Corner::Moving => {
            corner.with_child((
                Node {
                    padding: UiRect::all(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(hud::color(PAPER.gamma_multiply(0.96))),
                BorderColor::all(hud::color(ui::EDGE)),
                children![text(&fonts, "The Romans are moving...", true, 20.0, ROMAN)],
            ));
        }
        Corner::Button => {
            corner.with_children(|p| {
                p.spawn((
                    hud::button(Lit::strong(JUDEAN), UiRect::ZERO),
                    Tip("Space".into()),
                ))
                .insert(Node {
                    width: Val::Px(190.0),
                    height: Val::Px(48.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_child(text(&fonts, "End the month", true, 22.0, PAPER))
                .observe(
                    |_: On<PointerClick>,
                     mut session: ResMut<Session>,
                     mut screen: ResMut<Screen>| {
                        ui::end_month(&mut session, &mut screen);
                    },
                );
            });
        }
    }
}
