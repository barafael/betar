//! The panels, in Bevy's own interface: the place selected, on the right;
//! on the left, this month's orders, the film's caption and the chronicle,
//! stacked by the layout so that none can lie over another. As with the
//! dialogs, each is a list of blocks worked out from the game every frame and
//! built again only when it changes, and its buttons only say what was asked.

use crate::film::Film;
use crate::hud::{self, Fonts, Lit, Panel, Tip};
use crate::session::{Screen, Session};
use crate::ui::{EDGE, FADED, INK, JUDEAN, PAPER, ROMAN, holder_look, seen};
use betar_rules::{
    GameState, Intent, MAX_EXPOSURE, MAX_NOISE, MAX_SUPPORT, MAX_TUNNELS, MAX_WRATH, ORDERS, Order,
    Posture, RegionId, STARVING, news, posture_preview, preview, rome,
};
use bevy::{ecs::system::SystemParam, prelude::*};

pub struct PanelsPlugin;

impl Plugin for PanelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asked>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (region, strip, caption, chronicle, act).chain());
    }
}

/// What a panel's button asks for.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Order(Order),
    Posture(Posture),
    Step,
    Pause,
    Leave,
}

#[derive(Resource, Default)]
struct Asked(Option<Ask>);

// The parts that stay, and are filled anew.
#[derive(Component)]
struct RegionSheet;
#[derive(Component)]
struct RegionBody;
#[derive(Component)]
struct Strip;
#[derive(Component)]
struct FilmSheet;
#[derive(Component)]
struct FilmButtons;
#[derive(Component)]
struct FilmBody;
#[derive(Component)]
struct ChronicleHead;
#[derive(Component)]
struct ChronicleBody;

fn spawn(mut commands: Commands) {
    // On the right, under the top bar, and clear of the button in the corner.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(74.0),
                right: Val::Px(14.0),
                bottom: Val::Px(82.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            c.spawn((
                RegionSheet,
                Panel("panel"),
                hud::paper_with(UiRect::all(Val::Px(12.0)), |n| {
                    n.width = Val::Px(320.0 + 24.0 + 3.0);
                    n.max_height = Val::Percent(100.0);
                    n.min_height = Val::Px(0.0);
                    n.display = Display::None;
                }),
            ))
            .with_children(|s| {
                hud::scroller(s, Val::Percent(100.0), 3.0, RegionBody);
            });
        });
    // On the left: the orders under the top bar, the film's caption under
    // them, and the chronicle at the foot; the caption gives way to it.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(64.0),
                left: Val::Px(14.0),
                bottom: Val::Px(14.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            c.spawn((
                Strip,
                Panel("strip"),
                Node {
                    column_gap: Val::Px(6.0),
                    row_gap: Val::Px(6.0),
                    flex_wrap: FlexWrap::Wrap,
                    max_width: Val::Px(1100.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            c.spawn((
                FilmSheet,
                Panel("film"),
                hud::paper_with(UiRect::all(Val::Px(14.0)), |n| {
                    n.width = Val::Px(400.0 + 28.0 + 3.0);
                    n.min_height = Val::Px(0.0);
                    n.flex_shrink = 1.0;
                    n.row_gap = Val::Px(6.0);
                    n.display = Display::None;
                }),
            ))
            .with_children(|s| {
                s.spawn((
                    FilmButtons,
                    Node {
                        column_gap: Val::Px(8.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                s.spawn(hud::rule());
                hud::scroller(s, Val::Auto, 4.0, FilmBody);
            });
            c.spawn((
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            c.spawn((
                Panel("chronicle"),
                hud::paper_with(UiRect::all(Val::Px(12.0)), |n| {
                    n.width = Val::Px(380.0 + 24.0 + 3.0);
                    n.flex_shrink = 0.0;
                }),
            ))
            .with_children(|s| {
                s.spawn((
                    ChronicleHead,
                    Node {
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Baseline,
                        ..default()
                    },
                ));
                s.spawn(hud::rule());
                hud::scroller(s, Val::Px(130.0), 2.0, ChronicleBody);
            });
        });
}

fn text(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color) -> impl Bundle {
    (Text::new(s), fonts.text(bold, size), TextColor(c))
}

/// Text across the width of its panel, centered or not, wrapping there.
fn line(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color, centered: bool) -> impl Bundle {
    let justify = if centered {
        Justify::Center
    } else {
        Justify::Left
    };
    (
        text(fonts, s, bold, size, c),
        TextLayout::justify(justify),
        Node {
            width: Val::Percent(100.0),
            ..default()
        },
    )
}

/// Text beside something in a row, wrapping at `width`. The width is given,
/// not left to the row, so that the text is measured at it and the row grows
/// to its lines.
fn rest(fonts: &Fonts, s: &str, size: f32, c: Color, width: f32) -> impl Bundle {
    (
        text(fonts, s, false, size, c),
        Node {
            max_width: Val::Px(width),
            ..default()
        },
    )
}

/// A button that asks for something, or a dead one if it cannot be pressed.
fn press<'a>(
    p: &'a mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &str,
    bold: bool,
    size: f32,
    ask: Option<Ask>,
    note: Option<(&str, Color)>,
) -> EntityCommands<'a> {
    let padding = UiRect::axes(Val::Px(6.0), Val::Px(3.0));
    let mut b = p.spawn(hud::button(Lit::plain(), padding));
    let face = |f: &mut ChildSpawnerCommands, color: Color| match note {
        Some((text, color_of_note)) => hud::noted(
            f,
            fonts,
            title,
            bold,
            size,
            color,
            hud::Note {
                text,
                color: color_of_note,
                width: 285.0,
            },
        ),
        None => hud::face(f, fonts, title, bold, size, color),
    };
    match ask {
        Some(ask) => {
            b.with_children(|f| face(f, INK)).observe(
                move |_: On<PointerClick>, mut asked: ResMut<Asked>| {
                    asked.0 = Some(ask);
                },
            );
        }
        None => {
            b.remove::<Lit>()
                .insert((
                    BackgroundColor(hud::BUTTON.with_alpha(0.45)),
                    BorderColor::all(EDGE.with_alpha(0.5)),
                ))
                .with_children(|f| face(f, EDGE));
        }
    }
    b
}

/// Builds a part again from its blocks, when they change.
fn refill<B: PartialEq + Clone>(
    commands: &mut Commands,
    part: Entity,
    shown: &mut Option<B>,
    now: B,
    spawn: impl FnOnce(&mut ChildSpawnerCommands, &B),
) -> bool {
    if shown.as_ref() == Some(&now) {
        return false;
    }
    let mut e = commands.entity(part);
    e.despawn_children();
    e.with_children(|p| spawn(p, &now));
    *shown = Some(now);
    true
}

fn shows(node: &mut Node, on: bool) {
    let display = if on { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
}

// The place selected.

/// A value in the table of the place.
#[derive(Clone, PartialEq)]
enum Value {
    /// Bold, and something said beside it.
    Bold(String, Color, Option<(String, Color, &'static str)>),
    /// Pips, and something said beside them.
    Pips(i32, i32, Color, Option<String>),
    Text(String, Color),
}

/// One thing in the panel of the place, from top to bottom.
#[derive(Clone, PartialEq)]
enum Block {
    Head(String, String, Color),
    Rule,
    Stat(&'static str, Option<&'static str>, Value),
    Say {
        text: String,
        size: f32,
        color: Color,
        bold: bool,
        tip: Option<String>,
    },
    Postures(Posture),
    Command(String, Option<Order>, String, Color),
    Trap(String, Order, String, Color),
    March(String, [(String, Order); 2]),
}

fn say(text: impl Into<String>, size: f32, color: Color) -> Block {
    Block::Say {
        text: text.into(),
        size,
        color,
        bold: false,
        tip: None,
    }
}

fn heading(text: impl Into<String>, tip: Option<&str>) -> Block {
    Block::Say {
        text: text.into(),
        size: 16.0,
        color: INK,
        bold: true,
        tip: tip.map(str::to_owned),
    }
}

fn blocks(s: &GameState, r: RegionId, intents: &[Intent]) -> Vec<Block> {
    use Block::*;
    let reg = s.region(r);
    let (status, color) = holder_look(reg.holder());
    let mut b = vec![
        Head(r.bilingual(), format!("{status}. {}", r.blurb()), color),
        Rule,
        Stat(
            "Fighters",
            None,
            Value::Bold(reg.fighters.to_string(), JUDEAN, None),
        ),
        Stat(
            "Garrison",
            None,
            Value::Bold(
                reg.garrison.to_string(),
                ROMAN,
                (reg.cut && reg.garrison > 0).then(|| {
                    (
                        format!("cut off (-{STARVING}/mo)"),
                        ROMAN,
                        "Supply cut by a nearby ambush.",
                    )
                }),
            ),
        ),
        Stat(
            "Exposure",
            Some("0-1: hidden (surprise ambush). 4-5: attacked on arrival."),
            Value::Pips(reg.exposure, MAX_EXPOSURE, ROMAN, Some(seen(reg).into())),
        ),
        Stat(
            "Tunnels",
            Some("Cover in battle, harder to find. Level 2+ can be smoked out."),
            Value::Pips(reg.tunnels, MAX_TUNNELS, INK, None),
        ),
        Stat(
            "Support",
            Some("Village goodwill; spent by foraging and recruiting."),
            Value::Pips(reg.support, MAX_SUPPORT, JUDEAN, None),
        ),
        Stat(
            "Noise",
            Some("Draws columns even while hidden (-1/mo)."),
            Value::Pips(reg.noise, MAX_NOISE, ROMAN, None),
        ),
        Stat(
            "Wrath",
            Some("Roman retaliation (-1/mo). Draws columns; empty regions lose 1 support."),
            Value::Pips(reg.wrath, MAX_WRATH, ROMAN, None),
        ),
    ];
    if reg.down > 0 {
        b.push(Stat(
            "Air",
            Some("Stale tunnel air adds +5% find chance/mo (max +20%)."),
            Value::Text(
                format!("stale ({} mo): +{}% find chance", reg.down, reg.stale()),
                ROMAN,
            ),
        ));
    }
    if reg.fighters > 0 {
        let finds = s.search_finds(r);
        b.push(Say {
            text: format!(
                "Roman search this month: {}",
                if finds { "finds you" } else { "misses you" }
            ),
            size: 14.0,
            color: if finds { ROMAN } else { FADED },
            bold: false,
            tip: Some(format!(
                "Search roll is fixed this month ({}% chance).",
                s.search_chance(r)
            )),
        });
        b.push(Rule);
        b.push(heading(
            "Standing work",
            Some("Runs at month end if no order was given here. Free."),
        ));
        b.push(Postures(reg.posture));
        let mut said = posture_preview(s, r, reg.posture);
        if reg.acted {
            said = format!("Paused this month (order given). {said}");
        }
        b.push(say(said, 14.0, INK));
    }
    b.push(Rule);
    b.push(heading(format!("Orders ({ORDERS}/month)"), None));
    for (n, order) in Order::SIMPLE.into_iter().enumerate() {
        let title = format!("{}   {}", n + 1, order.name());
        match preview(s, r, order) {
            Ok(said) => b.push(Command(title, Some(order), said, FADED)),
            Err(e) => b.push(Command(title, None, e.to_string(), EDGE)),
        }
    }
    if r.neighbors()
        .any(|road| preview(s, r, betar_rules::Order::Trap { road }).is_ok())
    {
        b.push(Rule);
        b.push(heading(
            "Trap a road   (T, 1-9)",
            Some("Quiet. Surprise-attacks the first column on this road this month."),
        ));
        for (k, road) in r.neighbors().enumerate() {
            let (said, color) = match rome::foretold_on(s, intents, r, road) {
                Some(c) => {
                    let (kill, lose) = s.trap_odds(r, road, c.strength).sure();
                    let wary = if s.wary(r, road) { " [alert]" } else { "" };
                    (
                        format!(
                            "column ({}) coming{wary}: kill {kill}, lose {lose}",
                            c.strength
                        ),
                        ROMAN,
                    )
                }
                None if s.wary(r, road) => ("none expected (road alert)".into(), FADED),
                None => ("none expected".into(), FADED),
            };
            b.push(Trap(
                format!("{} {}", k + 1, road.name()),
                betar_rules::Order::Trap { road },
                said,
                color,
            ));
        }
    }
    if r.paths()
        .any(|to| preview(s, r, betar_rules::Order::March { to, count: 1 }).is_ok())
    {
        b.push(Rule);
        b.push(heading("March   (M, place, 1 half / 2 all)", None));
        let [half, all] = crate::keys::march_counts(reg.fighters);
        for (k, to) in r.paths().enumerate() {
            let go = |count: i32, what: &str| {
                (
                    format!("{what} ({count})"),
                    betar_rules::Order::March { to, count },
                )
            };
            b.push(March(
                format!("{} {}", k + 1, to.name()),
                [go(half, "half"), go(all, "all")],
            ));
        }
    }
    b
}

/// The region's panel: its paper, and the body its blocks go in.
#[derive(SystemParam)]
struct RegionPanel<'w, 's> {
    sheet: Single<'w, 's, (Entity, &'static mut Node), With<RegionSheet>>,
    body: Single<'w, 's, Entity, With<RegionBody>>,
}

fn region(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    screen: Res<Screen>,
    film: Option<Res<Film>>,
    panel: RegionPanel,
    mut shown: Local<Option<(Option<RegionId>, Vec<Block>)>>,
) {
    // The film gives its own orders.
    let r = screen.selected.filter(|_| film.is_none());
    let RegionPanel { sheet, body } = panel;
    let (entity, mut node) = sheet.into_inner();
    shows(&mut node, r.is_some());
    // Another place: its panel slides in a little from the right.
    if r.is_some() && shown.as_ref().map(|(was, _)| *was) != Some(r) {
        commands
            .entity(entity)
            .insert(hud::Arrive::new(Vec2::new(18.0, 0.0), 1.0));
    }
    let now = match r {
        Some(r) => blocks(session.state(), r, session.forecast()),
        None => vec![],
    };
    refill(
        &mut commands,
        *body,
        &mut shown,
        (r, now),
        |p, (_, blocks)| {
            for block in blocks {
                spawn_block(p, &fonts, block);
            }
        },
    );
}

fn spawn_block(p: &mut ChildSpawnerCommands, fonts: &Fonts, block: &Block) {
    match block {
        Block::Head(name, said, color) => {
            p.spawn(line(fonts, name, true, 25.0, INK, true));
            p.spawn(line(fonts, said, false, 15.0, *color, true));
        }
        Block::Rule => {
            p.spawn(hud::rule());
        }
        Block::Stat(name, tip, value) => {
            let mut row = p.spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(14.0),
                align_items: AlignItems::Center,
                min_height: Val::Px(23.0),
                ..default()
            });
            row.with_children(|r| {
                let mut label = r.spawn((
                    text(fonts, name, false, 17.0, INK),
                    Node {
                        min_width: Val::Px(70.0),
                        ..default()
                    },
                ));
                if let Some(tip) = tip {
                    label.insert(Tip((*tip).into()));
                }
                match value {
                    Value::Bold(v, c, beside) => {
                        r.spawn(text(fonts, v, true, 17.0, *c));
                        if let Some((said, c, tip)) = beside {
                            r.spawn((text(fonts, said, false, 17.0, *c), Tip((*tip).into())));
                        }
                    }
                    Value::Pips(n, max, c, beside) => {
                        hud::pips(r, *n, *max, *c);
                        if let Some(said) = beside {
                            r.spawn(text(fonts, said, false, 14.0, INK));
                        }
                    }
                    Value::Text(said, c) => {
                        r.spawn(rest(fonts, said, 17.0, *c, 225.0));
                    }
                }
            });
        }
        Block::Say {
            text: said,
            size,
            color,
            bold,
            tip,
        } => {
            let mut e = p.spawn(line(fonts, said, *bold, *size, *color, true));
            if let Some(tip) = tip {
                e.insert(Tip(tip.clone()));
            }
        }
        Block::Postures(on) => {
            p.spawn(Node {
                column_gap: Val::Px(6.0),
                margin: UiRect::vertical(Val::Px(2.0)),
                ..default()
            })
            .with_children(|row| {
                for (k, posture) in Posture::ALL.into_iter().enumerate() {
                    row.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        ..default()
                    })
                    .with_children(|col| {
                        let padding = UiRect::axes(Val::Px(4.0), Val::Px(3.0));
                        if posture == *on {
                            col.spawn(hud::button(Lit::strong(JUDEAN), padding))
                                .with_child(text(fonts, posture.name(), false, 17.0, PAPER));
                        } else {
                            col.spawn(hud::button(Lit::plain(), padding))
                                .with_child(text(fonts, posture.name(), false, 17.0, INK))
                                .observe(move |_: On<PointerClick>, mut asked: ResMut<Asked>| {
                                    asked.0 = Some(Ask::Posture(posture));
                                });
                        }
                        col.spawn((
                            text(fonts, &format!("Shift+{}", k + 1), false, 12.0, FADED),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
                }
            });
        }
        Block::Command(title, order, said, color) => {
            let note = Some((said.as_str(), *color));
            press(p, fonts, title, false, 17.0, order.map(Ask::Order), note)
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.margin = UiRect::top(Val::Px(4.0));
                });
        }
        Block::Trap(title, order, said, color) => {
            let note = Some((said.as_str(), *color));
            press(p, fonts, title, false, 17.0, Some(Ask::Order(*order)), note)
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.margin = UiRect::top(Val::Px(4.0));
                });
        }
        Block::March(title, goes) => {
            p.spawn(Node {
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                margin: UiRect::top(Val::Px(3.0)),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    text(fonts, title, false, 17.0, INK),
                    TextLayout::no_wrap().with_justify(Justify::Center),
                    Node {
                        width: Val::Px(154.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                for (what, order) in goes {
                    press(
                        row,
                        fonts,
                        what,
                        false,
                        17.0,
                        Some(Ask::Order(*order)),
                        None,
                    )
                    .entry::<Node>()
                    .and_modify(|mut n| {
                        n.height = Val::Px(28.0);
                        n.flex_grow = 1.0;
                        n.flex_basis = Val::Px(0.0);
                    });
                }
            });
        }
    }
}

// This month's orders.

fn strip(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    part: Single<Entity, With<Strip>>,
    mut shown: Local<Option<Vec<String>>>,
) {
    let now: Vec<String> = if session.state().outcome.is_some() {
        vec![]
    } else {
        session
            .this_month()
            .map(|(at, order)| format!("{}: {}", at.name(), order.name()))
            .collect()
    };
    let before = shown.as_ref().map_or(0, Vec::len);
    refill(&mut commands, *part, &mut shown, now, |p, orders| {
        for (k, said) in orders.iter().enumerate() {
            let mut chip = p.spawn((
                hud::paper(UiRect::axes(Val::Px(9.0), Val::Px(3.0))),
                Pickable::IGNORE,
            ));
            chip.with_child((text(&fonts, said, false, 14.0, INK), Pickable::IGNORE));
            // The order just given drops into its place.
            if k >= before {
                chip.insert(hud::Arrive::new(Vec2::new(0.0, -8.0), 0.92));
            }
        }
    });
}

// The film's caption.

#[derive(Clone, PartialEq)]
struct Caption {
    over: bool,
    paused: bool,
    caption: Option<(&'static str, &'static str)>,
    choice: Option<(String, Option<String>)>,
}

#[allow(clippy::type_complexity)]
fn caption(
    mut commands: Commands,
    fonts: Res<Fonts>,
    film: Option<Res<Film>>,
    sheet: Single<(Entity, &mut Node), With<FilmSheet>>,
    buttons: Single<Entity, With<FilmButtons>>,
    body: Single<Entity, With<FilmBody>>,
    mut shown: Local<(Option<(bool, bool)>, Option<Caption>)>,
) {
    let (entity, mut node) = sheet.into_inner();
    shows(&mut node, film.is_some());
    let Some(film) = film else {
        *shown = default();
        return;
    };
    if shown.0.is_none() {
        commands
            .entity(entity)
            .insert(hud::Arrive::new(Vec2::new(-18.0, 0.0), 1.0));
    }
    let now = Caption {
        over: film.over(),
        paused: film.paused,
        caption: film.caption,
        choice: film.choice.clone(),
    };
    // The buttons first, where they stay put as the text changes.
    refill(
        &mut commands,
        *buttons,
        &mut shown.0,
        (now.over, now.paused),
        |p, &(over, paused)| {
            let keyed = |p: &mut ChildSpawnerCommands, title: &str, key: &str, ask: Ask| {
                p.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    ..default()
                })
                .with_children(|col| {
                    press(col, &fonts, title, true, 16.0, Some(ask), None);
                    if !key.is_empty() {
                        col.spawn((
                            text(&fonts, key, false, 12.0, FADED),
                            TextLayout::justify(Justify::Center),
                        ));
                    }
                });
            };
            if over {
                keyed(p, "Play the war   (Enter)", "", Ask::Leave);
            } else {
                keyed(p, "Next", "Right arrow", Ask::Step);
                keyed(
                    p,
                    if paused { "Resume" } else { "Pause" },
                    "Space",
                    Ask::Pause,
                );
                keyed(p, "Exit", "Esc", Ask::Leave);
            }
        },
    );
    refill(&mut commands, *body, &mut shown.1, now, |p, now| {
        if let Some((title, said)) = now.caption {
            p.spawn(line(&fonts, title, true, 18.0, JUDEAN, false));
            p.spawn(line(&fonts, said, false, 14.0, INK, false));
        }
        if let Some((title, answer)) = &now.choice {
            p.spawn(hud::rule());
            p.spawn(line(&fonts, "Historical event", false, 13.0, FADED, false));
            p.spawn(line(&fonts, title, true, 16.0, INK, false));
            if let Some(answer) = answer {
                p.spawn(line(
                    &fonts,
                    &format!("Choice: {answer}"),
                    false,
                    14.0,
                    INK,
                    false,
                ));
            }
        }
    });
}

// The chronicle.

fn chronicle(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    head: Single<Entity, With<ChronicleHead>>,
    mut body: Single<(Entity, &mut ScrollPosition), With<ChronicleBody>>,
    mut shown: Local<(Option<Option<String>>, Option<usize>)>,
) {
    let s = session.state();
    refill(&mut commands, *head, &mut shown.0, news(s), |p, news| {
        p.spawn(text(&fonts, "Chronicle", true, 18.0, INK));
        if let Some(news) = news {
            p.spawn(text(&fonts, news, false, 14.0, ROMAN));
        }
    });
    // The log only grows, or starts over: its length says when it changed.
    let (entity, ref mut at) = *body;
    if refill(&mut commands, entity, &mut shown.1, s.log.len(), |p, _| {
        let mut last = None;
        for (month, said) in &s.log {
            if last != Some(*month) {
                last = Some(*month);
                p.spawn(line(
                    &fonts,
                    &format!("Month {month}"),
                    true,
                    15.0,
                    FADED,
                    false,
                ));
            }
            p.spawn(line(&fonts, said, false, 15.0, INK, false));
        }
    }) {
        // To the newest, at the bottom; layout keeps it within the end.
        at.y = f32::MAX;
    }
}

/// Does what a panel's button asked for.
fn act(
    mut asked: ResMut<Asked>,
    mut session: ResMut<Session>,
    screen: Res<Screen>,
    film: Option<ResMut<Film>>,
) {
    let Some(ask) = asked.0.take() else { return };
    match (ask, film) {
        (Ask::Step, Some(mut film)) => film.step = true,
        (Ask::Pause, Some(mut film)) => film.paused = !film.paused,
        (Ask::Leave, Some(mut film)) => film.leave = true,
        (Ask::Order(order), None) => {
            if let Some(r) = screen.selected {
                session.order(r, order);
            }
        }
        (Ask::Posture(p), None) => {
            if let Some(r) = screen.selected {
                session.posture(r, p);
            }
        }
        _ => {}
    }
}
