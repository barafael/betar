//! Each month of the war brings one hard choice, most of them told in the
//! sources: the letters of Shimon ben Kosiba found in the caves of the Judean
//! desert, and Cassius Dio's account of the war.

use crate::map::RegionId::{self, *};
use crate::state::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Dilemma {
    Tekoa,
    EinGediGrain,
    FourSpecies,
    Star,
    Deserter,
    Refugees,
    Overstrike,
    Harvest,
    StaleAir,
    FlawedBlades,
    Hilltops,
    Diaspora,
    Informers,
    Gentiles,
    Prisoners,
    // What earlier answers bring back.
    TekoaInforms,
    TekoaReturns,
    StarFalters,
    CaveFamilies,
    RefugeesCaught,
    StrangersPay,
    EinGediCommanders,
    // History's own, in its time.
    Akiva,
}

impl Dilemma {
    pub const ALL: [Self; 23] = [
        Self::Tekoa,
        Self::EinGediGrain,
        Self::FourSpecies,
        Self::Star,
        Self::Deserter,
        Self::Refugees,
        Self::Overstrike,
        Self::Harvest,
        Self::StaleAir,
        Self::FlawedBlades,
        Self::Hilltops,
        Self::Diaspora,
        Self::Informers,
        Self::Gentiles,
        Self::Prisoners,
        Self::TekoaInforms,
        Self::TekoaReturns,
        Self::StarFalters,
        Self::CaveFamilies,
        Self::RefugeesCaught,
        Self::StrangersPay,
        Self::EinGediCommanders,
        Self::Akiva,
    ];

    pub(crate) fn bit(self) -> u32 {
        1 << self as u32
    }

    /// What it comes back for, if it is the consequence of an earlier answer.
    pub fn cause(self) -> Option<Mark> {
        Some(match self {
            Self::TekoaInforms => Mark::BurnedTekoa,
            Self::TekoaReturns => Mark::SparedTekoa,
            Self::StarFalters => Mark::Messiah,
            Self::CaveFamilies => Mark::TookRefugees,
            Self::RefugeesCaught => Mark::TurnedRefugees,
            Self::StrangersPay => Mark::HiredStrangers,
            Self::EinGediCommanders => Mark::ThreatenedEinGedi,
            _ => return None,
        })
    }

    /// Whether it comes only when its time or its cause has come, never by
    /// the luck of the month.
    fn fated(self) -> bool {
        self.cause().is_some() || self == Self::Akiva
    }
}

/// Something an answer set going, which comes back later.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Mark {
    BurnedTekoa,
    SparedTekoa,
    /// The Nasi let himself be called the star from Jacob.
    Messiah,
    TookRefugees,
    TurnedRefugees,
    HiredStrangers,
    ThreatenedEinGedi,
    /// Rabbi Akiva was freed from the Romans at Caesarea.
    FreedAkiva,
}

/// A mark, where and when it was made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Marked {
    pub mark: Mark,
    pub at: RegionId,
    pub month: u32,
}

/// Months before what an answer set going comes back.
pub const LATER: u32 = 2;

/// A dilemma put to the rebels, about a place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub dilemma: Dilemma,
    pub at: RegionId,
}

/// One part of what a choice does. `Here` parts act on the dilemma's place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delta {
    Grain(i32),
    Arms(i32),
    Silver(i32),
    Legitimacy(i32),
    Fighters(i32),
    Support(i32),
    Noise(i32),
    Exposure(i32),
    Tunnels(i32),
    /// Fresh air in the tunnels: the months down start over.
    Air,
    /// Rome means to avenge this much more at the place.
    Wrath(i32),
    /// Sets something going that comes back later.
    Mark(Mark),
}

/// One way to answer.
#[derive(Clone, Debug)]
pub struct Choice {
    pub label: &'static str,
    pub deltas: Vec<Delta>,
    /// What the chronicle says of it.
    pub told: String,
}

/// The place with the most bands, the place things happen to by default.
fn strongest(s: &GameState) -> RegionId {
    RegionId::ALL
        .into_iter()
        .max_by_key(|&r| (s.region(r).fighters, std::cmp::Reverse(r)))
        .expect("there are regions")
}

impl Pending {
    pub fn title(self) -> &'static str {
        match self.dilemma {
            Dilemma::Tekoa => "Shirkers of Tekoa",
            Dilemma::EinGediGrain => "Grain at Ein Gedi",
            Dilemma::FourSpecies => "The Four Species",
            Dilemma::Star => "Son of the Star",
            Dilemma::Deserter => "Deserter from Legio X",
            Dilemma::Refugees => "Refugees at the Caves",
            Dilemma::Overstrike => "Roman Silver",
            Dilemma::Harvest => "The Barley Harvest",
            Dilemma::StaleAir => "Foul Air Below",
            Dilemma::FlawedBlades => "Rejected Weapons",
            Dilemma::Hilltops => "Fortify the Heights",
            Dilemma::Diaspora => "Diaspora Silver",
            Dilemma::Informers => "Roman Informers",
            Dilemma::Gentiles => "Foreign Volunteers",
            Dilemma::Prisoners => "Roman Prisoners",
            Dilemma::TekoaInforms => "Tekoa Retaliates",
            Dilemma::TekoaReturns => "Tekoa Returns",
            Dilemma::StarFalters => "Son of the Lie",
            Dilemma::CaveFamilies => "Sons of the Caves",
            Dilemma::RefugeesCaught => "Refugees Captured",
            Dilemma::StrangersPay => "Mercenaries Demand Pay",
            Dilemma::EinGediCommanders => "Yehonatan and Masabala",
            Dilemma::Akiva => "Rabbi Akiva Arrested",
        }
    }

    pub fn text(self) -> String {
        let at = self.at.name();
        match self.dilemma {
            Dilemma::Tekoa => format!(
                "Men from Tekoa near {at} went home to repair their roofs instead of serving. \
                 Your officers urge burning their houses to enforce the draft, as a surviving \
                 letter of Bar Kokhba threatens."
            ),
            Dilemma::EinGediGrain => "Ein Gedi's storehouses are full, yet its commanders send no \
                 grain - 'eating and drinking from the goods of Israel,' as Bar Kokhba's real \
                 letter from Nahal Hever accused them."
                .into(),
            Dilemma::FourSpecies => "Sukkot approaches. Even at war, Bar Kokhba sent runners to \
                 Ein Gedi for palm branches, citrons, myrtle, and willow so the camp could keep \
                 the festival."
                .into(),
            Dilemma::Star => "Rabbi Akiva hails Shimon ben Kosiba as Bar Kokhba ('Son of the \
                 Star', Numbers 24:17), the Messiah. Rabbi Yohanan ben Torta scoffs: 'Grass will \
                 grow from your cheeks before the son of David comes.'"
                .into(),
            Dilemma::Deserter => format!(
                "A soldier of Legio X Fretensis slips out of {at}, offering weapons and camp \
                 intelligence. He could be a Roman spy."
            ),
            Dilemma::Refugees => format!(
                "Families from razed villages arrive at {at} carrying house keys and land deeds \
                 (like Babatha's archive later found in Nahal Hever), asking for shelter and food."
            ),
            Dilemma::Overstrike => "Hadrian's silver denarii circulate in the Shephelah. Every \
                 Bar Kokhba silver coin was overstruck on Roman currency with the Temple facade \
                 and 'For the Freedom of Jerusalem'."
                .into(),
            Dilemma::Harvest => format!(
                "Barley is ripe in {at}. Villagers cannot bring it in before Roman patrols sweep \
                 the fields."
            ),
            Dilemma::StaleAir => format!(
                "Oil lamps gutter in the cramped chalk tunnels under {at}. New air shafts will \
                 clear the air, though Roman scouts may spot them."
            ),
            Dilemma::FlawedBlades => "Before the revolt, Judean smiths deliberately forged Roman \
                 weapon quotas badly so inspectors would reject and leave them behind (Cassius \
                 Dio). A cache is ready."
                .into(),
            Dilemma::Hilltops => format!(
                "Fighters at {at} can wall the hilltops and link them with underground passages \
                 - a hallmark of the revolt - though building draws notice."
            ),
            Dilemma::Diaspora => "Envoys from Egypt and Cyprus bring silver. Their communities \
                 were devastated in the Kitos War (115-117 CE), yet supporters still send funds."
                .into(),
            Dilemma::Informers => {
                format!(
                    "Severus pays heavily for intelligence. Someone in the villages near {at} is \
                     informing on your tunnels."
                )
            }
            Dilemma::Gentiles => format!(
                "Non-Jewish volunteers arrive at {at} looking for Roman plunder (Cassius Dio \
                 notes many outsiders joined the revolt). They want silver up front."
            ),
            Dilemma::Prisoners => {
                format!("Fighters at {at} hold captured legionaries. Their comrades offer ransom.")
            }
            Dilemma::TekoaInforms => format!(
                "Tekoans whose houses you burned have gone to the Roman camp. They know the hill \
                 tracks around {at}."
            ),
            Dilemma::TekoaReturns => format!(
                "Their roofs repaired, the men of Tekoa return to {at}, bringing their brothers."
            ),
            Dilemma::StarFalters => "Rome has heard of a Jewish messiah, and Severus focuses on \
                 Betar. Villagers begin to doubt; later rabbinic texts would call Shimon 'Bar \
                 Koziba', Son of the Lie."
                .into(),
            Dilemma::CaveFamilies => format!(
                "The families you sheltered hold out in cliff caves near {at}. Their young men \
                 ask for weapons to fight."
            ),
            Dilemma::RefugeesCaught => format!(
                "A Roman patrol captured the families you turned away. Under interrogation, they \
                 revealed the hideouts at {at}."
            ),
            Dilemma::StrangersPay => format!(
                "The foreign mercenaries at {at} demand their promised share of plunder now."
            ),
            Dilemma::EinGediCommanders => "Yehonatan and Masabala, Bar Kokhba's historical \
                 commanders at Ein Gedi, reply that they have sent all they can. Their men \
                 resent your threats."
                .into(),
            Dilemma::Akiva => format!(
                "Romans arrest Rabbi Akiva for teaching Torah in public under Hadrian's ban and \
                 hold him in Caesarea. Fighters at {at} could raid the prison, at heavy cost."
            ),
        }
    }

    pub fn choices(self) -> Vec<Choice> {
        use Delta::*;
        let at = self.at.name();
        let c = |label, deltas: &[Delta], told: String| Choice {
            label,
            deltas: deltas.to_vec(),
            told,
        };
        match self.dilemma {
            Dilemma::Tekoa => vec![
                c(
                    "Burn their houses",
                    &[
                        Fighters(2),
                        Support(-2),
                        Noise(1),
                        Mark(self::Mark::BurnedTekoa),
                    ],
                    format!("Houses burned near {at}; Tekoan recruits return."),
                ),
                c(
                    "Let them stay home",
                    &[Support(1), Legitimacy(-1), Mark(self::Mark::SparedTekoa)],
                    "Tekoans stay home; discipline slips.".into(),
                ),
            ],
            Dilemma::EinGediGrain => vec![
                c(
                    "Threaten the commanders",
                    &[Grain(4), Support(-2), Mark(self::Mark::ThreatenedEinGedi)],
                    "Ein Gedi sends grain under threat.".into(),
                ),
                c(
                    "Buy the grain",
                    &[Silver(-2), Grain(3)],
                    "Ein Gedi sells grain to the army.".into(),
                ),
                c(
                    "Leave it to them",
                    &[Support(1)],
                    "Ein Gedi keeps its grain.".into(),
                ),
            ],
            Dilemma::FourSpecies => vec![
                c(
                    "Send runners to Ein Gedi",
                    &[Legitimacy(2), Grain(-2), Noise(2)],
                    "Four species brought from Ein Gedi for Sukkot.".into(),
                ),
                c(
                    "Skip it this year",
                    &[Legitimacy(-1)],
                    "Sukkot passes unobserved.".into(),
                ),
            ],
            Dilemma::Star => vec![
                c(
                    "Accept the title Bar Kokhba",
                    &[Legitimacy(4), Noise(3), Wrath(3), Mark(self::Mark::Messiah)],
                    "Shimon takes the title Bar Kokhba. Word reaches Rome.".into(),
                ),
                c(
                    "Remain Nasi of Israel",
                    &[Legitimacy(1), Support(1)],
                    "Shimon keeps his plain title, Nasi of Israel.".into(),
                ),
            ],
            Dilemma::Deserter => vec![
                c(
                    "Take him in",
                    &[Arms(2), Exposure(1)],
                    "Legio X deserter brings arms and risk.".into(),
                ),
                c("Turn him away", &[], "Deserter turned away.".into()),
            ],
            Dilemma::Refugees => vec![
                c(
                    "Shelter and feed them",
                    &[Support(2), Grain(-3), Mark(self::Mark::TookRefugees)],
                    format!("Displaced families sheltered at {at}."),
                ),
                c(
                    "Send them on",
                    &[Legitimacy(-1), Mark(self::Mark::TurnedRefugees)],
                    "Displaced families sent toward the desert.".into(),
                ),
            ],
            Dilemma::Overstrike => vec![
                c(
                    "Confiscate coins for minting",
                    &[Silver(3), Support(-1)],
                    "Roman silver seized in the Shephelah for overstriking.".into(),
                ),
                c(
                    "Leave the markets alone",
                    &[Support(1)],
                    "Shephelah markets left undisturbed.".into(),
                ),
            ],
            Dilemma::Harvest => vec![
                c(
                    "Send fighters to reap",
                    &[Grain(5), Exposure(2)],
                    format!("Fighters reap the {at} harvest in the open."),
                ),
                c(
                    "Leave it to the villagers",
                    &[Grain(2)],
                    format!("Villagers in {at} salvage what grain they can."),
                ),
            ],
            Dilemma::StaleAir => vec![
                c(
                    "Cut new air shafts",
                    &[Air, Noise(1)],
                    format!("Air shafts cut at {at}."),
                ),
                c(
                    "Keep the shafts sealed",
                    &[],
                    format!("Tunnels at {at} stay sealed."),
                ),
            ],
            Dilemma::FlawedBlades => vec![
                c(
                    "Buy the whole cache",
                    &[Silver(-2), Arms(4)],
                    "Rejected Roman-quota weapons bought for the rebels.".into(),
                ),
                c(
                    "Take only donations",
                    &[Arms(1)],
                    "Smiths donate a few rejected blades.".into(),
                ),
            ],
            Dilemma::Hilltops => vec![
                c(
                    "Fortify the heights",
                    &[Tunnels(1), Exposure(1)],
                    format!("Heights around {at} walled and tunneled."),
                ),
                c(
                    "Stay mobile",
                    &[Exposure(-1)],
                    format!("Bands at {at} stay on the move."),
                ),
            ],
            Dilemma::Diaspora => vec![
                c(
                    "Welcome them openly",
                    &[Silver(3), Legitimacy(1), Noise(1)],
                    "Diaspora silver received openly.".into(),
                ),
                c(
                    "Keep it quiet",
                    &[Silver(1)],
                    "A small, quiet gift of silver arrives.".into(),
                ),
            ],
            Dilemma::Informers => vec![
                c(
                    "Outbid Rome",
                    &[Silver(-2), Exposure(-1)],
                    format!("Villagers near {at} paid for silence."),
                ),
                c(
                    "Execute the informer",
                    &[Support(-1), Exposure(-2), Noise(1)],
                    format!("Informer near {at} executed."),
                ),
                c(
                    "Ignore it",
                    &[Exposure(1)],
                    format!("Informers near {at} report to Severus."),
                ),
            ],
            Dilemma::Gentiles => vec![
                c(
                    "Hire them",
                    &[Silver(-2), Fighters(3), Mark(self::Mark::HiredStrangers)],
                    format!("Foreign mercenaries join at {at}."),
                ),
                c(
                    "Turn them away",
                    &[Legitimacy(1)],
                    "Foreign volunteers turned away.".into(),
                ),
            ],
            Dilemma::Prisoners => vec![
                c(
                    "Ransom them",
                    &[Silver(3), Noise(1)],
                    "Roman prisoners ransomed for silver.".into(),
                ),
                c(
                    "Put them to work digging",
                    &[Tunnels(1)],
                    format!("Prisoners dig tunnels at {at}."),
                ),
            ],
            Dilemma::TekoaInforms => vec![
                c(
                    "Hunt them down",
                    &[Fighters(-1), Support(-1), Exposure(-1)],
                    format!("Tekoan informers hunted down near {at}."),
                ),
                c(
                    "Let them go",
                    &[Exposure(2), Wrath(2)],
                    format!("Romans learn the paths around {at}."),
                ),
            ],
            Dilemma::TekoaReturns => vec![
                c(
                    "Arm them",
                    &[Arms(-2), Fighters(3)],
                    format!("Tekoan volunteers armed at {at}."),
                ),
                c(
                    "Assign them to harvest",
                    &[Grain(3), Support(1)],
                    "Tekoans bring in grain for the revolt.".into(),
                ),
            ],
            Dilemma::StarFalters => vec![
                c(
                    "Ride out openly",
                    &[Legitimacy(2), Noise(2), Wrath(2)],
                    "Bar Kokhba rides out openly to rally the villages.".into(),
                ),
                c(
                    "Keep low and endure doubt",
                    &[Legitimacy(-3)],
                    "Messianic fervor cools.".into(),
                ),
            ],
            Dilemma::CaveFamilies => vec![
                c(
                    "Arm their sons",
                    &[Arms(-2), Fighters(2)],
                    format!("Refugee youths armed at {at}."),
                ),
                c(
                    "Keep them out of combat",
                    &[Support(1), Tunnels(1)],
                    format!("Refugees expand the caves near {at}."),
                ),
            ],
            Dilemma::RefugeesCaught => vec![
                c(
                    "Seal the outer tunnels",
                    &[Tunnels(-1), Exposure(-1)],
                    format!("Compromised tunnels sealed at {at}."),
                ),
                c(
                    "Hold position",
                    &[Exposure(2), Wrath(1)],
                    format!("Fighters at {at} hold their exposed tunnels."),
                ),
            ],
            Dilemma::StrangersPay => vec![
                c(
                    "Pay them",
                    &[Silver(-3)],
                    format!("Mercenaries paid at {at}."),
                ),
                c(
                    "Dismiss them",
                    &[Fighters(-3), Exposure(1)],
                    format!("Mercenaries leave {at}, exposing your camp."),
                ),
            ],
            Dilemma::EinGediCommanders => vec![
                c(
                    "Demand more grain",
                    &[Grain(3), Support(-2)],
                    "More grain extracted from Ein Gedi under threat.".into(),
                ),
                c(
                    "Back down",
                    &[Support(1)],
                    "Pressure on Ein Gedi eased.".into(),
                ),
            ],
            Dilemma::Akiva => vec![
                c(
                    "Raid Caesarea to free him",
                    &[
                        Fighters(-3),
                        Noise(3),
                        Wrath(2),
                        Legitimacy(2),
                        Mark(self::Mark::FreedAkiva),
                    ],
                    format!("Fighters from {at} break Rabbi Akiva out of Caesarea."),
                ),
                c(
                    "Do not attempt a rescue",
                    &[Legitimacy(-1)],
                    "Rabbi Akiva is executed at Caesarea, reciting the Shema.".into(),
                ),
            ],
        }
    }

    /// Whether a choice can be made: what it spends must be there.
    pub fn affordable(self, s: &GameState, choice: &Choice) -> bool {
        choice.deltas.iter().all(|d| match *d {
            Delta::Grain(n) => s.grain + n >= 0,
            Delta::Arms(n) => s.arms + n >= 0,
            Delta::Silver(n) => s.silver + n >= 0,
            _ => true,
        })
    }
}

/// What a choice does, in words.
pub fn describe(deltas: &[Delta]) -> String {
    if deltas.is_empty() {
        return "No effect".into();
    }
    deltas
        .iter()
        .map(|d| match *d {
            Delta::Grain(n) => format!("{n:+} grain"),
            Delta::Arms(n) => format!("{n:+} weapons"),
            Delta::Silver(n) => format!("{n:+} silver"),
            Delta::Legitimacy(n) => format!("{n:+} legitimacy"),
            Delta::Fighters(n) => format!("{n:+} fighters"),
            Delta::Support(n) => format!("{n:+} support"),
            Delta::Noise(n) => format!("{n:+} noise"),
            Delta::Exposure(n) => format!("{n:+} exposure"),
            Delta::Tunnels(n) => format!("{n:+} tunnels"),
            Delta::Air => "fresh air".into(),
            Delta::Wrath(n) => format!("{n:+} wrath"),
            Delta::Mark(_) => "later consequences".into(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn apply(s: &mut GameState, p: Pending, choice: &Choice) {
    use crate::effect::{anger, expose, hear};
    let r = p.at;
    let add = |x: &mut i32, n: i32, max: i32| *x = (*x + n).clamp(0, max);
    for d in &choice.deltas {
        match *d {
            Delta::Grain(n) => add(&mut s.grain, n, i32::MAX),
            Delta::Arms(n) => add(&mut s.arms, n, i32::MAX),
            Delta::Silver(n) => add(&mut s.silver, n, i32::MAX),
            Delta::Legitimacy(n) => add(&mut s.legitimacy, n, i32::MAX),
            Delta::Fighters(n) => add(&mut s.region_mut(r).fighters, n, i32::MAX),
            Delta::Support(n) => add(&mut s.region_mut(r).support, n, MAX_SUPPORT),
            Delta::Tunnels(n) => add(&mut s.region_mut(r).tunnels, n, MAX_TUNNELS),
            Delta::Noise(n) => hear(s, r, n),
            Delta::Exposure(n) => expose(s, r, n),
            Delta::Air => s.region_mut(r).down = 0,
            Delta::Wrath(n) => anger(s, r, n),
            Delta::Mark(mark) => s.marks.push(Marked {
                mark,
                at: r,
                month: s.month,
            }),
        }
    }
    s.say(choice.told.clone());
}

pub(crate) fn mark_seen(s: &mut GameState, d: Dilemma) {
    s.dilemmas_seen |= d.bit();
}

/// The dilemma this month brings, if any: one not yet seen whose place makes
/// sense now, picked by the omens. Once all have come, they can come again.
pub(crate) fn draw(s: &mut GameState) {
    if s.goal != Goal::War {
        return;
    }
    // What was set going comes back first, the oldest first.
    if let Some(p) = fated(s) {
        mark_seen(s, p.dilemma);
        s.dilemma = Some(p);
        return;
    }
    let mut options = eligible(s, false);
    if options.is_empty() {
        let fated = Dilemma::ALL
            .into_iter()
            .filter(|d| d.fated())
            .fold(0, |m, d| m | d.bit());
        s.dilemmas_seen &= fated;
        options = eligible(s, false);
    }
    if options.is_empty() {
        options = eligible(s, true);
    }
    if options.is_empty() {
        return;
    }
    let k = s.omen(Omen::Dilemma).within((0, options.len() as i32 - 1)) as usize;
    let p = options[k];
    s.dilemmas_seen |= p.dilemma.bit();
    s.dilemma = Some(p);
}

/// The month when Rabbi Akiva is taken, if he is still free.
pub const AKIVA: u32 = 13;

/// A dilemma that has to come now: the consequence of an earlier answer
/// whose time has come, or Akiva's arrest.
fn fated(s: &GameState) -> Option<Pending> {
    let unseen = |d: Dilemma| s.dilemmas_seen & d.bit() == 0;
    let mut due = s.marks.clone();
    due.sort_by_key(|m| m.month);
    let back = due.into_iter().find_map(|m| {
        let d = Dilemma::ALL
            .into_iter()
            .find(|d| d.cause() == Some(m.mark))?;
        let at = match d {
            Dilemma::StarFalters => Betar,
            Dilemma::EinGediCommanders => EinGedi,
            // The bands it concerns have left, or are gone.
            _ if s.region(m.at).fighters <= 0 => return None,
            _ => m.at,
        };
        (unseen(d) && s.month >= m.month + LATER).then_some(Pending { dilemma: d, at })
    });
    back.or_else(|| {
        let at = strongest(s);
        (unseen(Dilemma::Akiva) && s.month >= AKIVA && s.region(at).fighters >= 3).then_some(
            Pending {
                dilemma: Dilemma::Akiva,
                at,
            },
        )
    })
}

fn eligible(s: &GameState, again: bool) -> Vec<Pending> {
    let strong = strongest(s);
    let has = |r: RegionId| s.region(r).fighters > 0;
    Dilemma::ALL
        .into_iter()
        .filter(|d| !d.fated())
        .filter(|d| again || s.dilemmas_seen & d.bit() == 0)
        .filter_map(|dilemma| {
            let at = match dilemma {
                Dilemma::Tekoa => Herodium,
                Dilemma::EinGediGrain | Dilemma::FourSpecies => EinGedi,
                Dilemma::Star | Dilemma::Diaspora => Betar,
                Dilemma::Deserter => Jerusalem,
                Dilemma::Overstrike => Shephelah,
                Dilemma::Harvest => Shephelah,
                Dilemma::StaleAir => RegionId::ALL
                    .into_iter()
                    .filter(|&r| s.region(r).down >= 2)
                    .max_by_key(|&r| s.region(r).down)?,
                Dilemma::Refugees
                | Dilemma::FlawedBlades
                | Dilemma::Hilltops
                | Dilemma::Informers
                | Dilemma::Gentiles
                | Dilemma::Prisoners => strong,
                _ => return None,
            };
            let ok = match dilemma {
                Dilemma::Tekoa => s.region(Herodium).garrison == 0 || has(Herodium),
                Dilemma::EinGediGrain => s.region(EinGedi).free || has(EinGedi),
                Dilemma::FourSpecies => s.month >= 4,
                Dilemma::Star => s.month >= 2,
                Dilemma::Deserter => s.month >= 3,
                Dilemma::Harvest => has(Shephelah) && (5..=8).contains(&(s.month % 12)),
                Dilemma::Informers => s.severus() && has(at),
                Dilemma::Prisoners => s.roman_losses >= 4 && has(at),
                Dilemma::Hilltops | Dilemma::Gentiles | Dilemma::Refugees => has(at),
                _ => true,
            };
            ok.then_some(Pending { dilemma, at })
        })
        .collect()
}
