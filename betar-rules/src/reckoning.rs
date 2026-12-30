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
            Verdict::AsHistory => "as history went",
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
            "Against history: better in {}, as it went in {}, worse in {}.",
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
        Outcome::Established => (format!("A state stands, in month {month}"), Better),
        Outcome::Crushed => (format!("Crushed in month {month}"), Worse),
        _ => (format!("Fought on through all {MONTHS} months"), AsHistory),
    };
    measure(
        "The war",
        yours,
        "Three and a half years, and the last of the rebels starved out of the caves",
        verdict,
    );

    let betar = s.region(RegionId::Betar).fighters;
    let (yours, verdict) = if betar <= 0 {
        ("Lost before the end".into(), Worse)
    } else if s.encircled(RegionId::Betar) || s.columns.iter().any(|c| c.at == RegionId::Betar) {
        (format!("Besieged, with {betar} bands"), AsHistory)
    } else {
        (
            format!("Holds, with {betar} bands, and its roads open"),
            Better,
        )
    };
    measure(
        "Betar",
        yours,
        "Besieged, and taken on the ninth of Av, 135",
        verdict,
    );

    let jerusalem = RegionId::Jerusalem;
    let (yours, verdict) = if s.region(jerusalem).free {
        ("The banner flies over it".into(), Better)
    } else if s.was_free(jerusalem) {
        ("Held for a time".into(), AsHistory)
    } else {
        ("Never held".into(), AsHistory)
    };
    measure(
        "Jerusalem",
        yours,
        "Whether the rebels ever held it is disputed; their coins pray for its freedom",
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
        "Rome's dead",
        format!("{dead} bands"),
        "So many that Hadrian left 'I and the legions are well' out of his letter to the Senate",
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
        1 => ", one place burned in revenge".into(),
        n => format!(", {n} places burned in revenge"),
    };
    measure(
        "The villages",
        format!("Goodwill {goodwill} of {GOODWILL} at the start{burned}"),
        "985 villages razed, Dio says, and Judea left almost a desert",
        verdict,
    );

    let akiva = if s.marked(Mark::FreedAkiva) {
        ("Freed from Caesarea".into(), Better)
    } else if s.dilemmas_seen & crate::dilemma::Dilemma::Akiva.bit() != 0 {
        ("Died at Caesarea".into(), AsHistory)
    } else {
        ("Still free when the war ended".into(), AsHistory)
    };
    measure(
        "Rabbi Akiva",
        akiva.0,
        "Flayed at Caesarea for teaching Torah in public",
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
        format!("{legitimacy} of {TARGET}"),
        "Coins, courts and land leases in the Nasi's name, for a time",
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
            "Year One of the Redemption of Israel",
            "Your coins pass from hand to hand and your courts sit in the open. Severus holds \
             the coast and writes to Hadrian for more legions. The worst may still be to come, \
             but for now there is a Jewish state in Judea.",
        ),
        Outcome::Crushed => (
            "The revolt is broken",
            "The last bands are scattered into the desert caves, with their letters and the \
             keys to houses they will not see again. It ended sooner than it did in history.",
        ),
        _ if score >= 3 => (
            "Hadrian counts the cost",
            "Severus holds the valleys but not the war. In Rome, senators ask whether Judea is \
             worth another legion, and the emperor's letters grow short. History never came \
             this close.",
        ),
        _ if score >= 1 => (
            "Betar holds out",
            "Severus never offered battle and starved the country valley by valley, as he did \
             in history. But the revolt is in better shape than his was, and the summer is \
             still to come.",
        ),
        _ if score == 0 => (
            "Betar is besieged",
            "Severus never offered battle. Valley by valley he starved the country out, and now \
             his legions dig in around Betar. So it went in history.",
        ),
        _ => (
            "Worse than history",
            "Severus has the country, and the revolt holds less of it than it did in history. \
             His legions dig in around what is left.",
        ),
    };
    Some(Reckoning {
        title,
        text,
        measures,
    })
}
