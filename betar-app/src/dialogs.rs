//! The dialogs, in Bevy's own interface: the briefing, the month's hard
//! choice, and the ending measured against history. Each dialog is a list of
//! blocks worked out from the game every frame, and built again only when
//! that list changes. Its buttons only say what was asked for; one system
//! then does it, as the keys do.

use crate::film::Film;
use crate::hud::{self, Fonts, Lit, Panel, Tip};
use crate::session::{self, NewGame, Screen, Session};
use crate::ui::{EDGE, FADED, INK, JUDEAN, PAPER, ROMAN};
use betar_rules::reckoning::{AFTERMATH, Reckoning, Verdict, after, reckon};
use betar_rules::{
    Goal, MINT_COST, MONTHS, ORDERS, Outcome, SEVERUS, SEVERUS_STRENGTH, STORMABLE, TARGET, dilemma,
};
use bevy::prelude::*;

pub struct DialogsPlugin;

impl Plugin for DialogsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asked>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (build, act).chain());
    }
}

/// What a button of a dialog asks for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Again,
    /// To the page of what came after the war, or back from it.
    After(bool),
    Begin,
    Puzzle,
    Film,
    Answer(u8),
    Aside,
}

/// What was asked for this frame, if anything.
#[derive(Resource, Default)]
struct Asked(Option<Act>);

/// A button of a dialog.
#[derive(Clone, PartialEq)]
struct Press {
    text: String,
    size: f32,
    act: Act,
    tip: Option<&'static str>,
    /// A button that cannot be pressed is drawn faded.
    can: bool,
    /// Plain text, not bold, and faded: the button that sets a choice aside.
    quiet: bool,
    /// What pressing it does, written small inside the button.
    note: Option<(String, Color)>,
}

impl Press {
    fn new(text: impl Into<String>, size: f32, act: Act) -> Self {
        Self {
            text: text.into(),
            size,
            act,
            tip: None,
            can: true,
            note: None,
            quiet: false,
        }
    }
}

/// One thing in a dialog, from top to bottom.
#[derive(Clone, PartialEq)]
enum Block {
    Title(String),
    Text(String, Color),
    /// Bold, as the goal of the war.
    Lead(String, Color, f32),
    Small(String, Color),
    Rule,
    Measures(Vec<Row>),
    /// What came after the war in history: headings and what is told.
    Annals(&'static [(&'static str, &'static str)]),
    /// One button the width of the dialog.
    Wide(Press),
    /// Buttons side by side, sharing the width.
    Row(Vec<Press>),
    /// A choice of the month, the width of the widest.
    Choice(Press),
}

/// A measure of the war: its name and verdict, what came of it, and what
/// came of it in history.
#[derive(Clone, PartialEq)]
struct Row {
    name: &'static str,
    told: &'static str,
    yours: String,
    history: String,
    color: Color,
}

fn rows(r: &Reckoning) -> Vec<Row> {
    r.measures
        .iter()
        .map(|m| Row {
            name: m.name,
            told: m.verdict.told(),
            yours: m.yours.clone(),
            history: format!("History: {}", m.history),
            color: match m.verdict {
                Verdict::Better => JUDEAN,
                Verdict::AsHistory => INK,
                Verdict::Worse => ROMAN,
            },
        })
        .collect()
}

/// The dialog the game calls for, if any.
fn blocks(session: &Session, screen: &Screen, filming: bool) -> Vec<Block> {
    use Block::*;
    let s = session.state();
    let text = |t: &str| Text(t.into(), INK);
    if let Some(outcome) = s.outcome.filter(|_| !filming) {
        let reckoning = reckon(s);
        if reckoning.is_some() && screen.aftermath {
            return vec![
                Title("After Betar".into()),
                text(after(outcome)),
                Rule,
                Annals(&AFTERMATH),
                Rule,
                Row(vec![
                    Press {
                        quiet: true,
                        ..Press::new("Back to the war   (Esc)", 17.0, Act::After(false))
                    },
                    Press::new("Play again   (Enter)", 17.0, Act::Again),
                ]),
            ];
        }
        let (title, said) = match (&reckoning, outcome) {
            (Some(r), _) => (r.title, r.text),
            (None, Outcome::Seized { clean: true }) => (
                "Supply Train Destroyed",
                "The train burns in Beth Horon before the legion can return, with minimal losses \
                 and Betar still hidden.",
            ),
            (None, Outcome::Seized { clean: false }) => (
                "Supply Train Destroyed (Costly)",
                "The train is gone, but you lost more than 2 bands or exposed Betar. Try for a \
                 cleaner ambush.",
            ),
            (None, Outcome::Escaped) => (
                "The Train Got Through",
                "The wagons reached Jerusalem under legion escort. Try drawing the legion away \
                 from Beth Horon first.",
            ),
            (None, _) => ("Revolt Crushed", "No rebel fighters remain."),
        };
        let mut b = vec![Title(title.into()), text(said)];
        if let Some(r) = &reckoning {
            b.extend([Rule, Lead(r.summary(), INK, 17.0), Measures(rows(r)), Rule]);
        }
        b.push(text(&format!(
            "Roman losses: {}   |   Rebel losses: {}",
            s.roman_losses, s.rebel_losses
        )));
        if reckoning.is_some() {
            b.push(Row(vec![
                Press {
                    tip: Some("What history records after the fall of Betar."),
                    ..Press::new("What came after   (A)", 19.0, Act::After(true))
                },
                Press::new("Play again   (Enter)", 19.0, Act::Again),
            ]));
        } else {
            b.push(Wide(Press::new("Play again   (Enter)", 20.0, Act::Again)));
        }
        b
    } else if screen.show_help && s.goal != Goal::War {
        vec![
            Title("The Ascent of Beth Horon".into()),
            Lead(
                "Destroy the Roman supply train before it reaches Jerusalem.".into(),
                JUDEAN,
                19.0,
            ),
            text(
                "A supply train (6) leaves Caesarea, enters Beth Horon after month 2, and reaches \
                 Jerusalem after month 3. A legion (8) marches from Jerusalem to escort it.",
            ),
            text(
                "You cannot ambush a train while a legion guards it or behind garrison walls. The \
                 legion chases loud activity (foraging, recruiting, storming). Only rebel bands \
                 can use the hill track from Betar to Beth Horon.",
            ),
            Text(
                "Clean victory: destroy the train with at most 2 bands lost and Betar hidden."
                    .into(),
                FADED,
            ),
            Wide(Press::new("Begin   (Enter)", 20.0, Act::Begin)),
        ]
    } else if screen.show_help {
        vec![
            Title("Betar: Judea, 132 CE".into()),
            text(&format!(
                "Emperor Hadrian has left the East, and Shimon ben Kosiba (Bar Kokhba) leads \
                 Judea in revolt. In month {SEVERUS}, Rome's general Julius Severus arrives from \
                 Britain with two armies of {SEVERUS_STRENGTH}, searching thoroughly and starving \
                 encircled bands."
            )),
            Lead(
                format!(
                    "Outperform history. Reach {TARGET} legitimacy in {MONTHS} months to found a \
                     state."
                ),
                JUDEAN,
                19.0,
            ),
            text(&format!(
                "Clear a garrison to liberate a region for monthly legitimacy and grain, then \
                 mint coins ({MINT_COST} silver). Only garrisons of {STORMABLE} or fewer can be \
                 stormed; starve larger ones by ambushing nearby columns. Dead Romans drop \
                 weapons and silver."
            )),
            text(
                "Open action raises exposure; red arrows show where Roman columns move next. From \
                 hiding (exposure 0-1), ambushes deal sure, stronger hits. Quiet road traps strike \
                 passing columns, though Rome marches alert on a road after being trapped once. \
                 Rome returns where it took losses (wrath) and razes villages if it finds no one.",
            ),
            text(
                "Each region runs its standing work every month unless given an order: Lie low, \
                 Dig tunnels, Forage grain, or Recruit. Fighters eat grain each month. Historical \
                 events bring choices with lasting consequences.",
            ),
            Text(
                format!(
                    "Click a region for orders ({ORDERS}/month, 1 per region) and standing work. \
                     Space: end month. Drag/WASD: pan, right-drag: rotate, wheel: zoom. Keys: Tab \
                     selects, 1-4 orders, Shift+1-4 work, T trap, M march, F1 help."
                ),
                FADED,
            ),
            Wide(Press::new("Start war   (Enter)", 21.0, Act::Begin)),
            Row(vec![
                Press {
                    tip: Some("3-month tactical puzzle: intercept a supply train in the pass."),
                    ..Press::new("Beth Horon Puzzle   (B)", 16.0, Act::Puzzle)
                },
                Press {
                    tip: Some("Watch the 132-135 CE revolt play out under the game's rules."),
                    ..Press::new("Watch Historical Replay   (H)", 16.0, Act::Film)
                },
            ]),
        ]
    } else if let Some(p) = s
        .dilemma
        .filter(|_| !filming && !screen.dilemma_aside && s.planning())
    {
        let mut b = vec![
            Small(format!("Month {} - {}", s.month, p.at.bilingual()), FADED),
            Title(p.title().into()),
            text(&p.text()),
        ];
        for (k, c) in p.choices().iter().enumerate() {
            let can = p.affordable(s, c);
            let what = dilemma::describe(&c.deltas);
            b.push(Choice(Press {
                can,
                note: Some(if can {
                    (what, FADED)
                } else {
                    (format!("{what} (cannot afford)"), EDGE)
                }),
                ..Press::new(
                    format!("{}   {}", k + 1, c.label),
                    19.0,
                    Act::Answer(k as u8),
                )
            }));
        }
        b.push(Wide(Press {
            quiet: true,
            ..Press::new("Check map first   (Esc)", 17.0, Act::Aside)
        }));
        b
    } else {
        vec![]
    }
}

/// The whole screen, to center the dialog in; it lets the pointer through.
#[derive(Component)]
struct Backdrop;

/// The dialog's paper.
#[derive(Component)]
struct Sheet;

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Backdrop,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_child((
            Sheet,
            Panel("dialog"),
            Node {
                width: Val::Px(580.0 + 2.0 * 26.0),
                padding: UiRect::all(Val::Px(26.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PAPER),
            BorderColor::all(EDGE),
            hud::Grain,
        ));
}

fn build(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    screen: Res<Screen>,
    film: Option<Res<Film>>,
    sheet: Single<(Entity, &mut Node), With<Sheet>>,
    mut shown: Local<Option<Vec<Block>>>,
) {
    let now = blocks(&session, &screen, film.is_some());
    if shown.as_ref() == Some(&now) {
        return;
    }
    let (entity, mut node) = sheet.into_inner();
    // A new dialog, not the same one changed, rises a little into place.
    let was = shown.as_ref().and_then(|b| b.first().cloned());
    if !now.is_empty() && was.as_ref() != now.first() {
        commands
            .entity(entity)
            .insert(hud::Arrive::new(Vec2::new(0.0, 14.0), 0.97));
    }
    node.display = if now.is_empty() {
        Display::None
    } else {
        Display::Flex
    };
    let mut sheet = commands.entity(entity);
    sheet.despawn_children();
    sheet.with_children(|p| {
        for block in &now {
            spawn_block(p, &fonts, block);
        }
    });
    *shown = Some(now);
}

/// A text, centered and wrapped within its box.
fn text(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color) -> impl Bundle {
    (
        Text::new(s),
        fonts.text(bold, size),
        TextColor(c),
        TextLayout::justify(Justify::Center),
    )
}

/// Text that fills the width of the dialog, so that it wraps there. The
/// width is given in pixels, a hair under the room there is: as a share of
/// its box, at the web's fractional zoom, the text was measured at one width
/// and laid out at a slightly smaller one, and a last word wrapped onto a
/// line no one had made room for.
fn full(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color) -> impl Bundle {
    (
        text(fonts, s, bold, size, c),
        Node {
            width: Val::Px(578.0),
            ..default()
        },
    )
}

fn spawn_block(p: &mut ChildSpawnerCommands, fonts: &Fonts, block: &Block) {
    match block {
        Block::Title(s) => {
            p.spawn(full(fonts, s, true, 30.0, INK));
        }
        Block::Text(s, c) => {
            p.spawn(full(fonts, s, false, 17.0, *c));
        }
        Block::Lead(s, c, size) => {
            p.spawn(full(fonts, s, true, *size, *c));
        }
        Block::Small(s, c) => {
            p.spawn(full(fonts, s, false, 14.0, *c));
        }
        Block::Rule => {
            p.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    margin: UiRect::vertical(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(EDGE.with_alpha(0.6)),
            ));
        }
        Block::Measures(rows) => {
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|t| {
                for row in rows {
                    spawn_row(t, fonts, row);
                }
            });
        }
        Block::Annals(told) => {
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.0),
                ..default()
            })
            .with_children(|t| {
                for (name, said) in told.iter() {
                    t.spawn(Node {
                        column_gap: Val::Px(16.0),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|r| {
                        r.spawn((
                            Text::new(*name),
                            fonts.text(true, 16.0),
                            TextColor(INK),
                            Node {
                                width: Val::Px(110.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ));
                        r.spawn((
                            Text::new(*said),
                            fonts.text(false, 14.0),
                            TextColor(INK),
                            Node {
                                width: Val::Px(450.0),
                                ..default()
                            },
                        ));
                    });
                }
            });
        }
        Block::Wide(press) => {
            let mut b = spawn_press(p, fonts, press);
            b.entry::<Node>().and_modify(|mut n| {
                n.align_self = AlignSelf::Stretch;
            });
            if press.quiet {
                b.entry::<Node>().and_modify(|mut n| {
                    n.align_self = AlignSelf::Center;
                    n.margin = UiRect::top(Val::Px(4.0));
                });
            }
        }
        Block::Row(presses) => {
            p.spawn(Node {
                align_self: AlignSelf::Stretch,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|r| {
                for press in presses {
                    spawn_press(r, fonts, press)
                        .entry::<Node>()
                        .and_modify(|mut n| {
                            n.flex_grow = 1.0;
                            n.flex_basis = Val::Px(0.0);
                        });
                }
            });
        }
        Block::Choice(press) => {
            spawn_press(p, fonts, press)
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.min_width = Val::Px(360.0);
                    n.margin = UiRect::top(Val::Px(4.0));
                });
        }
    }
}

/// A measure: name and verdict on the left, what came of it and history's
/// on the right, each side from the top, so that they pair up however the
/// history wraps.
fn spawn_row(t: &mut ChildSpawnerCommands, fonts: &Fonts, row: &Row) {
    let side = |width: Val, max: Val| Node {
        flex_direction: FlexDirection::Column,
        min_width: width,
        max_width: max,
        ..default()
    };
    let left = |s: &str, bold: bool, size: f32, c: Color| {
        (Text::new(s), fonts.text(bold, size), TextColor(c))
    };
    t.spawn(Node {
        column_gap: Val::Px(16.0),
        align_items: AlignItems::FlexStart,
        ..default()
    })
    .with_children(|r| {
        r.spawn(side(Val::Px(140.0), Val::Auto)).with_children(|c| {
            c.spawn(left(row.name, true, 16.0, INK));
            c.spawn(left(row.told, false, 13.0, row.color));
        });
        r.spawn(side(Val::Auto, Val::Px(400.0))).with_children(|c| {
            c.spawn(left(&row.yours, false, 16.0, row.color));
            c.spawn(left(&row.history, false, 13.0, FADED));
        });
    });
}

fn spawn_press<'a>(
    p: &'a mut ChildSpawnerCommands,
    fonts: &Fonts,
    press: &Press,
) -> EntityCommands<'a> {
    let padding = UiRect::axes(Val::Px(10.0), Val::Px(4.0));
    let (bold, color) = match (press.can, press.quiet) {
        (false, _) => (true, EDGE),
        (true, true) => (false, FADED),
        (true, false) => (true, INK),
    };
    let mut b = if press.can {
        p.spawn(hud::button(Lit::plain(), padding))
    } else {
        // A button that cannot be pressed: greyed, and dead.
        let mut b = p.spawn(hud::button(Lit::plain(), padding));
        b.remove::<Lit>().insert((
            BackgroundColor(hud::BUTTON.with_alpha(0.45)),
            BorderColor::all(EDGE.with_alpha(0.5)),
        ));
        b
    };
    b.with_children(|f| match &press.note {
        Some((note, c)) => hud::noted(
            f,
            fonts,
            &press.text,
            bold,
            press.size,
            color,
            note,
            *c,
            380.0,
        ),
        None => hud::face(f, fonts, &press.text, bold, press.size, color),
    });
    if let Some(tip) = press.tip {
        b.insert(Tip(tip.into()));
    }
    if press.can {
        let act = press.act;
        b.observe(move |_: On<PointerClick>, mut asked: ResMut<Asked>| {
            asked.0 = Some(act);
        });
    }
    b
}

/// Does what a dialog's button asked for.
fn act(
    mut commands: Commands,
    mut asked: ResMut<Asked>,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut new_game: MessageWriter<NewGame>,
    film: Option<Res<Film>>,
) {
    let Some(act) = asked.0.take() else { return };
    match act {
        Act::Again => {
            let next = session.again();
            session::start(&mut session, &mut screen, &mut new_game, next);
            screen.show_help = false;
        }
        Act::After(to) => screen.aftermath = to,
        Act::Begin => screen.show_help = false,
        Act::Puzzle => {
            session::start(
                &mut session,
                &mut screen,
                &mut new_game,
                Session::beth_horon(),
            );
        }
        Act::Film => {
            session::start(&mut session, &mut screen, &mut new_game, Session::history());
            screen.show_help = false;
            commands.insert_resource(Film::new());
        }
        // The film gives the answer history gave.
        Act::Answer(_) | Act::Aside if film.is_some() => {}
        Act::Answer(k) => {
            session.answer(k);
            screen.dilemma_aside = false;
        }
        Act::Aside => screen.dilemma_aside = true,
    }
}
