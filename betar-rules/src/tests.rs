use crate::*;

type Bot = fn(&GameState) -> Option<(RegionId, Order)>;

fn play(seed: u64, bot: Bot) -> (GameState, Vec<Effect>) {
    let mut s = GameState::default();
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
            Phase::Romans => rome::next_effect(&s, &mut dice),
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

/// Deliberate strategy: hide vs. strike must matter, so neither extreme may win
/// as often as the player who reads the situation.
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
        won.push(n(Outcome::Established));
    }
    assert_eq!(won[0], 0, "hiding forever must not win");
    assert!(won[2] > won[1] * 2, "judgment must beat recklessness");
    assert!((90..=240).contains(&won[2]), "winnable, but not a given");
}

/// The record alone reproduces the game, also after a trip through text.
#[test]
fn replay_converges() {
    let (end, record) = play(7, careful);
    let text = ron::to_string(&record).unwrap();
    let record: Vec<Effect> = ron::from_str(&text).unwrap();
    let mut s = GameState::default();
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
