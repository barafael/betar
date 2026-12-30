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
            Dilemma::Tekoa => "The men of Tekoa",
            Dilemma::EinGediGrain => "The grain of Ein Gedi",
            Dilemma::FourSpecies => "The four species",
            Dilemma::Star => "A star from Jacob",
            Dilemma::Deserter => "A deserter from the Tenth",
            Dilemma::Refugees => "Families at the caves",
            Dilemma::Overstrike => "Roman silver in the markets",
            Dilemma::Harvest => "The harvest",
            Dilemma::StaleAir => "Bad air below",
            Dilemma::FlawedBlades => "The flawed blades",
            Dilemma::Hilltops => "The heights",
            Dilemma::Diaspora => "Silver from the diaspora",
            Dilemma::Informers => "Severus pays informers",
            Dilemma::Gentiles => "Strangers who would fight",
            Dilemma::Prisoners => "Roman prisoners",
            Dilemma::TekoaInforms => "The burned of Tekoa",
            Dilemma::TekoaReturns => "Tekoa comes back",
            Dilemma::StarFalters => "Where is the Redemption?",
            Dilemma::CaveFamilies => "The families in the caves",
            Dilemma::RefugeesCaught => "The families you sent on",
            Dilemma::StrangersPay => "The strangers want their share",
            Dilemma::EinGediCommanders => "Yehonatan and Masabala",
            Dilemma::Akiva => "Rabbi Akiva is taken",
        }
    }

    pub fn text(self) -> String {
        let at = self.at.name();
        match self.dilemma {
            Dilemma::Tekoa => format!(
                "Men of Tekoa near {at} have gone home to mend their roofs instead of serving. \
                 A letter of the Nasi threatens to burn the houses of any Tekoan found shirking."
            ),
            Dilemma::EinGediGrain => "The commanders at Ein Gedi sit, eat and drink from the \
                 goods of the house of Israel, a letter complains, and care nothing for their \
                 brothers. Their storehouses are full."
                .into(),
            Dilemma::FourSpecies => "Sukkot is near. The camp asks for palm branches, citrons, \
                 myrtle and willow, to be brought up from Ein Gedi for the festival."
                .into(),
            Dilemma::Star => "Rabbi Akiva has called the Nasi the star that steps forth from \
                 Jacob, the King Messiah. Rabbi Yohanan ben Torta answers that grass will grow \
                 from Akiva's cheeks before the son of David comes."
                .into(),
            Dilemma::Deserter => format!(
                "A soldier of Legio X Fretensis slips out of {at} and offers his sword, and \
                 what he knows of the camp. He may be what he says."
            ),
            Dilemma::Refugees => format!(
                "Families from the villages Rome has burned come to the hiding places at {at}, \
                 with their keys, their deeds, and nothing to eat."
            ),
            Dilemma::Overstrike => "Denarii and tetradrachms with Hadrian's head pass through \
                 the markets of the Shephelah. Struck again, they would carry the temple and \
                 'For the Freedom of Jerusalem'."
                .into(),
            Dilemma::Harvest => format!(
                "The barley stands ripe in {at}. The villagers cannot bring it in alone before \
                 the Romans come through."
            ),
            Dilemma::StaleAir => format!(
                "The bands at {at} have been below so long that lamps gutter in the tunnels. \
                 New air shafts would help, but they show from the hillside."
            ),
            Dilemma::FlawedBlades => "The smiths forge the weapons Rome demands of them a \
                 little badly, so that they are rejected and left with the makers, as Dio tells. \
                 A stack of rejected blades waits in the villages."
                .into(),
            Dilemma::Hilltops => format!(
                "The bands at {at} could take the heights around them and fortify them with \
                 walls and passages underground, as Dio says the rebels did everywhere."
            ),
            Dilemma::Diaspora => "Messengers from the Jews of Egypt and Cyprus come with \
                 silver. They would have it known that they stand with Israel."
                .into(),
            Dilemma::Informers => {
                format!("Severus pays for news. In the villages around {at}, someone is talking.")
            }
            Dilemma::Gentiles => format!(
                "Men of other nations come to {at}, eager for the spoils, as Dio says many did. \
                 They want silver first."
            ),
            Dilemma::Prisoners => format!(
                "The bands at {at} hold Roman prisoners taken in the fighting. Their friends \
                 would pay for them."
            ),
            Dilemma::TekoaInforms => format!(
                "Men of Tekoa whose houses were burned have been seen at the Roman camp, \
                 talking. They know the paths around {at}."
            ),
            Dilemma::TekoaReturns => format!(
                "The roofs are mended. The men of Tekoa come back to the bands at {at}, and \
                 bring their brothers."
            ),
            Dilemma::StarFalters => "Rome has heard of a messiah, and Severus asks after \
                 Betar. In the villages, men ask why the Redemption tarries. In later years \
                 the rabbis would call the Nasi Bar Koziba, the son of the lie."
                .into(),
            Dilemma::CaveFamilies => format!(
                "The families you took in hide in the caves above the gorges near {at}, with \
                 their deeds, their letters and their keys, as the finds in the Cave of Letters \
                 show. Their sons ask to fight."
            ),
            Dilemma::RefugeesCaught => format!(
                "A Roman patrol caught the families you sent on. Under the lash, they told of \
                 the hiding places at {at}."
            ),
            Dilemma::StrangersPay => format!(
                "The strangers who fight at {at} want their share of spoils not yet taken, and \
                 say so loudly."
            ),
            Dilemma::EinGediCommanders => "Yehonatan and Masabala, the commanders at Ein \
                 Gedi, answer the Nasi's threats: they have sent what they can. A letter of the \
                 Nasi to them survives: 'you sit, eat and drink... and care nothing for your \
                 brothers'. Their men grumble."
                .into(),
            Dilemma::Akiva => format!(
                "Rabbi Akiva has been taken for teaching Torah in public, against Hadrian's \
                 ban, and is held at Caesarea. The sources differ on when. The bands at {at} \
                 could try to free him."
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
                    format!("Houses burn near {at}. The men of Tekoa return to the ranks."),
                ),
                c(
                    "Let them mend their roofs",
                    &[Support(1), Legitimacy(-1), Mark(self::Mark::SparedTekoa)],
                    "The Tekoans stay home. Some say the Nasi has gone soft.".into(),
                ),
            ],
            Dilemma::EinGediGrain => vec![
                c(
                    "Threaten them",
                    &[Grain(4), Support(-2), Mark(self::Mark::ThreatenedEinGedi)],
                    "Ein Gedi sends grain, and resentment with it.".into(),
                ),
                c(
                    "Pay in silver",
                    &[Silver(-2), Grain(3)],
                    "Ein Gedi sells its grain to the cause.".into(),
                ),
                c(
                    "Trust their loyalty",
                    &[Support(1)],
                    "The storehouses of Ein Gedi stay shut, for now.".into(),
                ),
            ],
            Dilemma::FourSpecies => vec![
                c(
                    "Send for them",
                    &[Legitimacy(2), Grain(-2), Noise(2)],
                    "The festival is kept in the camp, with palms from Ein Gedi.".into(),
                ),
                c(
                    "Not this year",
                    &[Legitimacy(-1)],
                    "Sukkot passes without the four species.".into(),
                ),
            ],
            Dilemma::Star => vec![
                c(
                    "Be the Son of the Star",
                    &[Legitimacy(4), Noise(3), Wrath(3), Mark(self::Mark::Messiah)],
                    "Bar Kokhba, they call him now. Rome hears of a messiah.".into(),
                ),
                c(
                    "Stay Nasi of Israel",
                    &[Legitimacy(1), Support(1)],
                    "Shimon ben Kosiba keeps his plain title.".into(),
                ),
            ],
            Dilemma::Deserter => vec![
                c(
                    "Take him in",
                    &[Arms(2), Exposure(1)],
                    "The deserter brings blades, and the camp talks of him.".into(),
                ),
                c(
                    "Turn him away",
                    &[],
                    "The deserter is sent off into the hills.".into(),
                ),
            ],
            Dilemma::Refugees => vec![
                c(
                    "Take them in",
                    &[Support(2), Grain(-3), Mark(self::Mark::TookRefugees)],
                    format!("The families of the burned villages hide at {at}."),
                ),
                c(
                    "Send them on",
                    &[Legitimacy(-1), Mark(self::Mark::TurnedRefugees)],
                    "The families wander on toward the desert caves.".into(),
                ),
            ],
            Dilemma::Overstrike => vec![
                c(
                    "Gather the coins",
                    &[Silver(3), Support(-1)],
                    "Roman coins are gathered in the Shephelah for overstriking.".into(),
                ),
                c(
                    "Leave the markets be",
                    &[Support(1)],
                    "The markets of the Shephelah trade on undisturbed.".into(),
                ),
            ],
            Dilemma::Harvest => vec![
                c(
                    "Send the bands to reap",
                    &[Grain(5), Exposure(2)],
                    format!("The bands bring in the harvest of {at}, in plain view."),
                ),
                c(
                    "Let the villagers reap",
                    &[Grain(2)],
                    format!("The villagers of {at} bring in what they can."),
                ),
            ],
            Dilemma::StaleAir => vec![
                c(
                    "Cut new shafts",
                    &[Air, Noise(1)],
                    format!("New air shafts are cut at {at}."),
                ),
                c(
                    "Endure it",
                    &[],
                    format!("The bands at {at} endure the air."),
                ),
            ],
            Dilemma::FlawedBlades => vec![
                c(
                    "Buy them all",
                    &[Silver(-2), Arms(4)],
                    "The rejected blades are bought up and handed out.".into(),
                ),
                c(
                    "Take what they spare",
                    &[Arms(1)],
                    "A few rejected blades find their way to the bands.".into(),
                ),
            ],
            Dilemma::Hilltops => vec![
                c(
                    "Fortify the heights",
                    &[Tunnels(1), Exposure(1)],
                    format!("The heights around {at} are walled and tunneled."),
                ),
                c(
                    "Stay on the move",
                    &[Exposure(-1)],
                    format!("The bands at {at} keep moving."),
                ),
            ],
            Dilemma::Diaspora => vec![
                c(
                    "Accept it openly",
                    &[Silver(3), Legitimacy(1), Noise(1)],
                    "Silver from Egypt and Cyprus is welcomed openly.".into(),
                ),
                c(
                    "Ask them to keep quiet",
                    &[Silver(1)],
                    "A little silver arrives, quietly.".into(),
                ),
            ],
            Dilemma::Informers => vec![
                c(
                    "Outbid him",
                    &[Silver(-2), Exposure(-1)],
                    format!("The villages around {at} are paid for their silence."),
                ),
                c(
                    "Make an example",
                    &[Support(-1), Exposure(-2), Noise(1)],
                    format!("An informer is found near {at}, and an example made."),
                ),
                c(
                    "Let it be",
                    &[Exposure(1)],
                    format!("Word of {at} reaches Severus."),
                ),
            ],
            Dilemma::Gentiles => vec![
                c(
                    "Hire them",
                    &[Silver(-2), Fighters(3), Mark(self::Mark::HiredStrangers)],
                    format!("Foreign fighters join the bands at {at}."),
                ),
                c(
                    "Only Israel fights for Israel",
                    &[Legitimacy(1)],
                    "The strangers are sent away.".into(),
                ),
            ],
            Dilemma::Prisoners => vec![
                c(
                    "Ransom them",
                    &[Silver(3), Noise(1)],
                    "The prisoners are ransomed.".into(),
                ),
                c(
                    "Put them to digging",
                    &[Tunnels(1)],
                    format!("The prisoners dig tunnels at {at}."),
                ),
            ],
            Dilemma::TekoaInforms => vec![
                c(
                    "Hunt them down",
                    &[Fighters(-1), Support(-1), Exposure(-1)],
                    format!("The talkers of Tekoa are hunted down in the hills around {at}."),
                ),
                c(
                    "Let them talk",
                    &[Exposure(2), Wrath(2)],
                    format!("The Romans learn the paths around {at}."),
                ),
            ],
            Dilemma::TekoaReturns => vec![
                c(
                    "Arm them",
                    &[Arms(-2), Fighters(3)],
                    format!("The men of Tekoa take up arms at {at}."),
                ),
                c(
                    "Send them to the fields",
                    &[Grain(3), Support(1)],
                    "The Tekoans bring in their fields for the bands.".into(),
                ),
            ],
            Dilemma::StarFalters => vec![
                c(
                    "Show them a sign",
                    &[Legitimacy(2), Noise(2), Wrath(2)],
                    "The Nasi rides out in the open, and the villages cheer the star.".into(),
                ),
                c(
                    "Let them doubt",
                    &[Legitimacy(-3)],
                    "The talk of a messiah fades, and with it some of the faith.".into(),
                ),
            ],
            Dilemma::CaveFamilies => vec![
                c(
                    "Arm their sons",
                    &[Arms(-2), Fighters(2)],
                    format!("The sons of the families in the caves join the bands at {at}."),
                ),
                c(
                    "Keep them hidden",
                    &[Support(1), Tunnels(1)],
                    format!("The families widen the caves near {at}, and keep still."),
                ),
            ],
            Dilemma::RefugeesCaught => vec![
                c(
                    "Abandon the outer tunnels",
                    &[Tunnels(-1), Exposure(-1)],
                    format!("The bands at {at} seal the tunnels the families knew of."),
                ),
                c(
                    "Hold and hope",
                    &[Exposure(2), Wrath(1)],
                    format!("The bands at {at} stay where they are, and wait."),
                ),
            ],
            Dilemma::StrangersPay => vec![
                c(
                    "Pay them",
                    &[Silver(-3)],
                    format!("The strangers at {at} are paid."),
                ),
                c(
                    "Send them away",
                    &[Fighters(-3), Exposure(1)],
                    format!("The strangers leave {at}, and talk on the way."),
                ),
            ],
            Dilemma::EinGediCommanders => vec![
                c(
                    "Demand more",
                    &[Grain(3), Support(-2)],
                    "Another threatening letter goes down to Ein Gedi, and more grain comes \
                     up."
                    .into(),
                ),
                c(
                    "Ease off",
                    &[Support(1)],
                    "The Nasi lets Ein Gedi be.".into(),
                ),
            ],
            Dilemma::Akiva => vec![
                c(
                    "Strike to free him",
                    &[
                        Fighters(-3),
                        Noise(3),
                        Wrath(2),
                        Legitimacy(2),
                        Mark(self::Mark::FreedAkiva),
                    ],
                    format!(
                        "Bands from {at} break into the prison at Caesarea and carry Rabbi \
                         Akiva off into the hills."
                    ),
                ),
                c(
                    "Mourn him",
                    &[Legitimacy(-1)],
                    "Rabbi Akiva is flayed at Caesarea, saying the Shema as he dies.".into(),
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
        return "Nothing changes".into();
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
            Delta::Wrath(n) => format!("{n:+} Roman wrath"),
            Delta::Mark(_) => "it will come back".into(),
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
