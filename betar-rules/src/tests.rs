use crate::*;

/// One thing a player can do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Move {
    Order(RegionId, Order),
    Posture(RegionId, Posture),
    Answer(u8),
    End,
}

impl Move {
    /// The effect. Only an order takes `rolls`, for the losses if it is an
    /// attack.
    pub(crate) fn effect(self, rolls: impl FnOnce() -> [Roll; 2]) -> Effect {
        match self {
            Move::Order(at, order) => Effect::Rebel {
                at,
                order,
                rolls: rolls(),
            },
            Move::Posture(at, posture) => Effect::Posture { at, posture },
            Move::Answer(choice) => Effect::Answer { choice },
            Move::End => Effect::EndRebelPhase,
        }
    }
}

/// Every order worth weighing at `r`: the simple ones, lying in wait on each
/// road, and marching each of `counts` bands down each path. Not all of them
/// are allowed.
pub(crate) fn candidates(r: RegionId, counts: &[i32]) -> impl Iterator<Item = Order> + '_ {
    let traps = r.neighbors().map(|road| Order::Trap { road });
    let marches = r
        .paths()
        .flat_map(move |to| counts.iter().map(move |&count| Order::March { to, count }));
    Order::SIMPLE.into_iter().chain(traps).chain(marches)
}

type Bot = fn(&GameState) -> Move;

fn play(seed: u64, bot: Bot) -> (GameState, Vec<Effect>) {
    let mut s = GameState::new(seed);
    let mut dice = Dice::new(seed);
    let mut record = vec![];
    while s.outcome.is_none() {
        let e = match s.phase {
            Phase::Rebels => bot(&s).effect(|| dice.rolls()),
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

fn pick(s: &GameState, orders: &[Order]) -> Option<Move> {
    orders.iter().find_map(|&o| {
        RegionId::ALL
            .into_iter()
            .filter(|&r| ok(s, r, o))
            .max_by_key(|&r| s.region(r).fighters)
            .map(|r| Move::Order(r, o))
    })
}

/// The affordable answer to the month's dilemma that `worth` likes best.
fn answer(s: &GameState, worth: fn(&GameState, &[dilemma::Delta]) -> i32) -> Option<Move> {
    let p = s.dilemma?;
    let choices = p.choices();
    let best = (0..choices.len())
        .filter(|&k| p.affordable(s, &choices[k]))
        .max_by_key(|&k| (worth(s, &choices[k].deltas), std::cmp::Reverse(k)))
        .expect("some answer is free");
    Some(Move::Answer(best as u8))
}

/// A plain reckoning of what a dilemma's choice is worth.
fn reckon(s: &GameState, deltas: &[dilemma::Delta]) -> i32 {
    use dilemma::Delta::*;
    deltas
        .iter()
        .map(|d| match *d {
            Legitimacy(n) => 4 * n,
            Fighters(n) => 3 * n,
            Grain(n) => n * if s.grain < 2 * s.upkeep() { 2 } else { 1 },
            Arms(n) | Silver(n) => n,
            Support(n) | Tunnels(n) => 2 * n,
            Exposure(n) => -3 * n,
            Noise(n) => -n,
            Air => 2,
            Wrath(n) => -2 * n,
            Mark(_) => 0,
        })
        .sum()
}

/// What a sensible commander would set a place to.
fn sensible(s: &GameState, r: RegionId) -> Posture {
    let reg = s.region(r);
    if reg.exposure >= 2 && threat(s, r) > reg.fighters * 2 {
        Posture::LieLow
    } else if s.grain < s.upkeep() * 2 && reg.support > 0 {
        Posture::Forage
    } else if reg.tunnels < 1 {
        Posture::Dig
    } else if s.recruits(r) > 0 && reg.support >= 2 {
        Posture::Recruit
    } else if reg.tunnels < 2 {
        Posture::Dig
    } else {
        Posture::LieLow
    }
}

/// Whether a place's posture has stopped making sense.
fn wasted(s: &GameState, r: RegionId) -> bool {
    match s.region(r).posture {
        Posture::LieLow => sensible(s, r) != Posture::LieLow,
        p => posture_idle(s, r, p).is_some(),
    }
}

/// Fix the first posture that has stopped making sense.
fn tend(s: &GameState) -> Option<Move> {
    RegionId::ALL.into_iter().find_map(|r| {
        let want = sensible(s, r);
        let reg = s.region(r);
        let fix = reg.fighters > 0 && reg.posture != want && wasted(s, r);
        fix.then_some(Move::Posture(r, want))
    })
}

fn threat(s: &GameState, r: RegionId) -> i32 {
    s.columns
        .iter()
        .filter(|c| c.at.distance(r) <= 1)
        .map(|c| c.strength)
        .sum::<i32>()
}

/// Never fights.
fn passive(s: &GameState) -> Move {
    answer(s, reckon).or_else(|| tend(s)).unwrap_or(Move::End)
}

/// Always attacks, shouts about it, and never hides.
fn reckless(s: &GameState) -> Move {
    answer(s, |_, d| d.len() as i32)
        .or_else(|| {
            RegionId::ALL.into_iter().find_map(|r| {
                let reg = s.region(r);
                let want = if s.recruits(r) > 0 {
                    Posture::Recruit
                } else {
                    Posture::Forage
                };
                (reg.fighters > 0 && reg.posture != want).then_some(Move::Posture(r, want))
            })
        })
        .or_else(|| pick(s, &[Order::Storm, Order::Proclaim, Order::Ambush]))
        .unwrap_or(Move::End)
}

/// Where a column is foretold to walk a road next to `r`, the road to lie in
/// wait on, and how strong the column is.
fn foretold_road(s: &GameState, r: RegionId) -> Option<(RegionId, i32)> {
    rome::forecast(s)
        .into_iter()
        .find_map(|i| Some((i.road_from(r)?, s.column(i.column)?.strength)))
}

/// Strikes when it expects to win; vanishes when something stronger is close.
fn careful(s: &GameState) -> Move {
    if let Some(m) = answer(s, reckon).or_else(|| tend(s)) {
        return m;
    }
    for r in RegionId::ALL {
        let reg = s.region(r);
        if reg.exposure >= 3 && threat(s, r) > reg.fighters * 2 && ok(s, r, Order::Hide) {
            return Move::Order(r, Order::Hide);
        }
        if reg.hidden()
            && ok(s, r, Order::Ambush)
            && reg.fighters >= 4
            && s.ambush_target(r)
                .is_some_and(|c| c.strength <= reg.fighters * 3 / 2)
        {
            return Move::Order(r, Order::Ambush);
        }
        if let Some((road, strength)) = foretold_road(s, r)
            && reg.fighters >= 4
            && strength <= reg.fighters * 2
            && ok(s, r, Order::Trap { road })
        {
            return Move::Order(r, Order::Trap { road });
        }
    }
    for r in RegionId::ALL {
        let reg = s.region(r);
        if ok(s, r, Order::Storm) && s.odds(r, reg.garrison, true).romans.1 >= reg.garrison {
            return Move::Order(r, Order::Storm);
        }
        if ok(s, r, Order::Proclaim) && threat(s, r) <= reg.fighters {
            return Move::Order(r, Order::Proclaim);
        }
    }
    Move::End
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
        let reckonings: Vec<_> = games.iter().filter_map(reckoning::reckon).collect();
        let mut titles = std::collections::BTreeMap::<&str, u32>::new();
        for r in &reckonings {
            *titles.entry(r.title).or_default() += 1;
        }
        println!("  endings: {titles:?}");
        for k in 0..reckonings.first().map_or(0, |r| r.measures.len()) {
            let n = |v| {
                reckonings
                    .iter()
                    .filter(|r| r.measures[k].verdict == v)
                    .count()
            };
            println!(
                "  {}: better {} as {} worse {}",
                reckonings[0].measures[k].name,
                n(reckoning::Verdict::Better),
                n(reckoning::Verdict::AsHistory),
                n(reckoning::Verdict::Worse)
            );
        }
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
    let mut s = GameState::new(7);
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
        order: Order::Hide,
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

/// Every move the lookahead bot weighs: the answers to an open dilemma, or
/// else every legal order (marching with all or half of the bands), every
/// posture of a place not yet changed this month, and ending the month.
fn options(s: &GameState, changed: &[RegionId]) -> Vec<Move> {
    if let Some(p) = s.dilemma {
        let choices = p.choices();
        return (0..choices.len())
            .filter(|&k| p.affordable(s, &choices[k]))
            .map(|k| Move::Answer(k as u8))
            .collect();
    }
    let mut all = vec![Move::End];
    for r in RegionId::ALL {
        let f = s.region(r).fighters;
        if f > 0 && !changed.contains(&r) {
            for p in Posture::ALL {
                if p != s.region(r).posture {
                    all.push(Move::Posture(r, p));
                }
            }
        }
        for o in candidates(r, &[f, f / 2]) {
            if ok(s, r, o) && !all.contains(&Move::Order(r, o)) {
                all.push(Move::Order(r, o));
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
            Phase::Rebels => careful(&s).effect(|| dice.rolls()),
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

/// A skilled player: tries each move, plays each out a few times, takes the
/// best. It sees what the player sees, and the dice it plays out are fresh.
fn lookahead(s: &GameState, dice: &mut Dice, tries: u32, changed: &[RegionId]) -> Move {
    lookahead_within(s, dice, tries, changed, |_| true)
}

/// The lookahead player, weighing only the moves `allowed` lets it.
fn lookahead_within(
    s: &GameState,
    dice: &mut Dice,
    tries: u32,
    changed: &[RegionId],
    allowed: impl Fn(&Move) -> bool,
) -> Move {
    let mut best = (f32::MIN, Move::End);
    for m in options(s, changed).into_iter().filter(|m| allowed(m)) {
        let mut score = 0.0;
        for _ in 0..tries {
            let mut t = s.clone();
            apply_effect(&mut t, &m.effect(|| dice.rolls())).expect("legal effect");
            score += rollout(t, dice);
        }
        if score > best.0 {
            best = (score, m);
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
    let mut s = GameState::new(seed);
    let mut dice = Dice::new(seed);
    let mut orders = vec![];
    let (mut columns, mut redirected) = (0, 0);
    let mut planned = None;
    let mut changed = vec![];
    while s.outcome.is_none() {
        if s.phase == Phase::Rebels && planned.is_none() {
            planned = Some(forecast(&s));
            changed.clear();
        }
        let e = match s.phase {
            Phase::Rebels => {
                let m = match bot {
                    Ok(bot) => bot(&s),
                    Err(tries) => lookahead(&s, &mut dice, tries, &changed),
                };
                match m {
                    Move::Order(_, order) => orders.push(order),
                    Move::Posture(r, _) => changed.push(r),
                    Move::End => {
                        let after = forecast(&s);
                        let before = planned.take().unwrap_or_default();
                        for (a, b) in after.iter().zip(&before) {
                            columns += 1;
                            redirected += u32::from(a != b);
                        }
                    }
                    Move::Answer(_) => {}
                }
                m.effect(|| dice.rolls())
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
        assert!(
            skilled.share("Ambush") + skilled.share("Trap") >= 12.0,
            "ambushes carry the war"
        );
        assert!(skilled.share("Storm") <= 16.0, "storming is not the way");
        // Standing postures keep up their noise from month to month, so Rome
        // is already drawn before the month begins, and the orders within a
        // month turn it somewhat less often than when all noise was ordered.
        assert!(
            skilled.redirected * 100 >= skilled.columns * 30,
            "the rebels move Rome"
        );
    }
}

/// Rome's dice are known in advance, so the forecast is what happens.
#[test]
fn forecast_comes_true() {
    for seed in 1..=40 {
        let mut s = GameState::new(seed);
        let mut dice = Dice::new(seed);
        while s.outcome.is_none() {
            if s.phase == Phase::Rebels {
                match careful(&s) {
                    Move::End => {
                        let foretold = rome::forecast(&s);
                        apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
                        let mut seen = vec![];
                        while s.romans_moving() {
                            let e = rome::next_effect(&s);
                            if let Effect::MoveColumn { column, to, .. } = e
                                && !seen.contains(&column)
                            {
                                seen.push(column);
                                let i = foretold.iter().find(|i| i.column == column).unwrap();
                                assert_eq!(i.to, Some(to));
                            }
                            apply_effect(&mut s, &e).unwrap();
                        }
                    }
                    m => apply_effect(&mut s, &m.effect(|| dice.rolls())).unwrap(),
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

/// Bands lying in wait on a road strike the column that walks it, and only
/// that road.
#[test]
fn trap_springs_on_its_road() {
    let mut s = GameState::new(3);
    s.dilemma = None;
    let betar = s.region(RegionId::Betar).fighters;
    assert!(betar > 0);
    let trap = |road| Effect::Rebel {
        at: RegionId::Betar,
        order: Order::Trap { road },
        rolls: [Roll::new(50); 2],
    };
    apply_effect(&mut s, &trap(RegionId::Jerusalem)).unwrap();
    assert_eq!(s.region(RegionId::Betar).noise, 0, "lying in wait is quiet");
    apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
    let id = s.columns[0].id;
    let before = s.columns[0].strength;
    apply_effect(
        &mut s,
        &Effect::MoveColumn {
            column: id,
            to: RegionId::Betar,
            why: Why::Patrol,
        },
    )
    .unwrap();
    let after = s.column(id).map_or(0, |c| c.strength);
    assert!(after < before, "the trap struck");
    assert!(s.region(RegionId::Betar).trap.is_none(), "and is spent");
}

/// The month's dilemma must be decided before the month can end.
#[test]
fn dilemma_before_the_month_ends() {
    let mut s = GameState::new(5);
    assert!(s.dilemma.is_some(), "every month of the war brings one");
    assert_eq!(
        apply_effect(&mut s, &Effect::EndRebelPhase),
        Err(RuleError::Undecided)
    );
    apply_effect(&mut s, &Effect::Answer { choice: 1 }).unwrap();
    apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
}

/// Postures work as the month passes, but not where an order was given.
#[test]
fn postures_rest_where_orders_were_given() {
    let mut s = GameState::new(9);
    s.dilemma = None;
    let dig = |at| Effect::Posture {
        at,
        posture: Posture::Dig,
    };
    apply_effect(&mut s, &dig(RegionId::Shephelah)).unwrap();
    apply_effect(&mut s, &dig(RegionId::Herodium)).unwrap();
    let order = Effect::Rebel {
        at: RegionId::Herodium,
        order: Order::Trap {
            road: RegionId::Betar,
        },
        rolls: [Roll::new(50); 2],
    };
    apply_effect(&mut s, &order).unwrap();
    let tunnels = |s: &GameState, r| s.region(r).tunnels;
    let (shephelah, herodium) = (
        tunnels(&s, RegionId::Shephelah),
        tunnels(&s, RegionId::Herodium),
    );
    apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
    assert_eq!(tunnels(&s, RegionId::Shephelah), shephelah + 1);
    assert_eq!(tunnels(&s, RegionId::Herodium), herodium);
}

/// Plans the rebels' moves of the history film's first months: the dilemmas
/// as history has them, the orders as the lookahead player would give them.
/// Prints the beats, to be written into `history::script`. Slow:
/// `cargo test --release -p betar-rules plan_history -- --ignored --nocapture`.
#[test]
#[ignore]
fn plan_history() {
    use crate::dilemma::{Dilemma, Pending};
    use RegionId::*;
    let last: u32 = std::env::var("MONTHS")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(8);
    let tries: u32 = std::env::var("TRIES")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(12);
    let history: &[(u32, Dilemma, Option<RegionId>)] = &[
        (1, Dilemma::FlawedBlades, None),
        (2, Dilemma::Hilltops, None),
        (3, Dilemma::Gentiles, None),
        (4, Dilemma::Star, Some(Betar)),
        (5, Dilemma::Overstrike, Some(Shephelah)),
        (6, Dilemma::EinGediGrain, Some(EinGedi)),
        (7, Dilemma::FourSpecies, Some(EinGedi)),
        (8, Dilemma::Tekoa, Some(Herodium)),
    ];
    let mut s = crate::history::start();
    let mut dice = Dice::new(crate::history::SEED);
    let mut thinking = Dice::new(7);
    while s.outcome.is_none() && s.month <= last {
        let month = s.month;
        println!("        // Month {month}");
        let strongest = RegionId::ALL
            .into_iter()
            .max_by_key(|&r| (s.region(r).fighters, std::cmp::Reverse(r)))
            .unwrap();
        let pose = history
            .iter()
            .find(|h| h.0 == month)
            .map(|&(_, d, at)| (d, at.unwrap_or(strongest)));
        apply_effect(
            &mut s,
            &Effect::Pose {
                dilemma: pose.map(|(dilemma, at)| Pending { dilemma, at }),
            },
        )
        .unwrap();
        match pose {
            Some((d, at)) => println!("        Pose(Some((Dilemma::{d:?}, {at:?}))),"),
            None => println!("        Pose(None),"),
        }
        if let Some(p) = s.dilemma {
            let k = if p.affordable(&s, &p.choices()[0]) {
                0
            } else {
                1
            };
            apply_effect(&mut s, &Effect::Answer { choice: k }).unwrap();
            println!("        Answer({k}),");
        }
        let mut changed = vec![];
        loop {
            // The rebels never went near Rome's capital on the coast.
            let m = lookahead_within(&s, &mut thinking, tries, &changed, |m| {
                !matches!(
                    m,
                    Move::Order(_, Order::March { to: Caesarea, .. })
                        | Move::Order(Caesarea, _)
                        | Move::Order(_, Order::Trap { road: Caesarea })
                )
            });
            match m {
                Move::Order(r, o) => println!("        Order({r:?}, Order::{o:?}),"),
                Move::Posture(r, p) => {
                    changed.push(r);
                    println!("        Posture({r:?}, Posture::{p:?}),");
                }
                Move::Answer(_) => unreachable!("answered above"),
                Move::End => println!("        End,"),
            }
            apply_effect(&mut s, &m.effect(|| dice.rolls())).unwrap();
            if m == Move::End {
                break;
            }
        }
        rome::finish_phase(&mut s);
        for (m, line) in s.log.iter().filter(|(m, _)| *m == month) {
            println!("        // [{m}] {line}");
        }
    }
    println!(
        "// month {} legitimacy {} {:?}",
        s.month, s.legitimacy, s.outcome
    );
}

/// Rome remembers where it bled: going to ground does not stop it coming,
/// and finding no one, it burns the villages.
#[test]
fn wrath_brings_rome_back() {
    let mut s = GameState::default();
    let r = RegionId::Herodium;
    assert_eq!(rome::target(&s, RegionId::Jerusalem), None);
    s.region_mut(r).wrath = 3;
    assert_eq!(rome::target(&s, RegionId::Jerusalem), Some(r));
    let (_, e, why) = rome::decide(&{
        let mut t = s.clone();
        t.phase = Phase::Romans;
        t
    })
    .unwrap();
    assert!(matches!(e, Effect::MoveColumn { to, .. } if to == r));
    assert_eq!(why, Why::Avenge(r));
    // Nobody there: the villages pay.
    s.phase = Phase::Romans;
    s.region_mut(r).fighters = 0;
    s.columns[0].at = r;
    let support = s.region(r).support;
    let id = s.columns[0].id;
    apply_effect(
        &mut s,
        &Effect::Sweep {
            column: id,
            rolls: [Roll::new(99); 2],
        },
    )
    .unwrap();
    assert_eq!(s.region(r).support, support - 1);
    assert_eq!((s.region(r).wrath, s.razed), (0, 1));
}

/// A trap springs once at full strength on a road; after that Rome walks it
/// in battle order, and goes around it where another road is as short.
#[test]
fn rome_learns_the_roads() {
    use RegionId::*;
    let mut s = GameState::default();
    assert_eq!(
        s.trap_odds(Betar, Jerusalem, 8),
        s.trap_odds(Betar, Herodium, 8)
    );
    s.wary |= 1 << map::road(Betar, Jerusalem).unwrap();
    assert!(s.wary(Jerusalem, Betar));
    assert!(s.trap_odds(Betar, Jerusalem, 8).romans.1 < s.trap_odds(Betar, Herodium, 8).romans.1);
}

/// An answer comes back: burning Tekoa's houses brings the burned to the
/// Romans, a couple of months on.
#[test]
fn answers_come_back() {
    let mut s = GameState::new(5);
    let tekoa = dilemma::Pending {
        dilemma: dilemma::Dilemma::Tekoa,
        at: RegionId::Herodium,
    };
    apply_effect(
        &mut s,
        &Effect::Pose {
            dilemma: Some(tekoa),
        },
    )
    .unwrap();
    apply_effect(&mut s, &Effect::Answer { choice: 0 }).unwrap();
    assert!(s.marked(dilemma::Mark::BurnedTekoa));
    let mut came = None;
    while s.outcome.is_none() && came.is_none() {
        if let Some(p) = s.dilemma {
            if p.dilemma == dilemma::Dilemma::TekoaInforms {
                came = Some(s.month);
            }
            apply_effect(&mut s, &Effect::Answer { choice: 1 }).unwrap();
        }
        apply_effect(&mut s, &Effect::EndRebelPhase).unwrap();
        rome::finish_phase(&mut s);
    }
    assert_eq!(came, Some(1 + dilemma::LATER));
}

/// The war is measured against history, and doing nothing is worse.
#[test]
fn measured_against_history() {
    let (s, _) = play(4, passive);
    let r = reckoning::reckon(&s).expect("the war is over");
    assert!(r.score() < 0, "{}", r.summary());
    assert_eq!(r.measures.len(), 7);
}
