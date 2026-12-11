//! The Roman commander. It only looks at what the Romans could see.

use crate::dice::Dice;
use crate::effect::Effect;
use crate::map::RegionId;
use crate::state::*;

/// The place a column at `from` should march on, if anything looks amiss.
pub fn target(s: &GameState, from: RegionId) -> Option<RegionId> {
    RegionId::ALL
        .into_iter()
        .filter(|&r| s.alarm(r) > 0)
        .max_by_key(|&r| s.alarm(r) * 2 - from.distance(r) * 3)
}

/// The next Roman effect of this phase.
pub fn next_effect(s: &GameState, dice: &mut Dice) -> Effect {
    let ready = |c: &&Column| !c.done && (!c.moved || s.region(c.at).in_plain_sight());
    let Some(c) = s.columns.iter().find(ready) else {
        return Effect::EndRomanPhase;
    };
    let column = c.id;
    let sweep = |dice: &mut Dice| Effect::Sweep {
        column,
        rolls: dice.rolls(),
    };
    if c.moved {
        return sweep(dice);
    }
    // A battered column rests behind walls first.
    if c.strength < 4 && s.region(c.at).garrison > 3 {
        return Effect::RestColumn { column };
    }
    let to = match target(s, c.at) {
        Some(t) if t == c.at => return sweep(dice),
        Some(t) => c.at.neighbors().min_by_key(|n| n.distance(t)),
        None => {
            let options: Vec<_> = c.at.neighbors().collect();
            let k = dice.roll().within((0, options.len() as i32 - 1));
            Some(options[k as usize])
        }
    };
    Effect::MoveColumn {
        column,
        to: to.expect("every region has a road"),
    }
}
