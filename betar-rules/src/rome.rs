//! The Roman commander. It only looks at what the Romans could see, and its dice
//! are the omens of the month, so what it will do can be foretold.

use crate::effect::{Effect, apply_effect};
use crate::map::RegionId;
use crate::state::*;
use serde::{Deserialize, Serialize};

/// Why a column does what it does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Why {
    /// Marching on trouble it has seen there.
    Chase(RegionId),
    /// Marching on a place where it bled, to take revenge.
    Avenge(RegionId),
    /// Searching the place it stands in.
    Search,
    /// Fresh from the road, but the rebels are in plain sight.
    Charge,
    /// Battered, resting behind walls.
    Rest,
    /// Nothing to see: on patrol.
    Patrol,
    /// Going to meet the supply train.
    Escort,
    /// Hauling grain and arms to Jerusalem.
    Haul,
}

impl Why {
    /// The reason, as the chronicle tells it.
    pub fn told(self) -> String {
        match self {
            Why::Chase(r) => format!("toward the trouble at {}", r.name()),
            Why::Avenge(r) => format!("to avenge its dead at {}", r.name()),
            Why::Search => "to search the place".into(),
            Why::Charge => "straight at the rebels in plain sight".into(),
            Why::Rest => "to rest behind the walls".into(),
            Why::Patrol => "on patrol".into(),
            Why::Escort => "to meet the supply train".into(),
            Why::Haul => "with grain and arms for Jerusalem".into(),
        }
    }
}

/// What a column will do first this Roman phase.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Intent {
    pub column: ColumnId,
    pub from: RegionId,
    /// Where it marches, or `None` if it stays.
    pub to: Option<RegionId>,
    pub why: Why,
}

impl Intent {
    /// The far end, seen from `r`, of the road it walks, if that road
    /// touches `r`.
    pub fn road_from(&self, r: RegionId) -> Option<RegionId> {
        let to = self.to?;
        if self.from == r {
            Some(to)
        } else if to == r {
            Some(self.from)
        } else {
            None
        }
    }

    /// Whether it walks the road between `a` and `b`, either way.
    pub fn walks(&self, a: RegionId, b: RegionId) -> bool {
        self.road_from(a) == Some(b)
    }
}

/// The column foretold to walk the road between `a` and `b`, if any.
pub fn foretold_on<'s>(
    s: &'s GameState,
    intents: &[Intent],
    a: RegionId,
    b: RegionId,
) -> Option<&'s Column> {
    let i = intents.iter().find(|i| i.walks(a, b))?;
    s.column(i.column)
}

/// The place a column at `from` should march on, if anything looks amiss.
pub fn target(s: &GameState, from: RegionId) -> Option<RegionId> {
    RegionId::ALL
        .into_iter()
        .filter(|&r| s.alarm(r) > 0)
        .max_by_key(|&r| s.alarm(r) * 2 - from.distance(r) * 3)
}

/// Under Severus, the faintest sign nearby is searched: a place one road away
/// (or here) that has been seen at all, or heard of.
fn sign(s: &GameState, from: RegionId) -> Option<RegionId> {
    std::iter::once(from)
        .chain(from.neighbors())
        .filter(|&r| {
            let reg = s.region(r);
            reg.exposure >= 1 || reg.noise >= 2
        })
        .max_by_key(|&r| (s.region(r).exposure + s.region(r).noise, r == from))
}

/// The scenario's Romans: the train keeps to its schedule; the legion goes to
/// meet it, unless something loud calls it away first.
fn convoy(
    s: &GameState,
    c: Column,
    route: [RegionId; 4],
    meet: [RegionId; 4],
    sweep: Effect,
) -> (Column, Effect, Why) {
    let m = (s.month as usize).min(route.len() - 1);
    let column = c.id;
    let step = |to: RegionId| {
        let next = c.at.neighbors().min_by_key(|n| n.distance(to));
        next.expect("every region has a road")
    };
    if c.kind == Kind::Train {
        return if route[m] == c.at {
            (c, Effect::Wait { column }, Why::Haul)
        } else {
            let to = step(route[m]);
            let why = Why::Haul;
            (c, Effect::MoveColumn { column, to, why }, why)
        };
    }
    let loud = RegionId::ALL
        .into_iter()
        .filter(|&r| s.region(r).noise >= 2)
        .max_by_key(|&r| s.region(r).noise * 100 - c.at.distance(r));
    let (goal, why) = match loud {
        Some(r) => (r, Why::Chase(r)),
        None => (meet[m], Why::Escort),
    };
    if goal == c.at {
        let why = if loud.is_some() { Why::Search } else { why };
        return (c, sweep, why);
    }
    let to = step(goal);
    (c, Effect::MoveColumn { column, to, why }, why)
}

/// The next place on the way from `from` to `to`, by a road where no trap
/// has sprung if there is one as short.
fn step(s: &GameState, from: RegionId, to: RegionId) -> Option<RegionId> {
    from.neighbors()
        .min_by_key(|&n| (n.distance(to), s.wary(from, n)))
}

/// What the next column to act will do, and why.
pub fn decide(s: &GameState) -> Option<(Column, Effect, Why)> {
    let ready = |c: &&Column| !c.done && (!c.moved || s.region(c.at).in_plain_sight());
    let c = s.columns.iter().find(ready)?.clone();
    let column = c.id;
    let sweep = Effect::Sweep {
        column,
        rolls: std::array::from_fn(|k| s.omen(Omen::Battle(column, k as u64))),
    };
    if c.moved {
        return Some((c, sweep, Why::Charge));
    }
    if let Goal::Train { route, meet } = s.goal {
        return Some(convoy(s, c, route, meet, sweep));
    }
    // A battered column rests behind walls first.
    if c.strength < 4 && s.region(c.at).garrison > 3 {
        return Some((c, Effect::RestColumn { column }, Why::Rest));
    }
    let target = target(s, c.at).or_else(|| s.severus().then(|| sign(s, c.at)).flatten());
    let (to, why) = match target {
        Some(t) if t == c.at => return Some((c, sweep, Why::Search)),
        Some(t) => (
            step(s, c.at, t),
            if s.region(t).wrath > 0 {
                Why::Avenge(t)
            } else {
                Why::Chase(t)
            },
        ),
        None => {
            let options: Vec<_> = c.at.neighbors().collect();
            let k = s
                .omen(Omen::Patrol(column))
                .within((0, options.len() as i32 - 1));
            (Some(options[k as usize]), Why::Patrol)
        }
    };
    let to = to.expect("every region has a road");
    Some((c, Effect::MoveColumn { column, to, why }, why))
}

/// The next Roman effect of this phase.
pub fn next_effect(s: &GameState) -> Effect {
    decide(s).map_or(Effect::EndRomanPhase, |(_, e, _)| e)
}

/// Play out the rest of the Roman phase.
pub fn finish_phase(s: &mut GameState) {
    while s.romans_moving() {
        let e = next_effect(s);
        apply_effect(s, &e).expect("Rome plays by the rules");
    }
}

/// What every column will do first, if the rebels end the month now.
pub fn forecast(s: &GameState) -> Vec<Intent> {
    let mut s = s.without_history();
    // An open dilemma is foreseen as left alone.
    s.dilemma = None;
    if s.phase == Phase::Rebels && apply_effect(&mut s, &Effect::EndRebelPhase).is_err() {
        return vec![];
    }
    let mut intents: Vec<Intent> = vec![];
    while s.romans_moving() {
        let Some((c, e, why)) = decide(&s) else { break };
        if intents.iter().all(|i| i.column != c.id) {
            let to = match e {
                Effect::MoveColumn { to, .. } => Some(to),
                _ => None,
            };
            intents.push(Intent {
                column: c.id,
                from: c.at,
                to,
                why,
            });
        }
        if apply_effect(&mut s, &e).is_err() {
            break;
        }
    }
    intents
}
