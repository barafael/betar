//! The dialogs, in Bevy's own interface: the briefing, the month's hard
//! choice, and the ending measured against history. Each dialog is a list of
//! blocks worked out from the game every frame, and built again only when
//! that list changes. Its buttons only say what was asked for; one system
//! then does it, as the keys do.

use crate::film::Film;
use crate::hud::{self, Fonts, Lit, Panel, Tip};
use crate::session::{self, NewGame, Screen, Session};
use crate::ui::{EDGE, FADED, INK, JUDEAN, PAPER, ROMAN};
use betar_rules::reckoning::{Reckoning, Verdict, reckon};
use betar_rules::{Goal, MONTHS, ORDERS, Outcome, SEVERUS, TARGET, dilemma};
use bevy::prelude::*;
use bevy_egui::egui::Color32;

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
}

impl Press {
    fn new(text: impl Into<String>, size: f32, act: Act) -> Self {
        Self {
            text: text.into(),
            size,
            act,
            tip: None,
            can: true,
            quiet: false,
        }
    }
}

/// One thing in a dialog, from top to bottom.
#[derive(Clone, PartialEq)]
enum Block {
    Title(String),
    Text(String, Color32),
    /// Bold, as the goal of the war.
    Lead(String, Color32, f32),
    Small(String, Color32),
    Rule,
    Measures(Vec<Row>),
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
    color: Color32,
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
        let (title, said) = match (&reckoning, outcome) {
            (Some(r), _) => (r.title, r.text),
            (None, Outcome::Seized { clean: true }) => (
                "The trap closes",
                "The train burns in the pass. By the time the legion climbs back up, there is \
                 nothing left but wheel ruts and ashes, and Betar was never seen. Clean.",
            ),
            (None, Outcome::Seized { clean: false }) => (
                "The train burns, at a price",
                "Jerusalem will go hungry this winter. But the cost was high: too many bands lost, \
                 or Betar seen. A cleaner way exists.",
            ),
            (None, Outcome::Escaped) => (
                "The train gets through",
                "The wagons roll into Jerusalem under the eyes of the legion. Was the legion ever \
                 drawn away from the pass?",
            ),
            (None, _) => (
                "The revolt is broken",
                "The last bands are scattered into the desert caves.",
            ),
        };
        let mut b = vec![Title(title.into()), text(said)];
        if let Some(r) = &reckoning {
            b.extend([Rule, Lead(r.summary(), INK, 17.0), Measures(rows(r)), Rule]);
        }
        b.push(text(&format!(
            "Roman bands lost: {}. Rebel bands lost: {}.",
            s.roman_losses, s.rebel_losses
        )));
        b.push(Wide(Press::new("Rise again   (Enter)", 20.0, Act::Again)));
        b
    } else if screen.show_help && s.goal != Goal::War {
        vec![
            Title("The Ascent of Beth Horon".into()),
            text(
                "A supply train of 6 waits at Caesarea with grain and arms for the legion in \
                 Jerusalem. At the end of month 2 it climbs into the pass of Beth Horon; at the \
                 end of month 3 it reaches Jerusalem. The legion, a column of 8, will come down \
                 to meet it in the pass.",
            ),
            Lead(
                "Destroy the train before it gets through.".into(),
                JUDEAN,
                19.0,
            ),
            text(
                "A train cannot be ambushed while the legion stands with it, nor behind the \
                 walls of a garrisoned town. The legion goes after the loudest place it hears of: \
                 seizing grain, recruiting, storming. Only bands can use the hill track from \
                 Betar to the pass.",
            ),
            Text(
                "Clean: the train destroyed, at most 2 bands lost, and Betar unseen.".into(),
                FADED,
            ),
            Wide(Press::new("Begin   (Enter)", 20.0, Act::Begin)),
        ]
    } else if screen.show_help {
        vec![
            Title("Judea, 132 CE".into()),
            text(&format!(
                "Hadrian is gone, and Bar Kokhba has called the country to arms. In month \
                 {SEVERUS}, Julius Severus takes command, with two great columns from Britain and \
                 the Danube. He searches patiently, and starves out places he can surround."
            )),
            Lead(
                format!(
                    "Do better than history. {TARGET} legitimacy within {MONTHS} months would \
                     found a state."
                ),
                JUDEAN,
                19.0,
            ),
            text(
                "History crushed the revolt. At the end you are measured against it: Betar, \
                 Jerusalem, Rome's dead, the villages, Rabbi Akiva, legitimacy.",
            ),
            text(
                "Raise your banner where the garrison is gone, then mint coins and hold on: every \
                 free place adds legitimacy each month. Only small garrisons can be stormed; \
                 starve the rest by ambushing the columns on their roads. Victories are sung in \
                 the villages, and dead Romans leave weapons and silver for coins.",
            ),
            text(
                "But whatever you do in the open raises exposure, and Roman columns march on what \
                 they can see. The red arrows show where they will march. From hiding (exposure 0 \
                 or 1), an ambush is sure, hits half again as hard and costs you less. Better \
                 still, lie in wait on a road a column is foretold to walk. Go to ground in time, \
                 or be ground down. Rome remembers where it bled: its wrath brings columns \
                 back even when they cannot see you, and finding no one, they burn the \
                 villages. Once caught on a road, Rome walks it in battle order.",
            ),
            text(
                "The bands in each place keep to their work month after month: lying low, \
                 digging, foraging or recruiting. Fighters eat grain. Recruits need weapons, \
                 and weapons come from dead Romans. Each month also brings one hard choice, \
                 and some answers come back to you.",
            ),
            Text(
                format!(
                    "Click a place to set its work and give orders: one per place and {ORDERS} \
                     per month. Space ends the month. Drag or WASD to move, right-drag to turn, \
                     wheel to zoom. From the keyboard: Tab picks a place, 1-4 give its \
                     orders, Shift+1-4 set its work, T lies in wait and M marches; F1 \
                     brings this back."
                ),
                FADED,
            ),
            Wide(Press::new("Begin the war   (Enter)", 21.0, Act::Begin)),
            Row(vec![
                Press {
                    tip: Some("A three-month puzzle: one supply train, one pass"),
                    ..Press::new("The Ascent of Beth Horon   (B)", 16.0, Act::Puzzle)
                },
                Press {
                    tip: Some("A film: the revolt as the sources tell it, played by the rules"),
                    ..Press::new("Watch the war as it went   (H)", 16.0, Act::Film)
                },
            ]),
        ]
    } else if let Some(p) = s
        .dilemma
        .filter(|_| !filming && !screen.dilemma_aside && s.planning())
    {
        let mut b = vec![
            Small(format!("Month {}", s.month), FADED),
            Title(p.title().into()),
            text(&p.text()),
        ];
        for (k, c) in p.choices().iter().enumerate() {
            let can = p.affordable(s, c);
            b.push(Choice(Press {
                can,
                ..Press::new(
                    format!("{}   {}", k + 1, c.label),
                    19.0,
                    Act::Answer(k as u8),
                )
            }));
            let what = dilemma::describe(&c.deltas);
            b.push(if can {
                Small(what, INK)
            } else {
                Small(format!("{what}: cannot be paid"), EDGE)
            });
        }
        b.push(Wide(Press {
            quiet: true,
            ..Press::new("Look at the map first   (Esc)", 17.0, Act::Aside)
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
            BackgroundColor(hud::color(PAPER)),
            BorderColor::all(hud::color(EDGE)),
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
fn text(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color32) -> impl Bundle {
    (
        Text::new(s),
        fonts.text(bold, size),
        TextColor(hud::color(c)),
        TextLayout::justify(Justify::Center),
    )
}

/// Text that fills the width of the dialog, so that it wraps there.
fn full(fonts: &Fonts, s: &str, bold: bool, size: f32, c: Color32) -> impl Bundle {
    (
        text(fonts, s, bold, size, c),
        Node {
            width: Val::Percent(100.0),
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
                BackgroundColor(hud::color(EDGE).with_alpha(0.6)),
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
    let left = |s: &str, bold: bool, size: f32, c: Color32| {
        (
            Text::new(s),
            fonts.text(bold, size),
            TextColor(hud::color(c)),
        )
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
        // As egui draws a button that cannot be pressed: greyed, and dead.
        let mut b = p.spawn(hud::button(Lit::plain(), padding));
        b.remove::<Lit>().insert((
            BackgroundColor(hud::color(hud::BUTTON).with_alpha(0.45)),
            BorderColor::all(hud::color(EDGE).with_alpha(0.5)),
        ));
        b
    };
    b.with_child(text(fonts, &press.text, bold, press.size, color));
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
