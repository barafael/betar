use crate::map::RegionId;
use serde::{Deserialize, Serialize};

pub const MONTHS: u32 = 18;
pub const ORDERS: i32 = 2;
/// Legitimacy at which the rebel state is established.
pub const TARGET: i32 = 86;
pub const MAX_EXPOSURE: i32 = 5;
pub const MAX_TUNNELS: i32 = 3;
pub const MAX_SUPPORT: i32 = 5;
/// The largest garrison that can be stormed; bigger ones must be starved.
pub const STORMABLE: i32 = 3;
/// What a garrison loses in a month its supply is cut.
pub const STARVING: i32 = 2;
/// Silver it takes to strike coins.
pub const MINT_COST: i32 = 2;
/// Legitimacy from striking coins.
pub const MINT_GAIN: i32 = 3;
/// Legitimacy a raised banner brings, and costs when it comes down.
pub const BANNER: i32 = 2;
/// Legitimacy from wiping out a column.
pub const TRIUMPH: i32 = 2;
/// Roman bands killed in an ambush for each point of legitimacy.
pub const GLORY: i32 = 3;
/// How loud a place can get: smoke, fires and talk the Romans hear of.
pub const MAX_NOISE: i32 = 3;
/// The most that stale air in the tunnels adds to the chance of being found.
pub const MAX_STALE: i32 = 20;
/// The month Julius Severus takes command, with two great columns.
pub const SEVERUS: u32 = 9;
/// The strength of each of his columns.
pub const SEVERUS_STRENGTH: i32 = 18;
/// What his patient searches add to the chance of finding the rebels.
pub const THOROUGH: i32 = 10;
/// How long Rome's memory of its dead runs: wrath in a place, 0..=6.
pub const MAX_WRATH: i32 = 6;
/// Wrath for every blow struck at Rome in a place.
pub const BLOW: i32 = 2;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Region {
    pub fighters: i32,
    /// How clearly the Romans see what happens here, 0..=5.
    pub exposure: i32,
    pub tunnels: i32,
    pub support: i32,
    pub garrison: i32,
    /// The rebel banner flies here.
    pub free: bool,
    /// Already received an order this month.
    pub acted: bool,
    /// Its supply was cut this month: the garrison goes hungry.
    pub cut: bool,
    /// Coins were struck here since the banner was raised.
    pub minted: bool,
    /// What the Romans hear of here, 0..=3, hidden or not. Fades by 1 a month.
    pub noise: i32,
    /// Months the bands here have stayed down in the tunnels.
    pub down: i32,
    /// What the bands here do month after month, unless given an order.
    #[serde(default)]
    pub posture: Posture,
    /// The road on which the bands here lie in wait this month, by where it
    /// leads.
    #[serde(default)]
    pub trap: Option<RegionId>,
    /// What Rome means to avenge here, 0..=6: it bled here, and remembers
    /// whether or not it sees anyone. Fades by 1 a month.
    #[serde(default)]
    pub wrath: i32,
}

/// The standing work of the bands in a place. It goes on each month, as the
/// month passes to the Romans, wherever no order was given.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Posture {
    /// Keep still: exposure falls faster.
    #[default]
    LieLow,
    /// Deepen the tunnels.
    Dig,
    /// Take grain from the villages, at the cost of their goodwill.
    Forage,
    /// Arm the young men who will come, with weapons taken from Rome. Each
    /// month takes sons from the villages, and some of their goodwill.
    Recruit,
}

impl Posture {
    pub const ALL: [Self; 4] = [Self::LieLow, Self::Dig, Self::Forage, Self::Recruit];

    pub fn name(self) -> &'static str {
        match self {
            Self::LieLow => "Lie low",
            Self::Dig => "Dig",
            Self::Forage => "Forage",
            Self::Recruit => "Recruit",
        }
    }

    /// What the bands are doing, as a label says it.
    pub fn doing(self) -> &'static str {
        match self {
            Self::LieLow => "lying low",
            Self::Dig => "digging",
            Self::Forage => "foraging",
            Self::Recruit => "recruiting",
        }
    }

    /// How loud it is each month.
    pub fn noise(self) -> i32 {
        match self {
            Self::Forage | Self::Recruit => 2,
            _ => 0,
        }
    }
}

impl Region {
    /// Unseen: attacks from here come as a surprise.
    pub fn hidden(&self) -> bool {
        self.exposure <= 1
    }

    /// So exposed that even a column fresh from the road can attack at once.
    pub fn in_plain_sight(&self) -> bool {
        self.exposure >= 4
    }

    /// How much the stale air in the tunnels adds to the chance of being found.
    pub fn stale(&self) -> i32 {
        (self.down * 5).min(MAX_STALE)
    }

    pub fn holder(&self) -> Holder {
        if self.free {
            Holder::Rebels
        } else if self.garrison > 0 {
            Holder::Romans
        } else {
            Holder::Nobody
        }
    }
}

/// Who holds a region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    Rebels,
    Romans,
    Nobody,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct ColumnId(pub u32);

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Column {
    pub id: ColumnId,
    pub strength: i32,
    pub at: RegionId,
    /// Marched this month.
    pub moved: bool,
    /// Finished for this month.
    pub done: bool,
    #[serde(default)]
    pub kind: Kind,
}

impl Column {
    /// A column fresh for the month.
    pub fn new(id: u32, kind: Kind, strength: i32, at: RegionId) -> Self {
        Self {
            id: ColumnId(id),
            strength,
            at,
            moved: false,
            done: false,
            kind,
        }
    }
}

/// What a column is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Kind {
    /// Fighting men.
    #[default]
    Legion,
    /// Wagons of grain and arms on their way to Jerusalem.
    Train,
}

/// What the rebels play for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Goal {
    /// The war: legitimacy enough for a state.
    #[default]
    War,
    /// A scenario: destroy the supply train. It stands at `route[m]` after
    /// month `m`; the legion meets it at `meet[m]` unless something louder
    /// calls it away.
    Train {
        route: [RegionId; 4],
        meet: [RegionId; 4],
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Phase {
    Rebels,
    Romans,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Outcome {
    /// The state stands.
    Established,
    /// Time ran out: Betar is besieged.
    Unfinished,
    /// The train is destroyed; clean if it cost at most 2 bands and Betar
    /// stayed hidden.
    Seized {
        clean: bool,
    },
    /// The train reached Jerusalem.
    Escaped,
    Crushed,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct GameState {
    pub regions: [Region; RegionId::COUNT],
    pub columns: Vec<Column>,
    pub grain: i32,
    pub arms: i32,
    pub legitimacy: i32,
    pub month: u32,
    pub orders: i32,
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    pub roman_losses: i32,
    pub rebel_losses: i32,
    /// What happened, by month.
    pub log: Vec<(u32, String)>,
    /// Every place fighting happened, in order. The view watches it grow.
    pub clashes: Vec<RegionId>,
    /// Taken from the Roman dead, and overstruck as rebel coins.
    pub silver: i32,
    /// Where the omens come from.
    pub seed: u64,
    #[serde(default)]
    pub goal: Goal,
    /// This month's hard choice, until it is made.
    #[serde(default)]
    pub dilemma: Option<crate::dilemma::Pending>,
    /// Which dilemmas have come, as bits of `Dilemma::ALL`.
    #[serde(default)]
    pub dilemmas_seen: u32,
    /// What the rebels' answers have set going, to come back later.
    #[serde(default)]
    pub marks: Vec<crate::dilemma::Marked>,
    /// The roads on which a trap has sprung, as bits of `ROADS`: Rome walks
    /// them in battle order now, and avoids them where it can.
    #[serde(default)]
    pub wary: u16,
    /// Every place the banner has flown, as bits of `RegionId::ALL`.
    #[serde(default)]
    pub ever_free: u8,
    /// Villages Rome has burned in revenge.
    #[serde(default)]
    pub razed: i32,
    pub(crate) next_column: u32,
}

impl Default for GameState {
    fn default() -> Self {
        let region = |fighters, support, garrison, tunnels| Region {
            fighters,
            exposure: 0,
            tunnels,
            support,
            garrison,
            free: false,
            acted: false,
            cut: false,
            minted: false,
            noise: 0,
            down: 0,
            posture: Posture::LieLow,
            trap: None,
            wrath: 0,
        };
        Self {
            regions: [
                region(0, 1, 12, 0),
                region(4, 4, 4, 1),
                region(6, 4, 3, 0),
                region(0, 2, 12, 0),
                region(2, 3, 5, 0),
                region(2, 3, 3, 0),
                region(0, 2, 2, 0),
            ],
            columns: vec![Column::new(0, Kind::Legion, 8, RegionId::Jerusalem)],
            grain: 8,
            arms: 5,
            legitimacy: 0,
            month: 1,
            orders: ORDERS,
            phase: Phase::Rebels,
            outcome: None,
            roman_losses: 0,
            rebel_losses: 0,
            log: vec![(
                1,
                "132 CE. Hadrian leaves the East; Judea rises under Shimon ben Kosiba.".into(),
            )],
            clashes: vec![],
            seed: 1,
            silver: 0,
            goal: Goal::War,
            dilemma: None,
            dilemmas_seen: 0,
            marks: vec![],
            wary: 0,
            ever_free: 0,
            razed: 0,
            next_column: 1,
        }
    }
}

impl GameState {
    /// A new war, whose omens come from `seed`.
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            seed,
            ..Self::default()
        };
        crate::dilemma::draw(&mut s);
        s
    }

    /// The same game without its chronicle, to play on in thought.
    pub(crate) fn without_history(&self) -> Self {
        // Spelled out, so that a new field cannot be forgotten here.
        let Self {
            regions,
            columns,
            grain,
            arms,
            legitimacy,
            month,
            orders,
            phase,
            outcome,
            roman_losses,
            rebel_losses,
            log: _,
            clashes: _,
            silver,
            seed,
            goal,
            dilemma,
            dilemmas_seen,
            marks,
            wary,
            ever_free,
            razed,
            next_column,
        } = self;
        Self {
            regions: regions.clone(),
            columns: columns.clone(),
            grain: *grain,
            arms: *arms,
            legitimacy: *legitimacy,
            month: *month,
            orders: *orders,
            phase: *phase,
            outcome: *outcome,
            roman_losses: *roman_losses,
            rebel_losses: *rebel_losses,
            log: vec![],
            clashes: vec![],
            silver: *silver,
            seed: *seed,
            goal: *goal,
            dilemma: *dilemma,
            dilemmas_seen: *dilemmas_seen,
            marks: marks.clone(),
            wary: *wary,
            ever_free: *ever_free,
            razed: *razed,
            next_column: *next_column,
        }
    }

    /// The rebels are giving their orders.
    pub fn planning(&self) -> bool {
        self.phase == Phase::Rebels && self.outcome.is_none()
    }

    /// The Roman columns are on the move.
    pub fn romans_moving(&self) -> bool {
        self.phase == Phase::Romans && self.outcome.is_none()
    }

    pub fn region(&self, r: RegionId) -> &Region {
        &self.regions[r.idx()]
    }

    pub(crate) fn region_mut(&mut self, r: RegionId) -> &mut Region {
        &mut self.regions[r.idx()]
    }

    pub fn column(&self, id: ColumnId) -> Option<&Column> {
        self.columns.iter().find(|c| c.id == id)
    }

    pub(crate) fn say(&mut self, s: impl Into<String>) {
        self.log.push((self.month, s.into()));
    }

    pub fn fighters(&self) -> i32 {
        self.regions.iter().map(|r| r.fighters).sum()
    }

    pub fn upkeep(&self) -> i32 {
        (self.fighters() + 4) / 5
    }

    fn free(&self) -> impl Iterator<Item = RegionId> {
        RegionId::ALL.into_iter().filter(|&r| self.region(r).free)
    }

    pub fn grain_income(&self) -> i32 {
        self.free().map(RegionId::fertility).sum()
    }

    pub fn legitimacy_income(&self) -> i32 {
        self.free().map(RegionId::prestige).sum()
    }

    /// A legion stands at `at`.
    pub(crate) fn guarded(&self, at: RegionId) -> bool {
        self.columns
            .iter()
            .any(|c| c.kind == Kind::Legion && c.at == at)
    }

    /// A legion stands at `at` or one road away, close enough to come at once.
    pub(crate) fn within_call(&self, at: RegionId) -> bool {
        self.columns
            .iter()
            .any(|c| c.kind == Kind::Legion && c.at.near(at))
    }

    /// The columns an ambush out of `r` could reach, walls or not.
    pub(crate) fn in_reach(&self, r: RegionId) -> impl Iterator<Item = &Column> {
        self.columns.iter().filter(move |c| c.at.near(r))
    }

    /// The strongest column in or next to a region, unless it is safe behind
    /// the walls of a garrisoned place, or a train with a legion to cover it.
    pub fn ambush_target(&self, r: RegionId) -> Option<&Column> {
        self.in_reach(r)
            .filter(|c| self.region(c.at).garrison == 0)
            .filter(|c| c.kind != Kind::Train || !self.guarded(c.at))
            .max_by_key(|c| (c.strength, std::cmp::Reverse(c.id.0)))
    }

    /// Loss ranges for bands lying in wait at `r` for a column on the road to
    /// `road`: as from hiding, however seen they are, unless a trap sprang
    /// on that road before and Rome now walks it in battle order.
    pub fn trap_odds(&self, r: RegionId, road: RegionId, strength: i32) -> Odds {
        let exposure = if self.wary(r, road) { 2 } else { 0 };
        let lying = Region {
            exposure,
            ..self.region(r).clone()
        };
        Odds::of(&lying, r, strength, false)
    }

    /// Rome has been caught on the road between `a` and `b` before.
    pub fn wary(&self, a: RegionId, b: RegionId) -> bool {
        crate::map::road(a, b).is_some_and(|k| self.wary & (1 << k) != 0)
    }

    /// Whether the banner has ever flown at `r`.
    pub fn was_free(&self, r: RegionId) -> bool {
        self.ever_free & (1 << r.idx()) != 0
    }

    /// Whether an answer has set this going.
    pub fn marked(&self, mark: crate::dilemma::Mark) -> bool {
        self.marks.iter().any(|m| m.mark == mark)
    }

    pub fn recruits(&self, r: RegionId) -> i32 {
        self.region(r).support.min(3).min(self.arms)
    }

    /// Loss ranges for a rebel attack out of `r`.
    pub fn odds(&self, r: RegionId, defenders: i32, walls: bool) -> Odds {
        Odds::of(self.region(r), r, defenders, walls)
    }

    /// Rome's dice for this month, fixed by the game's seed, so that what
    /// the Romans will do can be foreseen.
    pub fn omen(&self, what: Omen) -> crate::Roll {
        let what = match what {
            Omen::Search(r) => 100 + r.idx() as u64,
            Omen::Patrol(c) => 1_000 + u64::from(c.0),
            Omen::Battle(c, k) => 100_001 + u64::from(c.0) * 8 + k,
            Omen::Dilemma => 200,
        };
        let mut h =
            self.seed ^ (u64::from(self.month) << 40) ^ what.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        // splitmix64
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        crate::Roll::from_hash(h ^ (h >> 31))
    }

    /// Severus is in command: Rome searches patiently and closes in.
    pub fn severus(&self) -> bool {
        self.goal == Goal::War && self.month >= SEVERUS
    }

    /// The last month to be played.
    pub fn last_month(&self) -> u32 {
        match self.goal {
            Goal::War => MONTHS,
            Goal::Train { route, .. } => route.len() as u32 - 1,
        }
    }

    pub fn train(&self) -> Option<&Column> {
        self.columns.iter().find(|c| c.kind == Kind::Train)
    }

    /// Chance in percent that a Roman search of `r` finds the rebels.
    pub fn search_chance(&self, r: RegionId) -> i32 {
        let reg = self.region(r);
        let thorough = if self.severus() && !reg.free {
            THOROUGH
        } else {
            0
        };
        (crate::find_chance(reg) + thorough).min(100)
    }

    /// Whether a Roman search of `r` would find the rebels this month.
    pub fn search_finds(&self, r: RegionId) -> bool {
        self.omen(Omen::Search(r)).percent() < self.search_chance(r)
    }

    /// Whether a column stands on every road out of `r`. Garrisons keep to
    /// their walls; it takes the field army to close the roads.
    pub fn encircled(&self, r: RegionId) -> bool {
        r.neighbors()
            .all(|n| self.columns.iter().any(|c| c.at == n))
    }

    /// How badly the Romans want a region, judging only by what they can see.
    pub fn alarm(&self, r: RegionId) -> i32 {
        let reg = self.region(r);
        // Rumors carry even from places the Romans cannot see into, and Rome
        // does not forget where it bled.
        let heard = reg.noise * 2 + reg.wrath * 2;
        if reg.exposure < 2 && reg.garrison > 0 {
            return heard;
        }
        heard + reg.exposure * 2 + if reg.free { 4 } else { 0 } + i32::from(reg.garrison == 0)
    }
}

/// What an omen decides.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Omen {
    /// Whether a search of the place finds the rebels.
    Search(RegionId),
    /// Where a column with nothing to chase goes.
    Patrol(ColumnId),
    /// The losses when a column attacks.
    Battle(ColumnId, u64),
    /// Which dilemma the month brings.
    Dilemma,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Odds {
    pub romans: (i32, i32),
    pub rebels: (i32, i32),
}

impl Odds {
    /// Loss ranges for an attack by the bands of `reg`, at `r`.
    fn of(reg: &Region, r: RegionId, defenders: i32, walls: bool) -> Self {
        let hidden = reg.hidden();
        let surprise = if !hidden {
            0.9
        } else if r.is_pass() && reg.tunnels >= 2 {
            2.0
        } else {
            1.5
        };
        let attack = reg.fighters as f32 * surprise;
        let bite =
            defenders as f32 * if hidden { 0.6 } else { 1.0 } * if walls { 1.6 } else { 1.0 };
        let cap = |x: f32, max: i32| (x.round() as i32).min(max);
        let kills = |x: f32| cap(x, defenders).max(1);
        Odds {
            romans: (kills(attack * 0.3), kills(attack * 0.55)),
            rebels: (
                cap(bite * 0.15, reg.fighters),
                cap(bite * 0.4, reg.fighters),
            ),
        }
    }

    /// The result of an attack from hiding, which leaves nothing to chance:
    /// the middle of the Roman losses, the least of the rebels'.
    pub fn sure(&self) -> (i32, i32) {
        ((self.romans.0 + self.romans.1 + 1) / 2, self.rebels.0)
    }
}
