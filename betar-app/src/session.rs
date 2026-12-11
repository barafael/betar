//! The running game. The state only changes through [`Session::submit`], which
//! also records the effect; a network layer would hook in there.

use betar_rules::{Dice, Effect, GameState, Order, Phase, RegionId, apply_effect, rome};
use bevy::prelude::*;

/// Pause between Roman moves, so they can be followed.
const ROMAN_PACE: f32 = 0.6;

#[derive(Resource)]
pub struct Session {
    pub state: GameState,
    pub record: Vec<Effect>,
    pub selected: Option<RegionId>,
    pub show_help: bool,
    dice: Dice,
}

impl Session {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self {
            state: GameState::default(),
            record: vec![],
            selected: None,
            show_help: true,
            dice: Dice::new(seed),
        }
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

    pub fn end_month(&mut self) {
        if self.state.phase == Phase::Rebels && self.state.outcome.is_none() {
            self.submit(Effect::EndRebelPhase);
        }
    }

    pub fn roman_step(&mut self) {
        let effect = rome::next_effect(&self.state, &mut self.dice);
        self.submit(effect);
    }
}

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Session::new())
            .add_systems(Update, play_romans);
    }
}

fn play_romans(mut session: ResMut<Session>, time: Res<Time>, mut wait: Local<f32>) {
    if session.state.phase != Phase::Romans || session.state.outcome.is_some() {
        *wait = ROMAN_PACE;
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        *wait = ROMAN_PACE;
        session.roman_step();
    }
}
