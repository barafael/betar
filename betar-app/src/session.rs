//! The running game. The state only changes through [`Session::submit`], which
//! also records the effect; a network layer would hook in there.

use betar_rules::{
    Dice, Effect, GameState, Goal, Order, Phase, Posture, RegionId, apply_effect, rome, scenario,
};
use bevy::prelude::*;

/// Pause between Roman moves, so they can be followed.
const ROMAN_PACE: f32 = 0.6;

/// Whether any column is still on the road. Rome hands the month back only
/// once they have all arrived.
#[derive(Resource, Default, PartialEq)]
pub struct Marching(pub bool);

#[derive(Resource)]
pub struct Session {
    pub state: GameState,
    pub record: Vec<Effect>,
    pub selected: Option<RegionId>,
    pub show_help: bool,
    /// The month's dilemma is set aside to look at the map first.
    pub dilemma_aside: bool,
    dice: Dice,
}

impl Session {
    /// The war, with fresh omens.
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self::with(GameState::new(seed), seed)
    }

    /// The Ascent of Beth Horon. Rome's omens are fixed; the rebels' dice
    /// still roll.
    pub fn beth_horon() -> Self {
        Self::with(scenario::beth_horon(), 66)
    }

    fn with(state: GameState, seed: u64) -> Self {
        Self {
            state,
            record: vec![],
            selected: None,
            show_help: true,
            dilemma_aside: false,
            dice: Dice::new(seed),
        }
    }

    /// The same game again, from the start.
    pub fn again(&self) -> Self {
        match self.state.goal {
            Goal::War => Self::new(),
            Goal::Train { .. } => Self::beth_horon(),
        }
    }

    /// The orders given so far this month.
    pub fn this_month(&self) -> impl Iterator<Item = (RegionId, Order)> + '_ {
        let start = self
            .record
            .iter()
            .rposition(|e| matches!(e, Effect::EndRomanPhase))
            .map_or(0, |i| i + 1);
        self.record[start..].iter().filter_map(|e| match *e {
            Effect::Rebel { at, order, .. } => Some((at, order)),
            _ => None,
        })
    }

    pub fn submit(&mut self, effect: Effect) {
        match apply_effect(&mut self.state, &effect) {
            Ok(()) => self.record.push(effect),
            Err(e) => warn!("{effect:?}: {e}"),
        }
    }

    pub fn order(&mut self, at: RegionId, order: Order) {
        let rolls = self.dice.rolls();
        self.submit(Effect::Rebel { at, order, rolls });
    }

    pub fn posture(&mut self, at: RegionId, posture: Posture) {
        self.submit(Effect::Posture { at, posture });
    }

    pub fn answer(&mut self, choice: u8) {
        self.submit(Effect::Answer { choice });
        self.dilemma_aside = false;
    }

    /// Ends the month, unless its dilemma is still open: then it is brought
    /// back up.
    pub fn end_month(&mut self) {
        if self.state.phase != Phase::Rebels || self.state.outcome.is_some() {
            return;
        }
        if self.state.dilemma.is_some() {
            self.dilemma_aside = false;
            return;
        }
        self.submit(Effect::EndRebelPhase);
    }

    /// Rome's next move. Ending the phase waits while `marching`; returns
    /// whether a move was made.
    pub fn roman_step(&mut self, marching: bool) -> bool {
        let effect = rome::next_effect(&self.state);
        if marching && matches!(effect, Effect::EndRomanPhase) {
            return false;
        }
        self.submit(effect);
        true
    }
}

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        let args: Vec<String> = std::env::args().collect();
        let scenario = args
            .windows(2)
            .any(|w| w[0] == "--scenario" && w[1] == "beth-horon");
        app.insert_resource(if scenario {
            Session::beth_horon()
        } else {
            Session::new()
        })
        .init_resource::<Marching>()
        .add_systems(Update, play_romans);
    }
}

fn play_romans(
    mut session: ResMut<Session>,
    marching: Res<Marching>,
    time: Res<Time>,
    mut wait: Local<f32>,
) {
    if session.state.phase != Phase::Romans || session.state.outcome.is_some() {
        *wait = ROMAN_PACE;
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 && session.roman_step(marching.0) {
        *wait = ROMAN_PACE;
    }
}
