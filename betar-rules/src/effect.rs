//! Every change to the game is an [`Effect`], with its dice already rolled, so
//! applying the same effects anywhere gives the same game.

use crate::dice::Roll;
use crate::map::RegionId;
use crate::rome::Why;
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
    /// The orders that need nothing more than a place.
    pub const SIMPLE: [Order; 4] = [Order::Hide, Order::Ambush, Order::Storm, Order::Proclaim];

    /// What it is called.
    pub fn name(self) -> String {
        match self {
            Order::Hide => "Hide".into(),
            Order::Ambush => "Ambush".into(),
            Order::Trap { road } => format!("Trap road to {}", road.name()),
            Order::Storm => "Storm garrison".into(),
            Order::Proclaim => "Mint coins".into(),
            Order::March { to, count } => format!("March {count} to {}", to.name()),
        }
    }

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
    /// Put this dilemma to the rebels in place of the month's own, or none:
    /// how the history film brings each in its time.
    Pose {
        dilemma: Option<crate::dilemma::Pending>,
    },
    EndRebelPhase,
    MoveColumn {
        column: ColumnId,
        to: RegionId,
        /// What the chronicle gives as the reason.
        why: Why,
    },
    /// Rest behind the walls of a garrisoned place.
    RestColumn {
        column: ColumnId,
    },
    /// Stay put for the month.
    Wait {
        column: ColumnId,
    },
    /// Search a region and fight what is found. Whether the search finds
    /// anyone is an omen; the rolls decide rebel and Roman losses.
    Sweep {
        column: ColumnId,
        rolls: [Roll; 2],
    },
    EndRomanPhase,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
pub enum RuleError {
    #[error("War is over")]
    GameOver,
    #[error("Not your turn")]
    WrongPhase,
    #[error("No orders left this month")]
    NoOrders,
    #[error("Already acted this month")]
    AlreadyActed,
    #[error("No fighters here")]
    NoFighters,
    #[error("Already hidden")]
    AlreadyHidden,
    #[error("No column in reach")]
    NoColumn,
    #[error("Column is behind garrison walls")]
    BehindWalls,
    #[error("No garrison here")]
    NoGarrison,
    #[error("A column guards the garrison")]
    GarrisonProtected,
    #[error("Region must be liberated")]
    NotFree,
    #[error("Too strong to storm (>3); cut supply first")]
    WallsTooStrong,
    #[error("Need 2 silver")]
    NoSilver,
    #[error("Already minted here")]
    AlreadyMinted,
    #[error("No route there")]
    TooFar,
    #[error("Not enough fighters")]
    NotEnoughFighters,
    #[error("No road there")]
    NoRoad,
    #[error("Resolve this month's event first")]
    Undecided,
    #[error("No active event")]
    NothingToDecide,
    #[error("Not enough resources")]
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
            format!("Exposure -> 0. Lowers banner (-{BANNER} legitimacy).")
        }
        Order::Hide => "Exposure -> 0.".into(),
        Order::Trap { road } if s.wary(r, road) => format!(
            "Quiet. Hits first column on {} road (alert: reduced surprise).",
            road.name()
        ),
        Order::Trap { road } => format!(
            "Quiet. Surprise attack on first column using {} road.",
            road.name()
        ),
        Order::Ambush => {
            let c = s.ambush_target(r).expect("checked");
            let o = s.odds(r, c.strength, false);
            let (kill, lose, tag) = if reg.hidden() {
                let (k, l) = o.sure();
                (format!("{k}"), format!("{l}"), " (surprise)")
            } else {
                (range(o.romans), range(o.rebels), "")
            };
            format!(
                "Vs column ({}) at {}: kill {kill}, lose {lose}{tag}. Cuts nearby supply. \
                 +{exposed} exposure.",
                c.strength,
                c.at.name(),
            )
        }
        Order::Storm => {
            let o = s.odds(r, reg.garrison, true);
            format!(
                "Vs garrison ({}): kill {}, lose {}. +{exposed} exposure.",
                reg.garrison,
                range(o.romans),
                range(o.rebels)
            )
        }
        Order::Proclaim => {
            format!(
                "+{MINT_GAIN} legitimacy, +1 support, +{exposed} exposure, -{MINT_COST} silver."
            )
        }
        Order::March { count, .. } => format!("Send {count} of {} fighters.", reg.fighters),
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
            ok(s.in_reach(r).next().is_some(), NoColumn)?;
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
        | Effect::Pose { .. }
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
        Effect::Pose { dilemma } => {
            if let Some(p) = dilemma {
                crate::dilemma::mark_seen(s, p.dilemma);
            }
            s.dilemma = dilemma;
        }
        Effect::EndRebelPhase => {
            if s.dilemma.is_some() {
                return Err(RuleError::Undecided);
            }
            work(s);
            s.phase = Phase::Romans;
        }
        Effect::MoveColumn { column, to, why } => {
            let i = ready_column(s, column)?;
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
            let who = match kind {
                Kind::Train => format!("Supply train ({strength}) moves"),
                Kind::Legion => format!("Column ({strength}) marches"),
            };
            s.say(format!(
                "{who}: {} -> {} ({}).",
                from.name(),
                to.name(),
                why.told()
            ));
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

pub(crate) fn expose(s: &mut GameState, r: RegionId, by: i32) {
    let reg = s.region_mut(r);
    reg.exposure = (reg.exposure + by).clamp(0, MAX_EXPOSURE);
}

/// Rome means to avenge `by` more at `r`.
pub(crate) fn anger(s: &mut GameState, r: RegionId, by: i32) {
    let reg = s.region_mut(r);
    reg.wrath = (reg.wrath + by).clamp(0, MAX_WRATH);
}

/// The Romans hear `by` more of what goes on at `r`.
pub(crate) fn hear(s: &mut GameState, r: RegionId, by: i32) {
    let reg = s.region_mut(r);
    reg.noise = (reg.noise + by).clamp(0, MAX_NOISE);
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
        s.ever_free |= 1 << r.idx();
        anger(s, r, BLOW);
        s.legitimacy += BANNER;
        s.say(format!("{} liberated! +{BANNER} legitimacy.", r.name()));
    }
}

fn lower_banner(s: &mut GameState, r: RegionId) {
    s.region_mut(r).free = false;
    s.region_mut(r).minted = false;
    s.legitimacy = (s.legitimacy - BANNER).max(0);
}

fn rebel_order(s: &mut GameState, r: RegionId, order: Order, rolls: [Roll; 2]) {
    s.orders -= 1;
    s.region_mut(r).acted = true;
    hear(s, r, order.noise());
    let name = r.name();
    match order {
        Order::Hide => {
            s.region_mut(r).exposure = 0;
            if s.region(r).free {
                lower_banner(s, r);
            }
            s.say(format!("{name}: fighters withdraw underground."));
        }
        Order::Trap { road } => {
            s.region_mut(r).trap = Some(road);
            s.say(format!("{name}: trap set on the {} road.", road.name()));
        }
        Order::Ambush => {
            let c = s.ambush_target(r).expect("checked").clone();
            let odds = s.odds(r, c.strength, false);
            let sure = s.region(r).hidden();
            let (romans, rebels) = attack(s, r, c.at, odds, (!sure).then_some(rolls));
            expose(s, r, order.exposure());
            s.say(format!(
                "Ambush near {}: {romans} Roman, {rebels} rebel lost.",
                c.at.name()
            ));
            struck(s, c.id, c.at, romans);
        }
        Order::Storm => {
            let odds = s.odds(r, s.region(r).garrison, true);
            let (romans, rebels) = attack(s, r, r, odds, Some(rolls));
            s.region_mut(r).garrison -= romans;
            expose(s, r, order.exposure());
            anger(s, r, BLOW);
            s.say(format!(
                "Stormed {name}: {romans} Roman, {rebels} rebel lost."
            ));
            if s.region(r).garrison <= 0 {
                raise_banner(s, r);
            }
        }
        Order::Proclaim => {
            s.legitimacy += MINT_GAIN;
            s.silver -= MINT_COST;
            let reg = s.region_mut(r);
            reg.minted = true;
            reg.support = (reg.support + 1).min(MAX_SUPPORT);
            expose(s, r, order.exposure());
            s.say(format!(
                "{name}: silver overstruck 'For the Freedom of Jerusalem'."
            ));
        }
        Order::March { to, count } => {
            s.region_mut(r).fighters -= count;
            s.region_mut(to).fighters += count;
            // Bands that were being watched are followed.
            if !s.region(r).hidden() {
                expose(s, to, 1);
            }
            s.say(format!("{count} bands march: {name} -> {}.", to.name()));
        }
    }
}

/// After a column was hit: the roads around it are no longer safe for the
/// grain carts, the victory is sung, and the dead are counted.
fn struck(s: &mut GameState, id: ColumnId, at: RegionId, romans: i32) {
    anger(s, at, BLOW + romans / GLORY);
    for place in RegionId::ALL {
        if place.near(at) {
            s.region_mut(place).cut = true;
        }
    }
    let glory = romans / GLORY;
    if glory > 0 {
        s.legitimacy += glory;
        s.say(format!("News of the victory spreads. +{glory} legitimacy."));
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
    if c.kind == Kind::Train && s.within_call(to) {
        return;
    }
    let waiting = [(from, to), (to, from)]
        .into_iter()
        .find(|&(r, road)| s.region(r).trap == Some(road) && s.region(r).fighters > 0);
    let Some((r, road)) = waiting else { return };
    s.region_mut(r).trap = None;
    let wary = s.wary(r, road);
    let odds = s.trap_odds(r, road, c.strength);
    let (romans, rebels) = attack(s, r, to, odds, None);
    expose(s, r, 2);
    hear(s, r, 2);
    if let Some(k) = crate::map::road(r, road) {
        s.wary |= 1 << k;
    }
    s.say(format!(
        "Road trap sprung ({} -> {}){}: {romans} Roman, {rebels} rebel lost.",
        from.name(),
        to.name(),
        if wary { " [alert]" } else { "" }
    ));
    struck(s, id, to, romans);
}

/// Why a posture would do nothing in a place this month, if it would not.
pub fn posture_idle(s: &GameState, r: RegionId, p: Posture) -> Option<&'static str> {
    let reg = s.region(r);
    match p {
        Posture::LieLow => None,
        Posture::Dig if reg.tunnels >= MAX_TUNNELS => Some("Tunnels at maximum (3)."),
        Posture::Forage if reg.support == 0 => Some("No village support left."),
        Posture::Recruit if s.recruits(r) == 0 && s.arms == 0 => Some("No weapons for recruits."),
        Posture::Recruit if s.recruits(r) == 0 => Some("No village support for recruits."),
        _ => None,
    }
}

/// What a posture would do in a place each month, in words.
pub fn posture_preview(s: &GameState, r: RegionId, p: Posture) -> String {
    if let Some(why) = posture_idle(s, r, p) {
        return why.into();
    }
    match p {
        Posture::LieLow => "Quiet. Exposure -1 extra per month.".into(),
        Posture::Dig => "Quiet. +1 tunnel/month (better cover, harder to find).".into(),
        Posture::Forage => format!("Noisy. +{} grain/month, -1 support.", r.requisition()),
        Posture::Recruit => {
            let n = s.recruits(r);
            format!("Noisy. +{n} fighters/month (-{n} weapons, -1 support, +1 exposure).")
        }
    }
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
        hear(s, r, posture.noise());
        if posture_idle(s, r, posture).is_some() {
            continue;
        }
        match posture {
            Posture::LieLow => expose(s, r, -1),
            Posture::Dig => {
                s.region_mut(r).tunnels += 1;
                done.push(format!("tunnels +1 at {}", r.name()));
            }
            Posture::Forage => {
                let n = r.requisition();
                s.grain += n;
                s.region_mut(r).support -= 1;
                done.push(format!("+{n} grain at {}", r.name()));
            }
            Posture::Recruit => {
                let n = s.recruits(r);
                s.region_mut(r).support -= 1;
                s.region_mut(r).fighters += n;
                s.arms -= n;
                expose(s, r, 1);
                done.push(format!("+{n} bands at {}", r.name()));
            }
        }
    }
    if !done.is_empty() {
        s.say(format!("Standing work: {}.", done.join("; ")));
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
        s.legitimacy += TRIUMPH;
        s.say(match kind {
            Kind::Train => format!("Supply train destroyed! +{TRIUMPH} legitimacy."),
            Kind::Legion => format!("Roman column wiped out! +{TRIUMPH} legitimacy."),
        });
    }
}

/// Chance in percent that a sweep finds the rebels.
pub fn find_chance(reg: &Region) -> i32 {
    if reg.free {
        100
    } else {
        (10 + 20 * reg.exposure - 10 * reg.tunnels + reg.stale()).clamp(0, 100)
    }
}

fn sweep(s: &mut GameState, i: usize, [rebel_roll, roman_roll]: [Roll; 2]) {
    let r = s.columns[i].at;
    let name = r.name();
    let strength = s.columns[i].strength;
    let reg = s.region(r).clone();
    if reg.fighters > 0 {
        if !s.search_finds(r) {
            s.say(format!("Romans sweep {name} and find nothing."));
            if !reprisal(s, r) && rebel_roll.percent() < 50 {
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
        // Rome has had its vengeance here.
        s.region_mut(r).wrath = 0;
        s.say(format!(
            "Romans attack {name}: {lost} rebel, {kill} Roman lost."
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
                "{name}: Romans smoke the tunnels. {choked} bands lost, -1 tunnel."
            ));
        }
    }
    // Nobody left to hold it: the Romans take the place back.
    if s.region(r).fighters <= 0 && s.columns[i].strength > 0 {
        if reg.fighters <= 0 {
            reprisal(s, r);
        }
        if s.region(r).free {
            lower_banner(s, r);
            s.say(format!("{name} retaken by Rome. -{BANNER} legitimacy."));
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

/// Rome came to avenge its dead and found no one to fight: it burns the
/// villages instead, and its anger is spent. Whether it did.
fn reprisal(s: &mut GameState, r: RegionId) -> bool {
    let reg = s.region(r);
    if reg.wrath <= 0 || reg.support <= 0 {
        return false;
    }
    let reg = s.region_mut(r);
    reg.support -= 1;
    reg.wrath = 0;
    s.razed += 1;
    s.say(format!(
        "{}: finding no fighters, Rome razes villages in reprisal. -1 support.",
        r.name()
    ));
    true
}

/// Strength of the reinforcements landing at the end of a month, if any.
pub fn reinforcements(month: u32) -> Option<i32> {
    month.is_multiple_of(2).then_some(6 + month as i32 * 2 / 3)
}

/// What Rome has coming in the next months, as a herald would tell it.
pub fn news(s: &GameState) -> Option<String> {
    if s.goal != Goal::War {
        return None;
    }
    let m = s.month;
    if (SEVERUS.saturating_sub(4)..SEVERUS).contains(&m) {
        return Some(match SEVERUS - 1 - m {
            0 => "Severus arrives next month".into(),
            d => format!("Severus arrives in {} months", d + 1),
        });
    }
    let (next, n) = (m..=m + 3).find_map(|k| Some((k, reinforcements(k)?)))?;
    Some(match next - m {
        0 => format!("+{n} Romans land this month"),
        1 => format!("+{n} Romans land next month"),
        d => format!("+{n} Romans land in {d} months"),
    })
}

fn land(s: &mut GameState, strength: i32, at: RegionId) {
    let id = s.next_column;
    s.next_column += 1;
    s.columns.push(Column::new(id, Kind::Legion, strength, at));
}

fn end_month(s: &mut GameState) {
    let war = s.goal == Goal::War;
    if let Some(at) = s.train().map(|t| t.at).filter(|at| at.is_pass()) {
        s.say(if s.guarded(at) {
            "The legion escorts the supply train in Beth Horon."
        } else {
            "The supply train is unguarded in Beth Horon."
        });
    }
    if let Some(strength) = reinforcements(s.month).filter(|_| war) {
        land(s, strength, RegionId::Caesarea);
        s.say(format!("Roman column ({strength}) lands at Caesarea."));
    }
    if war && s.month + 1 == SEVERUS {
        land(s, SEVERUS_STRENGTH, RegionId::Caesarea);
        land(s, SEVERUS_STRENGTH, RegionId::Jerusalem);
        s.say(format!(
            "Sextus Julius Severus takes command (recalled from Britain): two columns of \
             {SEVERUS_STRENGTH} at Caesarea and Jerusalem."
        ));
    }
    if s.severus() {
        for r in RegionId::ALL {
            if s.region(r).fighters > 0 && !s.region(r).free && s.encircled(r) {
                s.region_mut(r).fighters -= 1;
                s.rebel_losses += 1;
                s.grain = (s.grain - 2).max(0);
                s.say(format!(
                    "{}: encircled by Severus. -1 band, -2 grain.",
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
            s.say(format!("Out of grain! {n} bands desert at {}.", r.name()));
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
        s.say(format!("{}: garrison cut off. -{lost} garrison.", r.name()));
        if s.region(r).garrison <= 0 {
            raise_banner(s, r);
        }
    }
    for reg in &mut s.regions {
        if !reg.acted {
            reg.exposure = (reg.exposure - 1).max(0);
        }
        reg.noise = (reg.noise - 1).max(0);
        reg.wrath = (reg.wrath - 1).max(0);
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
