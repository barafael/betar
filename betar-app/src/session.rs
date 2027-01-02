//! The running game. The state only changes through [`Session::submit`], which
//! also records the effect; a network layer would hook in there.

use betar_rules::{
    Dice, Effect, GameState, Goal, Intent, Order, Posture, RegionId, apply_effect, rome, scenario,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use std::sync::OnceLock;

/// Pause between Roman moves, so they can be followed.
const ROMAN_PACE: f32 = 0.6;

/// Whether any column is still on the road. Rome hands the month back only
/// once they have all arrived.
#[derive(Resource, Default, PartialEq)]
pub struct Marching(pub bool);

/// A new game has begun: what the view remembers of the old one goes.
#[derive(Message)]
pub struct NewGame;

/// Whatever the player looks at, which is not part of the game.
#[derive(Resource, PartialEq)]
pub struct Screen {
    pub selected: Option<RegionId>,
    pub show_help: bool,
    /// The month's dilemma is set aside to look at the map first.
    pub dilemma_aside: bool,
    /// Once the war is over: the page of what came after it in history.
    pub aftermath: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            selected: None,
            show_help: true,
            dilemma_aside: false,
            aftermath: false,
        }
    }
}

/// The game. It changes only when the game does, so systems can follow it
/// with `resource_changed::<Session>`.
#[derive(Resource)]
pub struct Session {
    state: GameState,
    pub record: Vec<Effect>,
    dice: Dice,
    /// What Rome will do if the month ends now, worked out when first asked.
    forecast: OnceLock<Vec<Intent>>,
}

impl Session {
    /// The war, with fresh omens.
    pub fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        // The browser has no system clock to ask, but JavaScript does.
        #[cfg(target_arch = "wasm32")]
        let seed = (js_sys::Date::now() * 1000.0) as u64 ^ (js_sys::Math::random() * 1e9) as u64;
        Self::with(GameState::new(seed))
    }

    /// The Ascent of Beth Horon. Rome's omens are fixed; the rebels' dice
    /// still roll.
    pub fn beth_horon() -> Self {
        Self::with(scenario::beth_horon())
    }

    /// The war as it went: the film's omens and dice.
    pub fn history() -> Self {
        Self::with(betar_rules::history::start())
    }

    fn with(state: GameState) -> Self {
        Self {
            dice: Dice::new(state.seed),
            state,
            record: vec![],
            forecast: OnceLock::new(),
        }
    }

    /// The same game again, from the start.
    pub fn again(&self) -> Self {
        match self.state.goal {
            Goal::War => Self::new(),
            Goal::Train { .. } => Self::beth_horon(),
        }
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// Where every column will go first if the rebels end the month now;
    /// nothing outside their planning.
    pub fn forecast(&self) -> &[Intent] {
        self.forecast.get_or_init(|| {
            if self.state.planning() {
                rome::forecast(&self.state)
            } else {
                vec![]
            }
        })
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
            Ok(()) => {
                self.record.push(effect);
                self.forecast = OnceLock::new();
            }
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
    }

    /// Ends the month, unless its dilemma is still open: returns whether it
    /// could.
    pub fn end_month(&mut self) -> bool {
        if !self.state.planning() {
            return true;
        }
        if self.state.dilemma.is_some() {
            return false;
        }
        self.submit(Effect::EndRebelPhase);
        true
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
        let scenario = crate::arg("--scenario").is_some_and(|s| s == "beth-horon");
        app.insert_resource(if scenario {
            Session::beth_horon()
        } else {
            Session::new()
        })
        .init_resource::<Screen>()
        .init_resource::<Marching>()
        .add_message::<NewGame>()
        .add_systems(Update, play_romans);
    }
}

/// Start a new game in place of the old.
pub fn start(
    session: &mut Session,
    screen: &mut Screen,
    new_game: &mut MessageWriter<NewGame>,
    s: Session,
) {
    *session = s;
    screen.selected = None;
    screen.dilemma_aside = false;
    screen.aftermath = false;
    new_game.write(NewGame);
}

/// The game and what is shown of it, with the means to start another.
#[derive(SystemParam)]
pub struct Play<'w> {
    pub session: ResMut<'w, Session>,
    pub screen: ResMut<'w, Screen>,
    new_game: MessageWriter<'w, NewGame>,
}

impl Play<'_> {
    /// Starts another game, as [`start`] does.
    pub fn start(&mut self, s: Session) {
        start(&mut self.session, &mut self.screen, &mut self.new_game, s);
    }
}

fn play_romans(
    mut session: ResMut<Session>,
    marching: Res<Marching>,
    time: Res<Time>,
    mut wait: Local<f32>,
) {
    if !session.state().romans_moving() {
        *wait = ROMAN_PACE;
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 && session.roman_step(marching.0) {
        *wait = ROMAN_PACE;
    }
}
