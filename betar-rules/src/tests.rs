use crate::*;

type Bot = fn(&GameState) -> Option<(RegionId, Order)>;

fn play(seed: u64, bot: Bot) -> (GameState, Vec<Effect>) {
    let mut s = GameState {
        seed,
        ..GameState::default()
    };
    let mut dice = Dice::new(seed);
    let mut record = vec![];
    while s.outcome.is_none() {
        let e = match s.phase {
            Phase::Rebels => match bot(&s) {
                Some((at, order)) => Effect::Rebel {
                    at,
                    order,
                    rolls: dice.rolls(),
                },
                None => Effect::EndRebelPhase,
            },
            Phase::Romans => rome::next_effect(&s),
        };
        apply_effect(&mut s, &e).expect("legal effect");
        record.push(e);
        for r in &s.regions {
            assert!(r.fighters >= 0 && r.garrison >= 0 && r.support >= 0);
            assert!(!r.free || r.garrison == 0);
        }
        assert!(s.grain >= 0 && s.arms >= 0);
        assert!(record.len() < 5000, "endless game");
    }
    (s, record)
}

fn ok(s: &GameState, r: RegionId, o: Order) -> bool {
    preview(s, r, o).is_ok()
}

fn pick(s: &GameState, orders: &[Order]) -> Option<(RegionId, Order)> {
    orders.iter().find_map(|&o| {
        RegionId::ALL
            .into_iter()
            .filter(|&r| ok(s, r, o))
            .max_by_key(|&r| s.region(r).fighters)
            .map(|r| (r, o))
    })
}

/// Never fights.
fn passive(s: &GameState) -> Option<(RegionId, Order)> {
    pick(s, &[Order::Dig, Order::Recruit])
}

/// Always attacks, shouts about it, and never hides.
fn reckless(s: &GameState) -> Option<(RegionId, Order)> {
    pick(
        s,
        &[Order::Storm, Order::Proclaim, Order::Ambush, Order::Recruit],
    )
}

/// Strikes when it expects to win; vanishes when something stronger is close.
fn careful(s: &GameState) -> Option<(RegionId, Order)> {
    let threat = |r: RegionId| {
        s.columns
            .iter()
            .filter(|c| c.at.distance(r) <= 1)
            .map(|c| c.strength)
            .sum::<i32>()
    };
    for r in RegionId::ALL {
        let reg = s.region(r);
        if reg.exposure >= 3 && threat(r) > reg.fighters * 2 && ok(s, r, Order::Hide) {
            return Some((r, Order::Hide));
        }
        if reg.hidden()
            && ok(s, r, Order::Ambush)
            && reg.fighters >= 4
            && s.ambush_target(r)
                .is_some_and(|c| c.strength <= reg.fighters * 3 / 2)
        {
            return Some((r, Order::Ambush));
        }
    }
    if s.grain < s.upkeep() * 2
        && let Some(x) = pick(s, &[Order::Requisition])
    {
        return Some(x);
    }
    for r in RegionId::ALL {
        let reg = s.region(r);
        if ok(s, r, Order::Storm) && s.odds(r, reg.garrison, true).romans.1 >= reg.garrison {
            return Some((r, Order::Storm));
        }
        if ok(s, r, Order::Proclaim) && threat(r) <= reg.fighters {
            return Some((r, Order::Proclaim));
        }
    }
    pick(s, &[Order::Recruit, Order::Dig])
}

/// Deliberate strategy: hide vs. strike must matter. Hiding forever loses, and
/// the player who reads the situation outlasts the one who strikes at
/// everything. Winning takes more than either: see `skill`.
#[test]
fn balance() {
    let mut won = vec![];
    for (name, bot) in [
        ("passive", passive as Bot),
        ("reckless", reckless),
        ("careful", careful),
    ] {
        let games: Vec<_> = (1..=300).map(|n| play(n, bot).0).collect();
        let n = |o| games.iter().filter(|s| s.outcome == Some(o)).count();
        let mean = |f: fn(&GameState) -> i32| games.iter().map(f).sum::<i32>() as f32 / 300.0;
        println!(
            "{name}: won {} unfinished {} crushed {} | legitimacy {:.1} month {:.1} rebel dead {:.1} roman dead {:.1}",
            n(Outcome::Established),
            n(Outcome::Unfinished),
            n(Outcome::Crushed),
            mean(|s| s.legitimacy),
            mean(|s| s.month as i32),
            mean(|s| s.rebel_losses),
            mean(|s| s.roman_losses),
        );
        won.push((
            n(Outcome::Established),
            n(Outcome::Crushed),
            mean(|s| s.legitimacy),
        ));
    }
    let [passive, reckless, careful] = [won[0], won[1], won[2]];
    assert_eq!(passive.0, 0, "hiding forever must not win");
    assert!(
        careful.1 * 2 < reckless.1,
        "judgment must outlast recklessness"
    );
    assert!(careful.2 > reckless.2, "and achieve more");
    assert!(careful.0 <= 105, "rules of thumb are not enough to win");
}

/// The seed and the record reproduce the game, also after a trip through text.
#[test]
fn replay_converges() {
    let (end, record) = play(7, careful);
    let text = ron::to_string(&record).unwrap();
    let record: Vec<Effect> = ron::from_str(&text).unwrap();
    let mut s = GameState {
        seed: 7,
        ..GameState::default()
    };
    for e in &record {
        apply_effect(&mut s, e).unwrap();
    }
    assert_eq!(s, end);
}

#[test]
fn illegal_effects_change_nothing() {
    let mut s = GameState::default();
    let before = s.clone();
    let mut dice = Dice::new(1);
    let order = Effect::Rebel {
        at: RegionId::Jerusalem,
        order: Order::Dig,
        rolls: dice.rolls(),
    };
    assert_eq!(apply_effect(&mut s, &order), Err(RuleError::NoFighters));
    assert_eq!(
        apply_effect(&mut s, &Effect::EndRomanPhase),
        Err(RuleError::WrongPhase)
    );
    assert_eq!(s, before);
}

#[test]
fn attack_from_hiding_is_stronger() {
    let mut s = GameState::default();
    let hidden = s.odds(RegionId::Betar, 6, false);
    s.region_mut(RegionId::Betar).exposure = 3;
    let open = s.odds(RegionId::Betar, 6, false);
    assert!(hidden.romans.1 > open.romans.1 && hidden.rebels.1 < open.rebels.1);
}

#[test]
fn romans_ignore_hidden_rebels() {
    let mut s = GameState::default();
    assert_eq!(rome::target(&s, RegionId::Jerusalem), None);
    s.region_mut(RegionId::EinGedi).exposure = 3;
    assert_eq!(
        rome::target(&s, RegionId::Jerusalem),
        Some(RegionId::EinGedi)
    );
}

/// Every order the lookahead bot weighs: all legal ones, marching with all or
/// half of the bands, or ending the month.
fn options(s: &GameState) -> Vec<Option<(RegionId, Order)>> {
    let mut all = vec![None];
    for r in RegionId::ALL {
        let simple = [
            Order::Hide,
            Order::Dig,
            Order::Recruit,
            Order::Requisition,
            Order::Ambush,
            Order::Storm,
            Order::Proclaim,
        ];
        let f = s.region(r).fighters;
        let marches = r
            .paths()
            .flat_map(|to| [f, f / 2].map(|count| Order::March { to, count }));
        for o in simple.into_iter().chain(marches) {
            if ok(s, r, o) && !all.contains(&Some((r, o))) {
                all.push(Some((r, o)));
            }
        }
    }
    all
}

/// How well a game played on by `careful` turns out, roughly 0..1. The omens
/// of the months to come are unknown, so they are drawn afresh.
fn rollout(mut s: GameState, dice: &mut Dice) -> f32 {
    let mut month = s.month;
    while s.outcome.is_none() {
        if s.month != month {
            month = s.month;
            s.seed = dice
                .rolls::<8>()
                .iter()
                .fold(0, |h, r| h * 100 + r.percent() as u64);
        }
        let e = match s.phase {
            Phase::Rebels => match careful(&s) {
                Some((at, order)) => Effect::Rebel {
                    at,
                    order,
                    rolls: dice.rolls(),
                },
                None => Effect::EndRebelPhase,
            },
            Phase::Romans => rome::next_effect(&s),
        };
        apply_effect(&mut s, &e).expect("legal effect");
    }
    let share = s.legitimacy as f32 / TARGET as f32;
    match s.outcome {
        Some(Outcome::Established) => 1.0 + 0.01 * MONTHS.saturating_sub(s.month) as f32,
        Some(Outcome::Unfinished) => 0.2 * share,
        _ => 0.1 * share,
    }
}

/// A skilled player: tries each order, plays each out a few times, takes the
/// best. It sees what the player sees, and the dice it plays out are fresh.
fn lookahead(s: &GameState, dice: &mut Dice, tries: u32) -> Option<(RegionId, Order)> {
    let mut best = (f32::MIN, None);
    for o in options(s) {
        let mut score = 0.0;
        for _ in 0..tries {
            let mut t = s.clone();
            let e = match o {
                Some((at, order)) => Effect::Rebel {
                    at,
                    order,
                    rolls: dice.rolls(),
                },
                None => Effect::EndRebelPhase,
            };
            apply_effect(&mut t, &e).expect("legal effect");
            score += rollout(t, dice);
        }
        if score > best.0 {
            best = (score, o);
        }
    }
    best.1
}

/// Where each column would march first this Roman phase.
fn forecast(s: &GameState) -> Vec<Option<RegionId>> {
    rome::forecast(s).iter().map(|i| i.to).collect()
}

#[derive(Default)]
struct Tally {
    games: u32,
    won: u32,
    crushed: u32,
    won_by: u32,
    orders: std::collections::BTreeMap<String, u32>,
    columns: u32,
    redirected: u32,
    legitimacy: i32,
}

impl Tally {
    fn add(&mut self, s: &GameState, orders: &[Order], (columns, redirected): (u32, u32)) {
        self.games += 1;
        self.legitimacy += s.legitimacy;
        match s.outcome {
            Some(Outcome::Established) => {
                self.won += 1;
                self.won_by += s.month;
            }
            Some(Outcome::Crushed) => self.crushed += 1,
            _ => {}
        }
        for o in orders {
            let name = format!("{o:?}");
            let name = name
                .split([' ', '{'])
                .next()
                .unwrap_or_default()
                .to_string();
            *self.orders.entry(name).or_default() += 1;
        }
        self.columns += columns;
        self.redirected += redirected;
    }

    fn share(&self, order: &str) -> f32 {
        let all: u32 = self.orders.values().sum();
        100.0 * self.orders.get(order).copied().unwrap_or(0) as f32 / all.max(1) as f32
    }

    fn won(&self) -> f32 {
        100.0 * self.won as f32 / self.games as f32
    }

    fn report(&self, name: &str) {
        let mix: Vec<_> = self
            .orders
            .keys()
            .map(|k| format!("{k} {:.0}%", self.share(k)))
            .collect();
        println!(
            "{name}: {} games, won {:.0}% (by month {:.1}), crushed {:.0}%, legitimacy {:.1} | {} | orders redirected {:.0}% of {} column-months",
            self.games,
            self.won(),
            self.won_by as f32 / self.won.max(1) as f32,
            100.0 * self.crushed as f32 / self.games as f32,
            self.legitimacy as f32 / self.games as f32,
            mix.join(", "),
            100.0 * self.redirected as f32 / self.columns.max(1) as f32,
            self.columns,
        );
    }
}

/// Plays one game, noting how often the rebels' orders changed where a column
/// was about to march.
fn tally_game(seed: u64, bot: Result<Bot, u32>, tally: &mut Tally) {
    let mut s = GameState {
        seed,
        ..GameState::default()
    };
    let mut dice = Dice::new(seed);
    let mut orders = vec![];
    let (mut columns, mut redirected) = (0, 0);
    let mut planned = None;
    while s.outcome.is_none() {
        if s.phase == Phase::Rebels && planned.is_none() {
            planned = Some(forecast(&s));
        }
        let e = match s.phase {
            Phase::Rebels => {
                let choice = match bot {
                    Ok(bot) => bot(&s),
                    Err(tries) => lookahead(&s, &mut dice, tries),
                };
                match choice {
                    Some((at, order)) => {
                        orders.push(order);
                        Effect::Rebel {
                            at,
                            order,
                            rolls: dice.rolls(),
                        }
                    }
                    None => {
                        let after = forecast(&s);
                        let before = planned.take().unwrap_or_default();
                        for (a, b) in after.iter().zip(&before) {
                            columns += 1;
                            redirected += u32::from(a != b);
                        }
                        Effect::EndRebelPhase
                    }
                }
            }
            Phase::Romans => rome::next_effect(&s),
        };
        apply_effect(&mut s, &e).expect("legal effect");
    }
    tally.add(&s, &orders, (columns, redirected));
}

/// What a skilled player makes of the game, against the bands the design aims
/// for. Slow: `cargo test --release -p betar-rules -- --ignored --nocapture`.
#[test]
#[ignore]
fn skill() {
    // A ladder of skill: the same player, with ten playouts per order or
    // one. Rules of thumb that cannot plan should rarely win.
    const ENFORCE: bool = true;
    let run = |games: u64, bot: Result<Bot, u32>| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
        let parts: Vec<Tally> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    scope.spawn(move || {
                        let mut tally = Tally::default();
                        for seed in (t + 1..=games).step_by(threads as usize) {
                            tally_game(seed, bot, &mut tally);
                        }
                        tally
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("no panic"))
                .collect()
        });
        let mut all = Tally::default();
        for p in parts {
            all.games += p.games;
            all.won += p.won;
            all.crushed += p.crushed;
            all.won_by += p.won_by;
            all.columns += p.columns;
            all.redirected += p.redirected;
            all.legitimacy += p.legitimacy;
            for (k, v) in p.orders {
                *all.orders.entry(k).or_default() += v;
            }
        }
        all
    };
    let careful = run(300, Ok(careful));
    careful.report("careful");
    let middling = run(96, Err(1));
    middling.report("lookahead 1");
    let skilled = run(48, Err(10));
    skilled.report("lookahead");
    if ENFORCE {
        let by = skilled.won_by as f32 / skilled.won.max(1) as f32;
        assert!(
            (85.0..=99.0).contains(&skilled.won()),
            "a skilled player usually wins"
        );
        assert!(by >= 13.0, "but late");
        assert!(
            (10.0..=40.0).contains(&middling.won()),
            "a hasty one sometimes"
        );
        assert!(careful.won() <= 10.0, "rules of thumb are not enough");
        assert!(
            careful.crushed * 100 >= careful.games * 2,
            "the revolt can be crushed"
        );
        assert!(skilled.share("Ambush") >= 12.0, "ambushes carry the war");
        assert!(skilled.share("Storm") <= 16.0, "storming is not the way");
        assert!(
            skilled.redirected * 100 >= skilled.columns * 38,
            "the rebels move Rome"
        );
    }
}

/// Rome's dice are known in advance, so the forecast is what happens.
#[test]
fn forecast_comes_true() {
    for seed in 1..=40 {
        let mut s = GameState {
            seed,
            ..GameState::default()
        };
        let mut dice = Dice::new(seed);
        while s.outcome.is_none() {
            if s.phase == Phase::Rebels {
                match careful(&s) {
                    Some((at, order)) => {
                        let rolls = dice.rolls();
                        apply_effect(&mut s, &Effect::Rebel { at, order, rolls }).unwrap();
                    }
                    None => {
                        let foretold = rome::forecast(&s);
                        apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
                        let mut seen = vec![];
                        while s.phase == Phase::Romans && s.outcome.is_none() {
                            let e = rome::next_effect(&s);
                            if let Effect::MoveColumn { column, to } = e
                                && !seen.contains(&column)
                            {
                                seen.push(column);
                                let i = foretold.iter().find(|i| i.column == column).unwrap();
                                assert_eq!(i.to, Some(to));
                            }
                            apply_effect(&mut s, &e).unwrap();
                        }
                    }
                }
            } else {
                let e = rome::next_effect(&s);
                apply_effect(&mut s, &e).unwrap();
            }
        }
    }
}

#[test]
fn ambush_from_hiding_is_sure() {
    let odds = Odds {
        romans: (2, 5),
        rebels: (1, 3),
    };
    assert_eq!(odds.sure(), (4, 1));
}
