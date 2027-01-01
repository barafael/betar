//! Everything the mouse can do, from the keyboard as well.
//!
//! - In a dialog: Enter or Space for its first button; in the opening one, B for
//!   the Beth Horon puzzle; in a dilemma, 1-3 to choose, Esc to look at the map
//!   first (Enter later brings it back).
//! - Tab and Shift+Tab: select the next or previous place, and look at it.
//!   Esc: let go of it.
//! - With a place selected: 1-4 give its orders; Shift+1-4 set its work (lie
//!   low, dig, forage, recruit); T then a number lies in wait on that road; M
//!   then a number marches to that place, then 1 for half or 2 for all.
//! - Space or Enter: end the month. F1: the help.

use crate::camera::View;
use crate::session::{self, NewGame, Screen, Session};
use betar_rules::{Goal, Order, Posture, RegionId, preview};
use bevy::prelude::*;

/// A move that needs one more key.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prompt {
    #[default]
    None,
    /// Which road to lie in wait on.
    Trap,
    /// Where to march.
    March,
    /// How many to march there.
    MarchHow(RegionId),
}

pub struct KeysPlugin;

impl Plugin for KeysPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Prompt>().add_systems(Update, hotkeys);
    }
}

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Half or all of the bands in a place.
pub fn march_counts(fighters: i32) -> [i32; 2] {
    [(fighters + 1) / 2, fighters]
}

/// Whether a dilemma is up over the map.
pub fn dilemma_shown(session: &Session, screen: &Screen) -> bool {
    let s = session.state();
    s.dilemma.is_some() && !screen.dilemma_aside && s.planning() && !screen.show_help
}

fn refuse(what: &str, why: impl std::fmt::Display) {
    info!("Refused: {what}: {why}");
}

pub fn hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut prompt: ResMut<Prompt>,
    mut new_game: MessageWriter<NewGame>,
    mut view: Single<&mut View>,
    film: Option<Res<crate::film::Film>>,
) {
    // The film plays itself, and has keys of its own.
    if film.is_some() {
        return;
    }
    let digit = DIGITS.iter().position(|&k| keys.just_pressed(k));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let confirm = keys.any_just_pressed([KeyCode::Space, KeyCode::Enter, KeyCode::NumpadEnter]);
    let escape = keys.just_pressed(KeyCode::Escape);

    if session.state().outcome.is_some() {
        // What came after the war, for the war and not the puzzle.
        if session.state().goal == Goal::War {
            if keys.just_pressed(KeyCode::KeyA) {
                screen.aftermath = !screen.aftermath;
            } else if escape {
                screen.aftermath = false;
            }
        }
        if confirm {
            let next = session.again();
            session::start(&mut session, &mut screen, &mut new_game, next);
            screen.show_help = false;
            *prompt = Prompt::None;
        }
        return;
    }
    if keys.just_pressed(KeyCode::F1) {
        screen.show_help = !screen.show_help;
        return;
    }
    if screen.show_help {
        if confirm || escape {
            screen.show_help = false;
        } else if keys.just_pressed(KeyCode::KeyB) && session.state().goal == Goal::War {
            session::start(
                &mut session,
                &mut screen,
                &mut new_game,
                Session::beth_horon(),
            );
            screen.show_help = true;
            *prompt = Prompt::None;
        }
        return;
    }
    if dilemma_shown(&session, &screen) {
        let p = session.state().dilemma.expect("a dilemma is shown");
        let choices = p.choices();
        if let Some(k) = digit {
            match choices.get(k) {
                Some(c) if p.affordable(session.state(), c) => {
                    session.answer(k as u8);
                    screen.dilemma_aside = false;
                }
                Some(c) => refuse(c.label, "cannot afford"),
                None => refuse("choice", format!("only {} options", choices.len())),
            }
        } else if escape {
            screen.dilemma_aside = true;
        }
        return;
    }
    if confirm {
        *prompt = Prompt::None;
        if !session.end_month() {
            screen.dilemma_aside = false;
            info!("Unresolved event this month.");
        }
        return;
    }
    if keys.just_pressed(KeyCode::Tab) {
        let all = RegionId::ALL;
        let at = screen
            .selected
            .and_then(|r| all.iter().position(|&x| x == r));
        let next = match (at, shift) {
            (None, false) => 0,
            (None, true) => all.len() - 1,
            (Some(i), false) => (i + 1) % all.len(),
            (Some(i), true) => (i + all.len() - 1) % all.len(),
        };
        screen.selected = Some(all[next]);
        view.focus = crate::terrain::region_pos(all[next]).xz();
        *prompt = Prompt::None;
        return;
    }
    if escape {
        if *prompt == Prompt::None {
            screen.selected = None;
        }
        *prompt = Prompt::None;
        return;
    }
    let Some(r) = screen.selected else {
        return;
    };
    let give = |session: &mut Session, order: Order| match preview(session.state(), r, order) {
        Ok(_) => session.order(r, order),
        Err(e) => refuse(&order.name(), e),
    };
    match *prompt {
        Prompt::None => {
            if keys.just_pressed(KeyCode::KeyT) {
                if r.neighbors()
                    .any(|road| preview(session.state(), r, Order::Trap { road }).is_ok())
                {
                    *prompt = Prompt::Trap;
                } else {
                    refuse("trap", "no road can be trapped here");
                }
            } else if keys.just_pressed(KeyCode::KeyM) {
                if r.paths()
                    .any(|to| preview(session.state(), r, Order::March { to, count: 1 }).is_ok())
                {
                    *prompt = Prompt::March;
                } else {
                    refuse("march", "no bands here can march");
                }
            } else if let Some(k) = digit.filter(|&k| k < 4) {
                if shift {
                    let p = Posture::ALL[k];
                    if session.state().region(r).fighters > 0 {
                        session.posture(r, p);
                    } else {
                        refuse(p.name(), "no bands here");
                    }
                } else {
                    give(&mut session, Order::SIMPLE[k]);
                }
            }
        }
        Prompt::Trap => {
            if let Some(road) = digit.and_then(|k| r.neighbors().nth(k)) {
                give(&mut session, Order::Trap { road });
                *prompt = Prompt::None;
            }
        }
        Prompt::March => {
            if let Some(to) = digit.and_then(|k| r.paths().nth(k)) {
                *prompt = Prompt::MarchHow(to);
            }
        }
        Prompt::MarchHow(to) => {
            if let Some(k) = digit.filter(|&k| k < 2) {
                let count = march_counts(session.state().region(r).fighters)[k];
                give(&mut session, Order::March { to, count });
                *prompt = Prompt::None;
            }
        }
    }
}
