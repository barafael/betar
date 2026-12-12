//! Short puzzles on the campaign map, each built around one idea.

use crate::map::RegionId::{self, *};
use crate::state::*;

/// "The Ascent of Beth Horon": a supply train of 6 is on its way from Caesarea
/// to Jerusalem through the pass, and the legion is coming down to meet it.
/// Destroy the train before it gets through. The idea: make noise elsewhere,
/// so that the train is alone in the pass when the trap closes. See DESIGN.md,
/// section 13.
pub fn beth_horon() -> GameState {
    let mut s = GameState::new(66);
    s.dilemma = None;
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
        Column {
            id: ColumnId(1),
            strength: 6,
            at: Caesarea,
            moved: false,
            done: false,
            kind: Kind::Train,
        },
        Column {
            id: ColumnId(2),
            strength: 8,
            at: Jerusalem,
            moved: false,
            done: false,
            kind: Kind::Legion,
        },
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
        while s.phase == Phase::Romans && s.outcome.is_none() {
            let e = rome::next_effect(&s);
            apply_effect(&mut s, &e).unwrap();
        }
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
    use crate::{Effect, Order, Roll, apply_effect, preview, rome};
    use std::collections::{HashMap, HashSet};
    use std::hash::{DefaultHasher, Hash, Hasher};

    /// What the rebels can do in a place: an order, or a posture.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Act {
        Order(Order),
        Posture(Posture),
    }

    /// Acts ruled out of a search: month, place, act.
    type Ban = fn(u32, RegionId, Act) -> bool;
    type Path = Vec<(u32, RegionId, Act)>;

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

    fn orders(s: &GameState, ban: Ban) -> Vec<(RegionId, Act)> {
        let mut all = vec![];
        for r in RegionId::ALL {
            let f = s.region(r).fighters;
            if f > 0 {
                for p in Posture::ALL {
                    if p != s.region(r).posture && !ban(s.month, r, Act::Posture(p)) {
                        all.push((r, Act::Posture(p)));
                    }
                }
            }
            if s.orders == 0 {
                continue;
            }
            let simple = [Order::Hide, Order::Ambush, Order::Storm, Order::Proclaim];
            let traps = r.neighbors().map(|road| Order::Trap { road });
            let marches = r.paths().flat_map(|to| {
                let mut counts = vec![2, 4, f];
                counts.retain(|&c| (1..=f).contains(&c));
                counts.dedup();
                counts
                    .into_iter()
                    .map(move |count| Order::March { to, count })
            });
            for o in simple.into_iter().chain(traps).chain(marches) {
                let a = Act::Order(o);
                if !ban(s.month, r, a) && preview(s, r, o).is_ok() && !all.contains(&(r, a)) {
                    all.push((r, a));
                }
            }
        }
        all
    }

    fn give(s: &GameState, at: RegionId, act: Act) -> GameState {
        let mut t = s.clone();
        let e = match act {
            Act::Order(order) => Effect::Rebel {
                at,
                order,
                rolls: DICE,
            },
            Act::Posture(posture) => Effect::Posture { at, posture },
        };
        apply_effect(&mut t, &e).expect("legal order");
        t.log.clear();
        t.clashes.clear();
        t
    }

    fn romans(s: &GameState) -> GameState {
        let mut t = s.clone();
        apply_effect(&mut t, &Effect::EndRebelPhase).expect("rebel phase");
        while t.phase == Phase::Romans && t.outcome.is_none() {
            let e = rome::next_effect(&t);
            apply_effect(&mut t, &e).expect("Rome plays by the rules");
        }
        t.log.clear();
        t.clashes.clear();
        t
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
        let near = |r: RegionId| r == train || r.borders(train);
        for (r, o) in orders(s, ban) {
            // Postures only work as the month passes, too late for the last.
            let useful = match o {
                Act::Order(Order::Ambush) => true,
                Act::Order(Order::March { to, .. }) => near(to) && !s.region(to).acted,
                _ => false,
            };
            if useful {
                path.push((s.month, r, o));
                if finish(&give(s, r, o), ban, path) {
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
                for (r, o) in orders(&s, ban) {
                    let t = give(&s, r, o);
                    if seen.insert(key(&t)) {
                        let mut p = path.clone();
                        p.push((m, r, o));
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
                .map(|(m, r, o)| format!("M{m} {} {o:?}", r.name()))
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
                let options = orders(&s, |_, _, _| false);
                // Ending the month early is one choice among the orders.
                let k = dice.roll().within((0, options.len() as i32)) as usize;
                s = match options.get(k) {
                    Some(&(r, a)) => {
                        let mut t = s.clone();
                        let e = match a {
                            Act::Order(order) => Effect::Rebel {
                                at: r,
                                order,
                                rolls: dice.rolls(),
                            },
                            Act::Posture(posture) => Effect::Posture { at: r, posture },
                        };
                        apply_effect(&mut t, &e).unwrap();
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
        let any = solve(&start, |_, _, _| false);
        println!("clean win: {}", show(&any));
        assert!(any.is_some(), "the scenario can be won cleanly");
        // A feint: anything loud before the last month.
        let no_feint = solve(&start, |m, _, a| {
            m < 3
                && matches!(
                    a,
                    Act::Posture(Posture::Forage | Posture::Recruit) | Act::Order(Order::Storm)
                )
        });
        println!("without a feint: {}", show(&no_feint));
        assert!(no_feint.is_none(), "it takes a feint");
        let no_march = solve(&start, |_, _, a| {
            matches!(a, Act::Order(Order::March { .. }))
        });
        println!("without a march: {}", show(&no_march));
        assert!(no_march.is_none(), "and moving bands into place");
        let luck = random(100_000);
        println!("random play wins cleanly {luck:.3}% of the time");
        assert!(luck < 1.0, "it cannot be stumbled into");
    }
}
