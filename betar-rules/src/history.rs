//! The war as it went, as a film: the rebels' moves and the month's hard
//! choices as the sources tell them, with what the sources say. Rome moves by
//! itself, by the same rules as in the game, and with the omens and dice fixed
//! the film comes out the same every time.

use crate::dilemma::{Dilemma, Pending};
use crate::map::RegionId::{self, *};
use crate::{Dice, Effect, GameState, Order, Posture, RuleError, apply_effect, rome};

/// The omens and the dice of the film.
pub const SEED: u64 = 135;

/// One step of the film.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beat {
    /// A caption: a heading, and what the sources say.
    Say(&'static str, &'static str),
    /// The month's hard choice, in place of the one the omens bring; `None`
    /// where the sources tell of none.
    Pose(Option<(Dilemma, RegionId)>),
    Answer(u8),
    Order(RegionId, Order),
    Posture(RegionId, Posture),
    /// The month passes to the Romans.
    End,
}

impl Beat {
    /// What it does to the game, if anything. Only an order takes `rolls`.
    pub fn effect(self, rolls: impl FnOnce() -> [crate::Roll; 2]) -> Option<Effect> {
        Some(match self {
            Beat::Say(..) => return None,
            Beat::Pose(p) => Effect::Pose {
                dilemma: p.map(|(dilemma, at)| Pending { dilemma, at }),
            },
            Beat::Answer(choice) => Effect::Answer { choice },
            Beat::Order(at, order) => Effect::Rebel {
                at,
                order,
                rolls: rolls(),
            },
            Beat::Posture(at, posture) => Effect::Posture { at, posture },
            Beat::End => Effect::EndRebelPhase,
        })
    }

    /// Where it happens, for the camera.
    pub fn place(self) -> Option<RegionId> {
        match self {
            Beat::Pose(Some((_, at))) | Beat::Order(at, _) | Beat::Posture(at, _) => Some(at),
            _ => None,
        }
    }
}

/// The game the film starts from.
pub fn start() -> GameState {
    GameState::new(SEED)
}

use Beat::*;

/// The film, beat by beat.
pub fn script() -> Vec<Beat> {
    vec![
        Say(
            "Judea, 132 CE",
            "Hadrian rebuilt Jerusalem as a Roman colony, Aelia Capitolina, with a temple to \
             Jupiter. Once he left the East, Judea rose under Shimon ben Kosiba. This replay \
             runs the historical war under the game's rules.",
        ),
        // Month 1
        Say(
            "Tunnels and Rejected Blades",
            "Cassius Dio writes that Judean smiths deliberately made Roman weapon quotas \
             defective so inspectors would leave them behind. Rebels fortified strongholds \
             and dug underground hideouts with air shafts.",
        ),
        Pose(Some((Dilemma::FlawedBlades, Betar))),
        Answer(1),
        Posture(Herodium, Posture::Forage),
        Order(
            Herodium,
            Order::March {
                to: Shephelah,
                count: 1,
            },
        ),
        Posture(EinGedi, Posture::Recruit),
        Order(EinGedi, Order::Storm),
        Posture(Shephelah, Posture::Recruit),
        Posture(Betar, Posture::Recruit),
        End,
        // Month 2
        Say(
            "Year One of the Redemption",
            "Rebels dated coins and contracts 'Year One of the Redemption of Israel' under \
             'Shimon, Nasi of Israel.' Bands held the fortified hills and ambushed Roman \
             columns.",
        ),
        Pose(Some((Dilemma::Hilltops, Betar))),
        Answer(0),
        Posture(EinGedi, Posture::LieLow),
        Posture(Herodium, Posture::LieLow),
        Order(Betar, Order::Storm),
        Order(
            EinGedi,
            Order::March {
                to: Herodium,
                count: 1,
            },
        ),
        Posture(Betar, Posture::Forage),
        End,
        // Month 3
        Say(
            "Foreign Volunteers",
            "Outsiders joined the revolt for plunder; Dio writes that 'the whole earth, one \
             might almost say, was stirred up.' Roman columns landing at Caesarea had to \
             climb through the Shephelah.",
        ),
        Pose(Some((Dilemma::Gentiles, Shephelah))),
        Answer(0),
        Posture(Betar, Posture::LieLow),
        Order(Betar, Order::Proclaim),
        Posture(EinGedi, Posture::Dig),
        Posture(Shephelah, Posture::LieLow),
        Posture(Herodium, Posture::Forage),
        Order(Herodium, Order::Ambush),
        End,
        // Month 4
        Say(
            "Bar Kokhba",
            "Rabbi Akiva hailed Shimon as the star of Numbers 24:17: Bar Kokhba, Son of the \
             Star. Rabbi Yohanan ben Torta answered that grass would grow from Akiva's cheeks \
             before the Messiah came.",
        ),
        Pose(Some((Dilemma::Star, Betar))),
        Answer(0),
        End,
        // Month 5
        Say(
            "Overstruck Silver",
            "Every silver coin of the revolt was hammered over Roman denarii and tetradrachms \
             of Trajan and Hadrian, stamped with the Temple facade and 'For the Freedom of \
             Jerusalem.'",
        ),
        Pose(Some((Dilemma::Overstrike, Shephelah))),
        Answer(0),
        Posture(Herodium, Posture::Dig),
        Posture(EinGedi, Posture::Recruit),
        Order(EinGedi, Order::Storm),
        Posture(Shephelah, Posture::Recruit),
        Posture(Betar, Posture::Forage),
        Order(Shephelah, Order::Ambush),
        End,
        // Month 6
        Say(
            "Letters from Nahal Hever",
            "In 1960-61, archaeologists found Bar Kokhba's letters in a cave near Ein Gedi. \
             To its commanders he wrote: 'You sit, eat, and drink from the goods of Israel \
             and care nothing for your brothers.'",
        ),
        Pose(Some((Dilemma::EinGediGrain, EinGedi))),
        Answer(0),
        Posture(Shephelah, Posture::Forage),
        Order(
            Betar,
            Order::March {
                to: BethHoron,
                count: 1,
            },
        ),
        Posture(Betar, Posture::Recruit),
        Posture(EinGedi, Posture::LieLow),
        Posture(BethHoron, Posture::Dig),
        Order(Shephelah, Order::Trap { road: Herodium }),
        End,
        // Month 7
        Say(
            "The Four Species",
            "Another Nahal Hever letter orders palm branches, citrons, myrtle, and willow \
             sent up from the oasis at Ein Gedi so the rebel camp could keep Sukkot.",
        ),
        Pose(Some((Dilemma::FourSpecies, EinGedi))),
        Answer(0),
        Order(
            Betar,
            Order::March {
                to: Herodium,
                count: 2,
            },
        ),
        Posture(Shephelah, Posture::Dig),
        Posture(EinGedi, Posture::Dig),
        Posture(Herodium, Posture::Forage),
        Posture(BethHoron, Posture::LieLow),
        Order(Shephelah, Order::Ambush),
        End,
        // Month 8
        Say(
            "Tekoa and Severus",
            "Bar Kokhba threatened to burn the houses of Tekoan shirkers. Meanwhile Hadrian \
             recalled his best general, Sextus Julius Severus, from Britain, with legions \
             from the Danube.",
        ),
        Pose(Some((Dilemma::Tekoa, Herodium))),
        Answer(0),
        Order(
            EinGedi,
            Order::March {
                to: Herodium,
                count: 1,
            },
        ),
        Order(Shephelah, Order::Hide),
        Posture(Shephelah, Posture::LieLow),
        Posture(Herodium, Posture::Recruit),
        Posture(BethHoron, Posture::Recruit),
        End,
        // Month 9
        Say(
            "Julius Severus",
            "Seeing rebel numbers and desperation, Severus avoided open battle. Dio writes \
             that he intercepted small groups, cut off food, and crushed them slowly at low \
             Roman risk.",
        ),
        Pose(Some((Dilemma::EinGediCommanders, EinGedi))),
        Answer(0),
        Order(
            Shephelah,
            Order::March {
                to: Betar,
                count: 9,
            },
        ),
        Order(
            Herodium,
            Order::March {
                to: Betar,
                count: 4,
            },
        ),
        Posture(Betar, Posture::LieLow),
        End,
        // Month 10
        Say(
            "Fifty Strongholds",
            "Dio records 50 major outposts and 985 villages razed to the ground. Rebels \
             abandoned indefensible positions and withdrew.",
        ),
        Pose(None),
        Order(Betar, Order::Hide),
        Order(
            BethHoron,
            Order::March {
                to: Betar,
                count: 3,
            },
        ),
        End,
        // Month 11
        Say(
            "Cave of Letters",
            "Civilian families fled into desert cliff caves with their possessions. In the \
             Cave of Letters lay Babatha's archive: marriage contracts, land deeds, and \
             house keys.",
        ),
        Pose(Some((Dilemma::Refugees, Betar))),
        Answer(0),
        End,
        // Month 12
        Say(
            "Famine Underground",
            "Air fouled in the hiding complexes. According to Dio, more perished from \
             hunger, disease, and fire than by the sword.",
        ),
        Pose(Some((Dilemma::StaleAir, Betar))),
        Answer(1),
        End,
        // Month 13
        Say(
            "Hadrian's Letter to the Senate",
            "Roman casualties were severe. Reporting to the Senate, Hadrian omitted the \
             standard imperial greeting: 'I and the legions are well.'",
        ),
        Pose(Some((Dilemma::Akiva, Betar))),
        Answer(1),
        End,
        // Month 14
        Say(
            "Fall Back to Betar",
            "Severus cleared the countryside valley by valley. Surviving fighters pulled \
             back to Betar, a walled hilltop town southwest of Jerusalem.",
        ),
        Pose(Some((Dilemma::CaveFamilies, Betar))),
        Answer(1),
        End,
        // Month 15
        Say(
            "Betar",
            "The last rebel bands gather around Bar Kokhba at Betar.",
        ),
        Pose(None),
        End,
        // Month 16
        Say(
            "Encircled",
            "Roman columns seal every road around Betar. Supply stops.",
        ),
        Pose(None),
        End,
        // Month 17
        Say(
            "The Siege",
            "Eusebius writes that in Hadrian's eighteenth year (135 CE), the war peaked at \
             Betar: a long siege ended by hunger and thirst.",
        ),
        Pose(None),
        End,
        // Month 18
        Say("The Last Month", "Betar holds out a little longer."),
        Pose(None),
        End,
        Say(
            "Aftermath",
            "Betar fell in 135 CE, traditionally on 9 Av, the date both Temples fell. Bar \
             Kokhba died there; Rabbi Akiva was executed at Caesarea. Dio claims 580,000 \
             killed in combat plus countless more by famine. Jews were barred from Aelia \
             Capitolina, and Judaea was renamed Syria Palaestina. Press Enter to play.",
        ),
    ]
}

/// Plays `beats` from [`start`] as the app does: the Romans move between
/// months. Returns the game, and each beat that could not be played, with why.
pub fn play(beats: &[Beat]) -> (GameState, Vec<(usize, RuleError)>) {
    let mut s = start();
    let mut dice = Dice::new(SEED);
    let mut failed = vec![];
    for (i, b) in beats.iter().enumerate() {
        if s.outcome.is_some() {
            break;
        }
        if let Some(e) = b.effect(|| dice.rolls()) {
            if let Err(err) = apply_effect(&mut s, &e) {
                failed.push((i, err));
            }
        }
        if *b == End && s.outcome.is_none() {
            rome::finish_phase(&mut s);
        }
    }
    (s, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every beat plays, and the war ends as it did: Betar besieged.
    #[test]
    fn the_war_as_it_went() {
        let beats = script();
        if std::env::var("SNAPSHOTS").is_ok() {
            for (i, _) in beats.iter().enumerate().filter(|(_, b)| **b == End) {
                let (t, _) = play(&beats[..=i]);
                let places: Vec<_> = RegionId::ALL
                    .into_iter()
                    .map(|r| {
                        let g = t.region(r);
                        format!(
                            "{:?} {}f/{}g{}{}",
                            r,
                            g.fighters,
                            g.garrison,
                            if g.free { " banner" } else { "" },
                            if g.hidden() { "" } else { " seen" }
                        )
                    })
                    .collect();
                let cols: Vec<_> = t
                    .columns
                    .iter()
                    .map(|c| format!("{}@{:?}", c.strength, c.at))
                    .collect();
                println!(
                    "== start of month {} legit {} grain {}: {} | {}",
                    t.month,
                    t.legitimacy,
                    t.grain,
                    places.join(", "),
                    cols.join(" ")
                );
            }
        }
        let (s, failed) = play(&beats);
        let mut month = 0;
        for (m, line) in &s.log {
            if *m != month {
                month = *m;
                println!("--- month {m}");
            }
            println!("{line}");
        }
        println!(
            "--- end: month {} {:?}, legitimacy {}",
            s.month, s.outcome, s.legitimacy
        );
        for r in RegionId::ALL {
            let g = s.region(r);
            println!(
                "{:12} fighters {:2} exposure {} tunnels {} garrison {:2} free {}",
                r.name(),
                g.fighters,
                g.exposure,
                g.tunnels,
                g.garrison,
                g.free
            );
        }
        for c in &s.columns {
            println!("column {} at {}", c.strength, c.at.name());
        }
        for i in rome::forecast(&s) {
            println!("rome: {:?} -> {:?} ({:?})", i.from, i.to, i.why);
        }
        if let Some(d) = s.dilemma {
            println!("omens bring: {:?} at {:?}", d.dilemma, d.at);
        }
        assert!(
            failed.is_empty(),
            "beats that could not be played: {failed:?}"
        );
        assert_eq!(
            s.outcome,
            Some(crate::Outcome::Unfinished),
            "Betar is besieged at the end"
        );
        assert!(
            s.region(Betar).fighters > 0,
            "the last bands hold out in Betar"
        );
        let r = crate::reckoning::reckon(&s).expect("the war is over");
        println!("{}: {}", r.title, r.summary());
        for m in &r.measures {
            println!("  {}: {} ({})", m.name, m.yours, m.verdict.told());
        }
        assert_eq!(
            r.title, "Betar is besieged",
            "the film goes as history went"
        );
    }
}
