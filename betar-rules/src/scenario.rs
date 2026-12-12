//! Short puzzles on the campaign map, each built around one idea.

use crate::map::RegionId::{self, *};
use crate::state::*;

/// "The Ascent of Beth Horon": a supply train of 6 is on its way from Caesarea
/// to Jerusalem through the pass, and the legion is coming down to meet it.
/// Destroy the train before it gets through. The idea: make noise elsewhere,
/// so that the train is alone in the pass when the trap closes. See DESIGN.md,
/// section 13.
pub fn beth_horon() -> GameState {
    let mut s = GameState {
        seed: 66,
        ..GameState::default()
    };
    s.goal = Goal::Train {
        route: [Caesarea, Caesarea, BethHoron, Jerusalem],
        meet: [Jerusalem, Jerusalem, BethHoron, Jerusalem],
    };
    let place = |s: &mut GameState, r: RegionId, fighters, tunnels, support, garrison| {
        let reg = s.region_mut(r);
        *reg = Region {
            fighters,
            tunnels,
            support,
            garrison,
            ..reg.clone()
        };
    };
    place(&mut s, Caesarea, 0, 0, 0, 12);
    place(&mut s, Jerusalem, 0, 0, 0, 12);
    place(&mut s, Herodium, 0, 0, 0, 5);
    place(&mut s, Betar, 6, 1, 4, 0);
    place(&mut s, Shephelah, 4, 1, 4, 0);
    place(&mut s, EinGedi, 2, 0, 3, 0);
    place(&mut s, BethHoron, 0, 0, 2, 0);
    s.arms = 2;
    s.grain = 12;
    s.columns = vec![
        Column::new(1, Kind::Train, 6, Caesarea),
        Column::new(2, Kind::Legion, 8, Jerusalem),
    ];
    s.next_column = 3;
    s.log = vec![(
        1,
        "A supply train of 6 waits at Caesarea. In two months it climbs the pass of Beth \
         Horon; at the end of the third it reaches Jerusalem."
            .into(),
    )];
    s
}

/// The intended solution, in three orders and a posture: gather at Betar,
/// slip up the hill track while foraging at Ein Gedi draws the legion off, and
/// strike the train when it is alone in the pass.
#[test]
fn beth_horon_has_a_clean_line() {
    use crate::{Effect, Order, Roll, apply_effect, rome};
    let mut s = beth_horon();
    let order = |at, order| Effect::Rebel {
        at,
        order,
        rolls: [Roll::new(50); 2],
    };
    let months: [&[Effect]; 3] = [
        &[order(
            Shephelah,
            Order::March {
                to: Betar,
                count: 4,
            },
        )],
        &[
            order(
                Betar,
                Order::March {
                    to: BethHoron,
                    count: 10,
                },
            ),
            Effect::Posture {
                at: EinGedi,
                posture: Posture::Forage,
            },
        ],
        &[order(BethHoron, Order::Ambush)],
    ];
    for effects in months {
        for e in effects {
            apply_effect(&mut s, e).unwrap();
        }
        if s.outcome.is_some() {
            break;
        }
        apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
        rome::finish_phase(&mut s);
    }
    assert_eq!(
        s.outcome,
        Some(Outcome::Seized { clean: true }),
        "{:#?}",
        s.log
    );
}

/// An exhaustive search of every order the rebels can give, over the real
/// rules: what wins, and what the scenario teaches. Slow, and memory-hungry:
/// `cargo test --release -p betar-rules solve -- --ignored --nocapture`.
#[cfg(test)]
mod solver {
    use super::*;
    use crate::tests::{Move, candidates};
    use crate::{Effect, Order, Roll, apply_effect, preview, rome};
    use std::collections::{HashMap, HashSet};
    use std::hash::{DefaultHasher, Hash, Hasher};

    /// Moves ruled out of a search, by month.
    type Ban = fn(u32, Move) -> bool;
    type Path = Vec<(u32, Move)>;

    /// Open attacks go as badly as they can: Romans lose least, rebels most.
    /// Ambushes from hiding have sure results anyway.
    const DICE: [Roll; 2] = [Roll::new(0), Roll::new(99)];

    /// What matters for what can still happen.
    fn key(s: &GameState) -> u64 {
        let mut h = DefaultHasher::new();
        for r in &s.regions {
            (r.fighters, r.exposure, r.tunnels, r.support, r.garrison).hash(&mut h);
            (r.acted, r.noise, r.down, r.free, r.cut).hash(&mut h);
            (r.posture, r.trap).hash(&mut h);
        }
        (
            &s.columns,
            s.arms,
            s.month,
            s.orders,
            s.phase,
            s.rebel_losses,
        )
            .hash(&mut h);
        h.finish()
    }

    fn orders(s: &GameState, ban: Ban) -> Vec<Move> {
        let mut all = vec![];
        for r in RegionId::ALL {
            let f = s.region(r).fighters;
            if f > 0 {
                for p in Posture::ALL {
                    let m = Move::Posture(r, p);
                    if p != s.region(r).posture && !ban(s.month, m) {
                        all.push(m);
                    }
                }
            }
            // Nothing to weigh with no orders left.
            if s.orders == 0 {
                continue;
            }
            for o in candidates(r, &[2, 4, f]) {
                let m = Move::Order(r, o);
                if !ban(s.month, m) && preview(s, r, o).is_ok() && !all.contains(&m) {
                    all.push(m);
                }
            }
        }
        all
    }

    /// What the states kept in the search do not need.
    fn forget(mut t: GameState) -> GameState {
        t.log.clear();
        t.clashes.clear();
        t
    }

    fn give(s: &GameState, m: Move) -> GameState {
        let mut t = s.without_history();
        apply_effect(&mut t, &m.effect(|| DICE)).expect("legal order");
        forget(t)
    }

    fn romans(s: &GameState) -> GameState {
        let mut t = s.without_history();
        apply_effect(&mut t, &Effect::EndRebelPhase).expect("rebel phase");
        rome::finish_phase(&mut t);
        forget(t)
    }

    fn clean(s: &GameState) -> bool {
        s.outcome == Some(Outcome::Seized { clean: true })
    }

    /// The last month: can the train still be caught, cleanly, with at most
    /// the orders left? Only what can bring bands to bear on it is tried.
    fn finish(s: &GameState, ban: Ban, path: &mut Path) -> bool {
        if clean(s) {
            return true;
        }
        if s.outcome.is_some() {
            return false;
        }
        let Some(train) = s.train().map(|t| t.at) else {
            return false;
        };
        for m in orders(s, ban) {
            // Postures only work as the month passes, too late for the last.
            let useful = match m {
                Move::Order(_, Order::Ambush) => true,
                Move::Order(_, Order::March { to, .. }) => to.near(train) && !s.region(to).acted,
                _ => false,
            };
            if useful {
                path.push((s.month, m));
                if finish(&give(s, m), ban, path) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }

    /// A clean win, the first one found, or none. Prints the states per month.
    fn solve(start: &GameState, ban: Ban) -> Option<Path> {
        let last = start.last_month();
        let mut layer: HashMap<u64, (GameState, Path)> = HashMap::new();
        layer.insert(key(start), (start.clone(), vec![]));
        let mut tried_last = HashSet::new();
        for m in 1..last {
            let mut next: HashMap<u64, (GameState, Path)> = HashMap::new();
            let mut seen = HashSet::new();
            let mut stack: Vec<(GameState, Path)> = layer.into_values().collect();
            while let Some((s, path)) = stack.pop() {
                if clean(&s) {
                    return Some(path);
                }
                if s.outcome.is_some() {
                    continue;
                }
                for o in orders(&s, ban) {
                    let t = give(&s, o);
                    if seen.insert(key(&t)) {
                        let mut p = path.clone();
                        p.push((m, o));
                        stack.push((t, p));
                    }
                }
                let t = romans(&s);
                if t.outcome.is_some() {
                    continue;
                }
                let k = key(&t);
                if m + 1 < last {
                    next.entry(k).or_insert((t, path));
                } else if tried_last.insert(k) {
                    let mut p = path.clone();
                    if finish(&t, ban, &mut p) {
                        return Some(p);
                    }
                }
            }
            println!(
                "  month {m}: {} orders states, {} next",
                seen.len(),
                next.len() + tried_last.len()
            );
            layer = next;
        }
        None
    }

    fn show(p: &Option<Path>) -> String {
        match p {
            None => "none".into(),
            Some(p) => p
                .iter()
                .map(|(m, o)| format!("M{m} {o:?}"))
                .collect::<Vec<_>>()
                .join("; "),
        }
    }

    /// Random legal play: how often it stumbles on a clean win.
    fn random(games: u64) -> f32 {
        let mut dice = crate::Dice::new(5);
        let mut won = 0;
        for _ in 0..games {
            let mut s = beth_horon();
            while s.outcome.is_none() {
                let options = orders(&s, |_, _| false);
                // Ending the month early is one choice among the orders.
                let k = dice.roll().within((0, options.len() as i32)) as usize;
                s = match options.get(k) {
                    Some(m) => {
                        let mut t = s.clone();
                        apply_effect(&mut t, &m.effect(|| dice.rolls())).unwrap();
                        t
                    }
                    None => romans(&s),
                };
            }
            won += u32::from(clean(&s));
        }
        100.0 * won as f32 / games as f32
    }

    #[test]
    #[ignore]
    fn solve_beth_horon() {
        let start = beth_horon();
        let any = solve(&start, |_, _| false);
        println!("clean win: {}", show(&any));
        assert!(any.is_some(), "the scenario can be won cleanly");
        // A feint: anything loud before the last month.
        let no_feint = solve(&start, |month, m| {
            month < 3
                && matches!(
                    m,
                    Move::Posture(_, Posture::Forage | Posture::Recruit)
                        | Move::Order(_, Order::Storm)
                )
        });
        println!("without a feint: {}", show(&no_feint));
        assert!(no_feint.is_none(), "it takes a feint");
        let no_march = solve(&start, |_, m| {
            matches!(m, Move::Order(_, Order::March { .. }))
        });
        println!("without a march: {}", show(&no_march));
        assert!(no_march.is_none(), "and moving bands into place");
        let luck = random(100_000);
        println!("random play wins cleanly {luck:.3}% of the time");
        assert!(luck < 1.0, "it cannot be stumbled into");
    }
}
