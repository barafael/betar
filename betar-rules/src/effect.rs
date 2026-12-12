//! Every change to the game is an [`Effect`], with its dice already rolled, so
//! applying the same effects anywhere gives the same game.

use crate::dice::Roll;
use crate::map::RegionId;
use crate::state::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Order {
    Hide,
    Ambush,
    /// Lie in wait on the road to a neighboring place, for a column that
    /// walks it during the Roman phase.
    Trap {
        road: RegionId,
    },
    Storm,
    Proclaim,
    March {
        to: RegionId,
        count: i32,
    },
}

impl Order {
    /// How loud it is: what the Romans will hear of, even from hiding.
    pub fn noise(self) -> i32 {
        match self {
            Order::Proclaim | Order::Storm => 3,
            Order::Ambush => 2,
            _ => 0,
        }
    }

    /// How much it exposes the rebels who carry it out.
    fn exposure(self) -> i32 {
        match self {
            Order::Ambush | Order::Proclaim => 2,
            Order::Storm => 3,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Effect {
    /// A rebel order. The rolls decide Roman and rebel losses, if it is an attack.
    Rebel {
        at: RegionId,
        order: Order,
        rolls: [Roll; 2],
    },
    /// Set what the bands in a place do each month. Costs no order.
    Posture {
        at: RegionId,
        posture: Posture,
    },
    /// Answer the month's dilemma.
    Answer {
        choice: u8,
    },
    EndRebelPhase,
    MoveColumn {
        column: ColumnId,
        to: RegionId,
    },
    /// Rest behind the walls of a garrisoned place.
    RestColumn {
        column: ColumnId,
    },
    /// Stay put for the month.
    Wait {
        column: ColumnId,
    },
    /// Search a region and fight what is found. Rolls: search, rebel losses, Roman losses.
    Sweep {
        column: ColumnId,
        rolls: [Roll; 3],
    },
    EndRomanPhase,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
pub enum RuleError {
    #[error("The revolt is over")]
    GameOver,
    #[error("It is the other side's turn")]
    WrongPhase,
    #[error("No orders left this month")]
    NoOrders,
    #[error("Already acted this month")]
    AlreadyActed,
    #[error("No fighters here")]
    NoFighters,
    #[error("Already hidden")]
    AlreadyHidden,
    #[error("No column within reach")]
    NoColumn,
    #[error("The column is safe behind the walls of a garrisoned town")]
    BehindWalls,
    #[error("No garrison here")]
    NoGarrison,
    #[error("A column protects the garrison")]
    GarrisonProtected,
    #[error("Only where the banner flies")]
    NotFree,
    #[error("The walls are too strong: cut its supply instead")]
    WallsTooStrong,
    #[error("Not enough silver")]
    NoSilver,
    #[error("Coins were already struck here")]
    AlreadyMinted,
    #[error("Too far")]
    TooFar,
    #[error("Not enough fighters")]
    NotEnoughFighters,
    #[error("No road leads there")]
    NoRoad,
    #[error("The month's dilemma is still to be decided")]
    Undecided,
    #[error("Nothing to decide")]
    NothingToDecide,
    #[error("Not enough to pay for it")]
    CannotAfford,
}

/// What an order would do, in words, or why it is not allowed.
pub fn preview(s: &GameState, r: RegionId, order: Order) -> Result<String, RuleError> {
    check(s, r, order)?;
    let reg = s.region(r);
    let exposed = order.exposure();
    let range = |(a, b): (i32, i32)| {
        if a == b {
            format!("{a}")
        } else {
            format!("{a}-{b}")
        }
    };
    Ok(match order {
        Order::Hide if reg.free => {
            "Exposure to 0, but the banner comes down (-2 legitimacy)".into()
        }
        Order::Hide => "Exposure to 0".into(),
        Order::Trap { road } => {
            let o = s.trap_odds(r, 6);
            format!(
                "Quiet. Strikes the first column on the road to {} this month: a column of 6 \
                 would lose {}, you {}",
                road.name(),
                o.sure().0,
                o.sure().1
            )
        }
        Order::Ambush => {
            let c = s.ambush_target(r).expect("checked");
            let o = s.odds(r, c.strength, false);
            let (kill, lose) = if reg.hidden() {
                let (k, l) = o.sure();
                (format!("{k}"), format!("{l}"))
            } else {
                (range(o.romans), range(o.rebels))
            };
            format!(
                "Column of {} at {}: kill {kill}, lose {lose}, cut the supply around it. +{exposed} exposure",
                c.strength,
                c.at.name(),
            )
        }
        Order::Storm => {
            let o = s.odds(r, reg.garrison, true);
            format!(
                "Garrison of {}: kill {}, lose {}. +{exposed} exposure",
                reg.garrison,
                range(o.romans),
                range(o.rebels)
            )
        }
        Order::Proclaim => {
            format!("+3 legitimacy, +1 support, +{exposed} exposure, -{MINT_COST} silver")
        }
        Order::March { count, .. } => format!("{count} of {} fighters leave", reg.fighters),
    })
}

fn check(s: &GameState, r: RegionId, order: Order) -> Result<(), RuleError> {
    use RuleError::*;
    if s.outcome.is_some() {
        return Err(GameOver);
    }
    if s.phase != Phase::Rebels {
        return Err(WrongPhase);
    }
    if s.orders <= 0 {
        return Err(NoOrders);
    }
    let reg = s.region(r);
    if reg.acted {
        return Err(AlreadyActed);
    }
    if reg.fighters <= 0 {
        return Err(NoFighters);
    }
    let ok = |cond: bool, e: RuleError| if cond { Ok(()) } else { Err(e) };
    match order {
        Order::Hide => ok(reg.exposure > 0 || reg.free, AlreadyHidden),
        Order::Trap { road } => ok(r.borders(road), NoRoad),
        Order::Ambush => {
            let near = s.columns.iter().any(|c| c.at == r || c.at.borders(r));
            ok(near, NoColumn)?;
            ok(s.ambush_target(r).is_some(), BehindWalls)
        }
        Order::Storm => {
            ok(reg.garrison > 0, NoGarrison)?;
            ok(s.columns.iter().all(|c| c.at != r), GarrisonProtected)?;
            ok(reg.garrison <= STORMABLE, WallsTooStrong)
        }
        Order::Proclaim => {
            ok(reg.free, NotFree)?;
            ok(!reg.minted, AlreadyMinted)?;
            ok(s.silver >= MINT_COST, NoSilver)
        }
        Order::March { to, count } => {
            ok(r.reaches(to), TooFar)?;
            ok((1..=reg.fighters).contains(&count), NotEnoughFighters)
        }
    }
}

/// Validate and apply an effect. On an error the state is unchanged.
pub fn apply_effect(s: &mut GameState, effect: &Effect) -> Result<(), RuleError> {
    if s.outcome.is_some() {
        return Err(RuleError::GameOver);
    }
    let expect = match effect {
        Effect::Rebel { .. }
        | Effect::Posture { .. }
        | Effect::Answer { .. }
        | Effect::EndRebelPhase => Phase::Rebels,
        _ => Phase::Romans,
    };
    if s.phase != expect {
        return Err(RuleError::WrongPhase);
    }
    match *effect {
        Effect::Rebel { at, order, rolls } => {
            check(s, at, order)?;
            rebel_order(s, at, order, rolls);
        }
        Effect::Posture { at, posture } => {
            if s.region(at).fighters <= 0 {
                return Err(RuleError::NoFighters);
            }
            s.region_mut(at).posture = posture;
        }
        Effect::Answer { choice } => {
            let p = s.dilemma.ok_or(RuleError::NothingToDecide)?;
            let choices = p.choices();
            let c = choices
                .get(choice as usize)
                .ok_or(RuleError::NothingToDecide)?;
            if !p.affordable(s, c) {
                return Err(RuleError::CannotAfford);
            }
            s.dilemma = None;
            crate::dilemma::apply(s, p, c);
        }
        Effect::EndRebelPhase => {
            if s.dilemma.is_some() {
                return Err(RuleError::Undecided);
            }
            work(s);
            s.phase = Phase::Romans;
        }
        Effect::MoveColumn { column, to } => {
            let i = ready_column(s, column)?;
            let why = crate::rome::decide(s)
                .filter(|(c, _, _)| c.id == column)
                .map(|(_, _, why)| why);
            let c = &mut s.columns[i];
            if c.moved {
                return Err(RuleError::AlreadyActed);
            }
            if !c.at.borders(to) {
                return Err(RuleError::TooFar);
            }
            let (from, strength, kind) = (c.at, c.strength, c.kind);
            c.at = to;
            c.moved = true;
            if let Some(why) = why {
                let who = match kind {
                    Kind::Train => format!("The supply train of {strength} rolls"),
                    Kind::Legion => format!("A column of {strength} marches"),
                };
                s.say(format!(
                    "{who} from {} to {}, {}.",
                    from.name(),
                    to.name(),
                    why.told()
                ));
            }
            spring(s, column, from, to);
        }
        Effect::RestColumn { column } => {
            let i = ready_column(s, column)?;
            if s.region(s.columns[i].at).garrison == 0 {
                return Err(RuleError::NoGarrison);
            }
            if s.columns[i].moved {
                return Err(RuleError::AlreadyActed);
            }
            s.columns[i].strength += 2;
            s.columns[i].done = true;
        }
        Effect::Wait { column } => {
            let i = ready_column(s, column)?;
            s.columns[i].done = true;
        }
        Effect::Sweep { column, rolls } => {
            let i = ready_column(s, column)?;
            // After a march, only rebels in plain sight can be attacked.
            let c = &s.columns[i];
            if c.moved && !s.region(c.at).in_plain_sight() {
                return Err(RuleError::AlreadyActed);
            }
            s.columns[i].done = true;
            sweep(s, i, rolls);
        }
        Effect::EndRomanPhase => end_month(s),
    }
    check_end(s);
    Ok(())
}

fn ready_column(s: &GameState, id: ColumnId) -> Result<usize, RuleError> {
    let i = s
        .columns
        .iter()
        .position(|c| c.id == id)
        .ok_or(RuleError::NoColumn)?;
    if s.columns[i].done {
        Err(RuleError::AlreadyActed)
    } else {
        Ok(i)
    }
}

fn expose(s: &mut GameState, r: RegionId, by: i32) {
    let reg = s.region_mut(r);
    reg.exposure = (reg.exposure + by).clamp(0, MAX_EXPOSURE);
}

fn battle(s: &mut GameState, r: RegionId, romans: i32, rebels: i32) {
    s.region_mut(r).fighters -= rebels;
    s.arms += romans;
    s.silver += romans;
    s.roman_losses += romans;
    s.rebel_losses += rebels;
}

/// A rebel attack out of `r` on Romans at `at`. Returns Roman and rebel losses.
/// Without rolls, the result is the sure one of an attack from hiding.
fn attack(
    s: &mut GameState,
    r: RegionId,
    at: RegionId,
    odds: Odds,
    rolls: Option<[Roll; 2]>,
) -> (i32, i32) {
    let (romans, rebels) = match rolls {
        Some(rolls) => (rolls[0].within(odds.romans), rolls[1].within(odds.rebels)),
        None => odds.sure(),
    };
    battle(s, r, romans, rebels);
    s.clashes.push(at);
    (romans, rebels)
}

/// The garrison is gone; if rebels are there, the place is free.
fn raise_banner(s: &mut GameState, r: RegionId) {
    if s.region(r).fighters > 0 && !s.region(r).free {
        s.region_mut(r).free = true;
        s.legitimacy += 2;
        s.say(format!("{} is free! +2 legitimacy", r.name()));
    }
}

fn lower_banner(s: &mut GameState, r: RegionId) {
    s.region_mut(r).free = false;
    s.region_mut(r).minted = false;
    s.legitimacy = (s.legitimacy - 2).max(0);
}

fn rebel_order(s: &mut GameState, r: RegionId, order: Order, rolls: [Roll; 2]) {
    s.orders -= 1;
    let reg = s.region_mut(r);
    reg.acted = true;
    reg.noise = (reg.noise + order.noise()).min(MAX_NOISE);
    let name = r.name();
    match order {
        Order::Hide => {
            s.region_mut(r).exposure = 0;
            if s.region(r).free {
                lower_banner(s, r);
            }
            s.say(format!("{name}: the fighters melt away underground."));
        }
        Order::Trap { road } => {
            s.region_mut(r).trap = Some(road);
            s.say(format!(
                "{name}: bands lie in wait on the road to {}.",
                road.name()
            ));
        }
        Order::Ambush => {
            let c = s.ambush_target(r).expect("checked").clone();
            let odds = s.odds(r, c.strength, false);
            let sure = s.region(r).hidden();
            let (romans, rebels) = attack(s, r, c.at, odds, (!sure).then_some(rolls));
            expose(s, r, order.exposure());
            s.say(format!(
                "Ambush near {}: {romans} Roman and {rebels} rebel bands lost.",
                c.at.name()
            ));
            struck(s, c.id, c.at, romans);
        }
        Order::Storm => {
            let odds = s.odds(r, s.region(r).garrison, true);
            let (romans, rebels) = attack(s, r, r, odds, Some(rolls));
            s.region_mut(r).garrison -= romans;
            expose(s, r, order.exposure());
            s.say(format!(
                "Assault on {name}: {romans} Roman and {rebels} rebel bands lost."
            ));
            if s.region(r).garrison <= 0 {
                raise_banner(s, r);
            }
        }
        Order::Proclaim => {
            s.legitimacy += 3;
            s.silver -= MINT_COST;
            let reg = s.region_mut(r);
            reg.minted = true;
            reg.support = (reg.support + 1).min(MAX_SUPPORT);
            expose(s, r, order.exposure());
            s.say(format!(
                "{name}: coins are struck, 'For the Freedom of Jerusalem'."
            ));
        }
        Order::March { to, count } => {
            s.region_mut(r).fighters -= count;
            s.region_mut(to).fighters += count;
            // Bands that were being watched are followed.
            if !s.region(r).hidden() {
                expose(s, to, 1);
            }
            s.say(format!("{count} bands march from {name} to {}.", to.name()));
        }
    }
}

/// After a column was hit: the roads around it are no longer safe for the
/// grain carts, the victory is sung, and the dead are counted.
fn struck(s: &mut GameState, id: ColumnId, at: RegionId, romans: i32) {
    for place in RegionId::ALL {
        if place == at || place.borders(at) {
            s.region_mut(place).cut = true;
        }
    }
    let glory = romans / GLORY;
    if glory > 0 {
        s.legitimacy += glory;
        s.say(format!(
            "The victory is sung in the villages. +{glory} legitimacy"
        ));
    }
    let hit = s.columns.iter_mut().find(|x| x.id == id);
    hit.expect("still there").strength -= romans;
    remove_dead_columns(s);
}

/// A column walked from `from` to `to`: bands lying in wait on that road
/// strike. A train with a legion at or next to where it goes is left alone:
/// it would come at once.
fn spring(s: &mut GameState, id: ColumnId, from: RegionId, to: RegionId) {
    let Some(c) = s.column(id).cloned() else {
        return;
    };
    let covered = c.kind == Kind::Train
        && s.columns
            .iter()
            .any(|e| e.kind == Kind::Legion && (e.at == to || e.at.borders(to)));
    if covered {
        return;
    }
    let waiting = [(from, to), (to, from)]
        .into_iter()
        .find(|&(r, road)| s.region(r).trap == Some(road) && s.region(r).fighters > 0);
    let Some((r, _)) = waiting else { return };
    s.region_mut(r).trap = None;
    let odds = s.trap_odds(r, c.strength);
    let (romans, rebels) = attack(s, r, to, odds, None);
    expose(s, r, 2);
    let reg = s.region_mut(r);
    reg.noise = (reg.noise + 2).min(MAX_NOISE);
    s.say(format!(
        "The trap on the road from {} to {} springs: {romans} Roman and {rebels} rebel bands \
         lost.",
        from.name(),
        to.name()
    ));
    struck(s, id, to, romans);
}

/// The standing work of the month, wherever no order was given.
fn work(s: &mut GameState) {
    let mut done = vec![];
    for r in RegionId::ALL {
        let reg = s.region(r);
        if reg.fighters <= 0 || reg.acted {
            continue;
        }
        let posture = reg.posture;
        match posture {
            Posture::LieLow => expose(s, r, -1),
            Posture::Dig => {
                if reg.tunnels < MAX_TUNNELS {
                    s.region_mut(r).tunnels += 1;
                    done.push(format!("tunnels deepen at {}", r.name()));
                }
            }
            Posture::Forage => {
                if reg.support > 0 {
                    let n = r.requisition();
                    s.grain += n;
                    s.region_mut(r).support -= 1;
                    done.push(format!("{} gives {n} grain", r.name()));
                }
            }
            Posture::Recruit => {
                let n = s.recruits(r);
                if n > 0 {
                    s.region_mut(r).support -= 1;
                    s.region_mut(r).fighters += n;
                    s.arms -= n;
                    expose(s, r, 1);
                    done.push(format!("{n} bands take up arms at {}", r.name()));
                }
            }
        }
        let reg = s.region_mut(r);
        reg.noise = (reg.noise + posture.noise()).min(MAX_NOISE);
    }
    if !done.is_empty() {
        let mut line = done.join("; ");
        line[..1].make_ascii_uppercase();
        s.say(format!("{line}."));
    }
}

fn remove_dead_columns(s: &mut GameState) {
    let dead: Vec<Kind> = s
        .columns
        .iter()
        .filter(|c| c.strength <= 0)
        .map(|c| c.kind)
        .collect();
    s.columns.retain(|c| c.strength > 0);
    for kind in dead {
        s.legitimacy += 2;
        s.say(match kind {
            Kind::Train => "The trap closes: the supply train burns! +2 legitimacy",
            Kind::Legion => "A Roman column is wiped out! +2 legitimacy",
        });
    }
}

/// Chance in percent that a sweep finds the rebels.
pub fn find_chance(reg: &Region) -> i32 {
    if reg.free {
        100
    } else {
        let stale = (reg.down * 5).min(MAX_STALE);
        (10 + 20 * reg.exposure - 10 * reg.tunnels + stale).clamp(0, 100)
    }
}

fn sweep(s: &mut GameState, i: usize, [search, rebel_roll, roman_roll]: [Roll; 3]) {
    let r = s.columns[i].at;
    let name = r.name();
    let strength = s.columns[i].strength;
    let reg = s.region(r).clone();
    if reg.fighters > 0 {
        let _ = search;
        if !s.search_finds(r) {
            s.say(format!("Romans search {name} and find only empty houses."));
            if rebel_roll.percent() < 50 {
                s.region_mut(r).support = (reg.support - 1).max(0);
            }
            expose(s, r, -1);
            return;
        }
        let cover = 1.0 - 0.15 * reg.tunnels as f32;
        let lost = rebel_roll
            .scale(strength as f32 * cover, 0.3, 0.65)
            .min(reg.fighters);
        let might = reg.fighters as f32 * (1.0 + 0.3 * reg.tunnels as f32);
        let kill = roman_roll.scale(might, 0.12, 0.28).min(strength);
        s.columns[i].strength -= kill;
        battle(s, r, kill, lost);
        s.clashes.push(r);
        expose(s, r, -1);
        s.say(format!(
            "Romans attack {name}: {lost} rebel and {kill} Roman bands lost."
        ));
        // Found in a deep complex, the bands are smoked out of it.
        if reg.tunnels >= 2 && s.region(r).fighters > 0 {
            let choked = (s.region(r).fighters / 3).max(1);
            let reg = s.region_mut(r);
            reg.fighters -= choked;
            reg.tunnels -= 1;
            reg.down = 0;
            s.rebel_losses += choked;
            s.say(format!(
                "{name}: fires are lit at the tunnel mouths. {choked} bands choke, and a tunnel falls in."
            ));
        }
    }
    // Nobody left to hold it: the Romans take the place back.
    if s.region(r).fighters <= 0 && s.columns[i].strength > 0 {
        if s.region(r).free {
            lower_banner(s, r);
            s.say(format!("{name} falls. -2 legitimacy"));
        }
        if s.region(r).garrison == 0 {
            let n = (s.columns[i].strength / 2).clamp(1, 4);
            s.region_mut(r).garrison = n;
            s.columns[i].strength -= n;
        }
        s.region_mut(r).exposure = 0;
        // A column that left its last men as a garrison is not a rebel victory.
        s.columns.retain(|c| c.strength > 0);
    } else {
        remove_dead_columns(s);
    }
}

/// Strength of the reinforcements landing at the end of a month, if any.
pub fn reinforcements(month: u32) -> Option<i32> {
    month.is_multiple_of(2).then_some(6 + month as i32 * 2 / 3)
}

fn land(s: &mut GameState, strength: i32, at: RegionId) {
    let id = ColumnId(s.next_column);
    s.next_column += 1;
    s.columns.push(Column {
        id,
        strength,
        at,
        moved: false,
        done: false,
        kind: Kind::Legion,
    });
}

fn end_month(s: &mut GameState) {
    let war = s.goal == Goal::War;
    if let Some(t) = s.train().filter(|t| t.at.is_pass()) {
        let at = t.at;
        let guarded = s
            .columns
            .iter()
            .any(|c| c.kind == Kind::Legion && c.at == at);
        s.say(if guarded {
            "The legion stands over the train in the pass."
        } else {
            "The train is alone in the pass."
        });
    }
    if let Some(strength) = reinforcements(s.month).filter(|_| war) {
        land(s, strength, RegionId::Caesarea);
        s.say(format!(
            "A fresh column of {strength} bands lands at Caesarea."
        ));
    }
    if war && s.month + 1 == SEVERUS {
        land(s, SEVERUS_STRENGTH, RegionId::Caesarea);
        land(s, SEVERUS_STRENGTH, RegionId::Jerusalem);
        s.say(format!(
            "Julius Severus takes command, with legions from Britain and the Danube: two \
             columns of {SEVERUS_STRENGTH}, at Caesarea and Jerusalem."
        ));
    }
    if s.severus() {
        for r in RegionId::ALL {
            if s.region(r).fighters > 0 && !s.region(r).free && s.encircled(r) {
                s.region_mut(r).fighters -= 1;
                s.rebel_losses += 1;
                s.grain = (s.grain - 2).max(0);
                s.say(format!(
                    "{}: every road is held. Hunger and fear thin the bands. -1 band, -2 grain",
                    r.name()
                ));
            }
        }
    }
    s.grain += s.grain_income() - s.upkeep();
    if s.grain < 0 {
        s.grain = 0;
        let r = RegionId::ALL
            .into_iter()
            .max_by_key(|&r| s.region(r).fighters)
            .expect("there are regions");
        let n = s.region(r).fighters.min(2);
        if n > 0 {
            s.region_mut(r).fighters -= n;
            s.say(format!("Hunger! {n} bands desert at {}.", r.name()));
        }
    }
    s.legitimacy += s.legitimacy_income();
    for r in RegionId::ALL {
        let reg = s.region_mut(r);
        if !std::mem::take(&mut reg.cut) || reg.garrison <= 0 {
            continue;
        }
        let lost = reg.garrison.min(STARVING);
        reg.garrison -= lost;
        s.say(format!(
            "{}: cut off, the garrison starves. {lost} bands lost.",
            r.name()
        ));
        if s.region(r).garrison <= 0 {
            raise_banner(s, r);
        }
    }
    for reg in &mut s.regions {
        if !reg.acted {
            reg.exposure = (reg.exposure - 1).max(0);
        }
        reg.noise = (reg.noise - 1).max(0);
        let below = reg.fighters > 0 && reg.hidden() && reg.tunnels > 0;
        reg.down = if below { reg.down + 1 } else { 0 };
        if reg.free {
            reg.exposure = reg.exposure.max(2);
        }
        reg.acted = false;
        reg.trap = None;
        if reg.fighters <= 0 {
            reg.posture = Posture::LieLow;
        }
    }
    for c in &mut s.columns {
        c.moved = false;
        c.done = false;
    }
    s.orders = ORDERS;
    s.phase = Phase::Rebels;
    s.month += 1;
    if s.month <= s.last_month() {
        crate::dilemma::draw(s);
    }
}

fn check_end(s: &mut GameState) {
    if let Goal::Train { route, .. } = s.goal {
        let end = route[route.len() - 1];
        s.outcome = match s.train() {
            None => Some(Outcome::Seized {
                clean: s.rebel_losses <= 2 && s.region(RegionId::Betar).hidden(),
            }),
            Some(t) if t.at == end => Some(Outcome::Escaped),
            _ if s.fighters() <= 0 => Some(Outcome::Crushed),
            _ => None,
        };
        return;
    }
    s.outcome = if s.legitimacy >= TARGET {
        Some(Outcome::Established)
    } else if s.fighters() <= 0 {
        Some(Outcome::Crushed)
    } else if s.month > MONTHS {
        Some(Outcome::Unfinished)
    } else {
        None
    };
}
