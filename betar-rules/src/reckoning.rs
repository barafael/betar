//! The war is measured against history. The revolt was crushed, so losing the
//! war can still be doing better than Shimon ben Kosiba did: holding Betar,
//! sparing the villages, bleeding Rome, freeing Rabbi Akiva.
//!
//! The marks are set by the history film, the war as it went played by these
//! rules: it comes out as history went on every measure.

use crate::dilemma::Mark;
use crate::map::RegionId;
use crate::state::*;

/// Roman dead that history's losses compare with: Dio's tale of the legions'
/// losses, at the scale of the game.
pub const ROME_BLED: i32 = 30;
/// Roman dead beyond what history tells.
pub const ROME_BROKEN: i32 = 60;
/// The villages' goodwill, all told, at the start of the war.
pub const GOODWILL: i32 = 19;
/// Goodwill left that is as bad as history: most of the land a desert.
pub const DESOLATE: i32 = 4;
/// Goodwill left that is better than history.
pub const SPARED: i32 = 14;
/// Legitimacy as history had it: coins, courts, leases in the Nasi's name.
pub const STATELY: i32 = 30;

/// How one measure of the war compares with history.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Worse,
    AsHistory,
    Better,
}

impl Verdict {
    pub fn told(self) -> &'static str {
        match self {
            Verdict::Worse => "worse than history",
            Verdict::AsHistory => "as in history",
            Verdict::Better => "better than history",
        }
    }
}

/// One measure of the war.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Measure {
    pub name: &'static str,
    /// What came of it in this war.
    pub yours: String,
    /// What came of it in history.
    pub history: &'static str,
    pub verdict: Verdict,
}

/// The war measured against history, and what the ending is called.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reckoning {
    pub title: &'static str,
    pub text: &'static str,
    pub measures: Vec<Measure>,
}

impl Reckoning {
    /// How many measures came out `v`.
    pub fn count(&self, v: Verdict) -> usize {
        self.measures.iter().filter(|m| m.verdict == v).count()
    }

    /// Better measures less worse ones.
    pub fn score(&self) -> i32 {
        self.count(Verdict::Better) as i32 - self.count(Verdict::Worse) as i32
    }

    /// The tally, in words.
    pub fn summary(&self) -> String {
        format!(
            "Vs. history: {} better, {} equal, {} worse.",
            self.count(Verdict::Better),
            self.count(Verdict::AsHistory),
            self.count(Verdict::Worse)
        )
    }
}

/// The war measured against history, once it is over.
pub fn reckon(s: &GameState) -> Option<Reckoning> {
    let outcome = s.outcome?;
    if s.goal != Goal::War {
        return None;
    }
    use Verdict::*;
    let mut measures = vec![];
    let mut measure = |name, yours: String, history, verdict| {
        measures.push(Measure {
            name,
            yours,
            history,
            verdict,
        })
    };
    let month = s.month.min(MONTHS);
    let (yours, verdict) = match outcome {
        Outcome::Established => (format!("State founded in month {month}"), Better),
        Outcome::Crushed => (format!("Crushed in month {month}"), Worse),
        _ => (format!("Held out all {MONTHS} months"), AsHistory),
    };
    measure(
        "The war",
        yours,
        "3.5 years (132-135 CE), ended in siege and starvation",
        verdict,
    );

    let betar = s.region(RegionId::Betar).fighters;
    let (yours, verdict) = if betar <= 0 {
        ("Fell before the end".into(), Worse)
    } else if s.encircled(RegionId::Betar) || s.columns.iter().any(|c| c.at == RegionId::Betar) {
        (format!("Besieged ({betar} bands left)"), AsHistory)
    } else {
        (format!("Held ({betar} bands, roads open)"), Better)
    };
    measure(
        "Betar",
        yours,
        "Fell after a long siege (traditionally 9 Av, 135 CE)",
        verdict,
    );

    let jerusalem = RegionId::Jerusalem;
    let (yours, verdict) = if s.region(jerusalem).free {
        ("Liberated".into(), Better)
    } else if s.was_free(jerusalem) {
        ("Held briefly".into(), AsHistory)
    } else {
        ("Never taken".into(), AsHistory)
    };
    measure(
        "Jerusalem",
        yours,
        "Coins prayed for its freedom; whether rebels held it is debated",
        verdict,
    );

    let dead = s.roman_losses;
    let verdict = if dead >= ROME_BROKEN {
        Better
    } else if dead >= ROME_BLED {
        AsHistory
    } else {
        Worse
    };
    measure(
        "Roman losses",
        format!("{dead} bands"),
        "So heavy Hadrian omitted 'I and the legions are well' to the Senate",
        verdict,
    );

    let goodwill: i32 = s.regions.iter().map(|r| r.support).sum();
    let verdict = if goodwill >= SPARED {
        Better
    } else if goodwill >= DESOLATE {
        AsHistory
    } else {
        Worse
    };
    let burned = match s.razed {
        0 => String::new(),
        1 => ", 1 razed".into(),
        n => format!(", {n} razed"),
    };
    measure(
        "Villages",
        format!("Support {goodwill}/{GOODWILL}{burned}"),
        "Dio claims 985 villages razed and Judea depopulated",
        verdict,
    );

    let akiva = if s.marked(Mark::FreedAkiva) {
        ("Rescued from Caesarea".into(), Better)
    } else if s.dilemmas_seen & crate::dilemma::Dilemma::Akiva.bit() != 0 {
        ("Executed at Caesarea".into(), AsHistory)
    } else {
        ("Never captured".into(), AsHistory)
    };
    measure(
        "Rabbi Akiva",
        akiva.0,
        "Executed at Caesarea for teaching Torah under Hadrian's ban",
        akiva.1,
    );

    let legitimacy = s.legitimacy;
    let verdict = if legitimacy >= TARGET {
        Better
    } else if legitimacy >= STATELY {
        AsHistory
    } else {
        Worse
    };
    measure(
        "Legitimacy",
        format!("{legitimacy}/{TARGET}"),
        "Coins, leases, and courts issued in Shimon's name for 3 years",
        verdict,
    );

    let score = measures
        .iter()
        .map(|m| match m.verdict {
            Better => 1,
            Worse => -1,
            AsHistory => 0,
        })
        .sum::<i32>();
    let (title, text) = match outcome {
        Outcome::Established => (
            "Year One of the Redemption",
            "Your coins circulate and courts sit openly. Severus holds the coast and calls for \
             legions, but Judea stands.",
        ),
        Outcome::Crushed => (
            "Revolt Crushed",
            "The last bands scatter into desert caves - sooner than the 132-135 CE revolt.",
        ),
        _ if score >= 3 => (
            "Hadrian Counts the Cost",
            "Severus holds the valleys, not the war. Roman losses mount and the Senate balks - \
             farther than history ever got.",
        ),
        _ if score >= 1 => (
            "Betar Holds",
            "Severus starved the countryside as in history, but your revolt stands stronger than \
             Bar Kokhba's did.",
        ),
        _ if score == 0 => (
            "Betar is besieged",
            "Severus starved the valleys one by one and dug in around Betar, as in 135 CE.",
        ),
        _ => (
            "Worse Than History",
            "Severus broke Judea faster than in 135 CE. Legions close around what remains.",
        ),
    };
    Some(Reckoning {
        title,
        text,
        measures,
    })
}

/// What came after the war as it went in history, whatever came of this one:
/// the page after the ending. Each is a heading and what the sources tell,
/// with their doubts where the sources are doubted.
pub const AFTERMATH: [(&str, &str); 8] = [
    (
        "Betar",
        "Fell in summer 135 CE (traditionally 9 Av); Shimon died there, and survivors fled to \
         Dead Sea caves.",
    ),
    (
        "Casualties",
        "Cassius Dio claims 50 forts, 985 villages, and 580,000 dead - likely inflated, but the \
         Judean hills were depopulated.",
    ),
    (
        "Exile",
        "Captives flooded slave markets from Hebron to Egypt; Jewish life shifted to the diaspora \
         for centuries.",
    ),
    (
        "Jerusalem",
        "Rebuilt as Roman Aelia Capitolina, off-limits to Jews except once a year on 9 Av to \
         mourn.",
    ),
    (
        "Renaming",
        "Rome renamed Judaea to Syria Palaestina, erasing the Jewish name from the province.",
    ),
    (
        "Decrees",
        "Rabbinic sources record bans on Torah study and circumcision (later eased by Antoninus \
         Pius) and the martyrdom of Rabbi Akiva.",
    ),
    (
        "Galilee",
        "Surviving sages regrouped at Usha in the Galilee, where Judah ha-Nasi compiled the \
         Mishnah around 200 CE.",
    ),
    (
        "His name",
        "Rabbis called him Bar Koziba ('Son of the Lie'); Christians, Bar Kokhba ('Son of the \
         Star'). His own cave letters read Shimon ben Kosiba.",
    ),
];

/// The line that leads into what came after, from how this war ended.
pub fn after(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Established => "In history, the revolt fell at Betar in 135 CE.",
        _ => "History's aftermath: the last Jewish-Roman war ended at Betar in 135 CE.",
    }
}
