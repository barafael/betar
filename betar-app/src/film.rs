//! The war as it went, played as a film: `betar --history`, or H in the
//! opening dialog. The beats come from `betar_rules::history`; the Romans move
//! by themselves between months, as in the game. Space pauses, the right arrow
//! (or Enter) goes on at once, Esc leaves for a game of one's own.

use crate::camera::View;
use crate::session::{self, NewGame, Screen, Session};
use betar_rules::history::{self, Beat};
use betar_rules::{Effect, Goal};
use bevy::prelude::*;

pub struct FilmPlugin;

/// The film, while it runs.
#[derive(Resource)]
pub struct Film {
    beats: Vec<Beat>,
    next: usize,
    /// Seconds until the next beat.
    wait: f32,
    pub paused: bool,
    /// The caption on screen: a heading and what the sources say.
    pub caption: Option<(&'static str, &'static str)>,
    /// The month's hard choice: its title, and once given, the answer.
    pub choice: Option<(String, Option<String>)>,
    /// Asked for by the panel's buttons: the next beat now, or leaving.
    pub step: bool,
    pub leave: bool,
}

impl Film {
    pub fn new() -> Self {
        Self {
            beats: history::script(),
            next: 0,
            wait: 1.5,
            paused: false,
            caption: None,
            choice: None,
            step: false,
            leave: false,
        }
    }

    /// Whether every beat has been played.
    pub fn over(&self) -> bool {
        self.next >= self.beats.len()
    }
}

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        if crate::has_flag("--history") {
            app.insert_resource(Session::history())
                .insert_resource(Film::new())
                .add_systems(Startup, |mut screen: ResMut<Screen>| {
                    screen.show_help = false
                });
        }
        app.add_systems(Update, (start_film, run_film).chain());
    }
}

/// How long a text takes to read.
fn reading(text: &str) -> f32 {
    2.5 + text.chars().count() as f32 / 17.0
}

/// H in the opening dialog starts the film.
fn start_film(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    film: Option<Res<Film>>,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut new_game: MessageWriter<NewGame>,
) {
    if film.is_none()
        && screen.show_help
        && session.state().goal == Goal::War
        && keys.just_pressed(KeyCode::KeyH)
    {
        session::start(&mut session, &mut screen, &mut new_game, Session::history());
        screen.show_help = false;
        commands.insert_resource(Film::new());
    }
}

// A Bevy system takes each resource it touches as an argument.
#[allow(clippy::too_many_arguments)]
fn run_film(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    film: Option<ResMut<Film>>,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut view: Single<&mut View>,
    mut new_game: MessageWriter<NewGame>,
) {
    let Some(mut film) = film else { return };
    // Leaving, or once it is over, playing on: a war of one's own.
    let leave = std::mem::take(&mut film.leave)
        || keys.just_pressed(KeyCode::Escape)
        || (film.over()
            && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]));
    if leave {
        commands.remove_resource::<Film>();
        session::start(&mut session, &mut screen, &mut new_game, Session::new());
        screen.show_help = true;
        info!("Historical replay closed. Starting new game.");
        return;
    }
    if film.over() {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        film.paused = !film.paused;
        info!("Replay {}.", if film.paused { "paused" } else { "resumed" });
    }
    let skip = std::mem::take(&mut film.step)
        || keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::Enter, KeyCode::NumpadEnter]);
    if skip {
        film.wait = 0.0;
    } else if film.paused {
        return;
    }
    // The Romans take their own time.
    if session.state().romans_moving() {
        return;
    }
    film.wait -= time.delta_secs();
    if film.wait > 0.0 {
        return;
    }
    let beat = film.beats[film.next];
    film.next += 1;
    if let Some(at) = beat.place() {
        view.focus = crate::terrain::region_pos(at).xz();
        screen.selected = Some(at);
    }
    film.wait = match beat {
        Beat::Say(title, text) => {
            film.caption = Some((title, text));
            info!("Film: {title}. {text}");
            reading(text)
        }
        Beat::Pose(p) => {
            session.submit(Effect::Pose {
                dilemma: p.map(|(dilemma, at)| betar_rules::dilemma::Pending { dilemma, at }),
            });
            let pending = session.state().dilemma;
            film.choice = pending.map(|d| (d.title().to_string(), None));
            if let Some(d) = pending {
                info!("Replay event: {}. {}", d.title(), d.text());
            }
            pending.map_or(0.0, |d| reading(d.title()) + 1.0)
        }
        Beat::Answer(k) => {
            if let (Some(d), Some((_, answer))) = (session.state().dilemma, film.choice.as_mut()) {
                let label = d.choices()[k as usize].label.to_string();
                info!("Replay choice: {label}.");
                *answer = Some(label);
            }
            session.answer(k);
            3.0
        }
        Beat::Order(at, order) => {
            session.order(at, order);
            3.0
        }
        Beat::Posture(at, posture) => {
            session.posture(at, posture);
            1.2
        }
        Beat::End => {
            film.choice = None;
            screen.selected = None;
            session.end_month();
            1.5
        }
    };
}
