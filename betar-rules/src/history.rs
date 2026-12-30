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
            "Hadrian has refounded Jerusalem as a Roman colony, Aelia Capitolina, and set a \
             temple of Jupiter where the Temple stood. While he was near, in Egypt and \
             Syria, says Cassius Dio, the Jews kept quiet; when he had gone, they rose \
             openly, led by Shimon ben Kosiba. This film plays the war by the game's own \
             rules, with the hard choices the sources record. Rome moves by itself.",
        ),
        // Month 1
        Say(
            "The hiding places",
            "The smiths had forged the weapons Rome demanded of them a little badly, says \
             Dio, so that they would be rejected and left with the makers. Now the rebels \
             took the strong places of the country and fortified them with mines and walls, \
             as refuges, with passages underground for air and light. Betar falls to them \
             first.",
        ),
        Pose(Some((Dilemma::FlawedBlades, Betar))),
        Answer(1),
        Order(
            EinGedi,
            Order::March {
                to: Herodium,
                count: 1,
            },
        ),
        Posture(Betar, Posture::Forage),
        Posture(Herodium, Posture::Recruit),
        Posture(EinGedi, Posture::Recruit),
        Order(Betar, Order::Storm),
        Posture(Shephelah, Posture::Forage),
        End,
        // Month 2
        Say(
            "Year One of the Redemption of Israel",
            "The rebels kept their own years. Their coins and contracts are dated 'Year One \
             of the Redemption of Israel', and name 'Shimon, Nasi of Israel'. The bands \
             keep to the heights, walled and tunneled, as Dio says they did everywhere, and \
             strike at the columns sent against them.",
        ),
        Pose(Some((Dilemma::Hilltops, Betar))),
        Answer(0),
        Posture(Betar, Posture::Dig),
        Posture(Shephelah, Posture::Recruit),
        Order(
            Herodium,
            Order::March {
                to: Shephelah,
                count: 6,
            },
        ),
        Posture(EinGedi, Posture::Dig),
        Order(Shephelah, Order::Ambush),
        End,
        // Month 3
        Say(
            "Men of other nations",
            "Many outside nations joined them too, Dio says, eager for gain, and the whole \
             earth, one might almost say, was stirred up over it. Roman columns landing at \
             Caesarea must climb through the Shephelah, where the bands lie in wait on the \
             road.",
        ),
        Pose(Some((Dilemma::Gentiles, Shephelah))),
        Answer(0),
        Posture(EinGedi, Posture::LieLow),
        Order(
            Betar,
            Order::March {
                to: Herodium,
                count: 2,
            },
        ),
        Order(Shephelah, Order::Trap { road: Caesarea }),
        Posture(Betar, Posture::Recruit),
        Posture(Herodium, Posture::Forage),
        Posture(Shephelah, Posture::LieLow),
        End,
        // Month 4
        Say(
            "A star from Jacob",
            "Rabbi Akiva, the greatest sage of his day, read Numbers 24:17 of him: 'a star \
             shall step forth from Jacob'. So he was called Bar Kokhba, son of the star. \
             Rabbi Yohanan ben Torta answered: 'Akiva, grass will grow from your cheeks, \
             and the son of David will still not have come.' Whether the rebels ever held \
             Jerusalem itself is disputed; here a band slips into the city.",
        ),
        Pose(Some((Dilemma::Star, Betar))),
        Answer(0),
        Order(
            Betar,
            Order::March {
                to: Jerusalem,
                count: 1,
            },
        ),
        Posture(Betar, Posture::Dig),
        Order(Shephelah, Order::Proclaim),
        Posture(Jerusalem, Posture::Forage),
        Posture(Herodium, Posture::Recruit),
        Posture(Shephelah, Posture::Recruit),
        Posture(EinGedi, Posture::Recruit),
        End,
        // Month 5
        Say(
            "Roman silver, struck again",
            "Every silver coin of the revolt was struck over a Roman one: denarii and \
             tetradrachms of Trajan and Hadrian, hammered and struck anew with the facade \
             of the Temple and 'For the Freedom of Jerusalem'. Often the old emperor still \
             shows through.",
        ),
        Pose(Some((Dilemma::Overstrike, Shephelah))),
        Answer(0),
        Posture(Herodium, Posture::Dig),
        Order(Betar, Order::Proclaim),
        Posture(Jerusalem, Posture::Recruit),
        Posture(EinGedi, Posture::LieLow),
        Order(Shephelah, Order::Trap { road: Caesarea }),
        Posture(Shephelah, Posture::LieLow),
        End,
        // Month 6
        Say(
            "Letters from the caves",
            "In 1960 and 1961, letters of Shimon ben Kosiba to his commanders were found in \
             a cave above Nahal Hever, near Ein Gedi. To the men of Ein Gedi he writes: \
             'You sit, eat and drink from the goods of the house of Israel, and care \
             nothing for your brothers.'",
        ),
        Pose(Some((Dilemma::EinGediGrain, EinGedi))),
        Answer(0),
        Order(
            Jerusalem,
            Order::March {
                to: Betar,
                count: 1,
            },
        ),
        Posture(EinGedi, Posture::Forage),
        Posture(Betar, Posture::Recruit),
        Order(
            Herodium,
            Order::March {
                to: Shephelah,
                count: 3,
            },
        ),
        Posture(Jerusalem, Posture::Dig),
        Posture(Shephelah, Posture::Recruit),
        End,
        // Month 7
        Say(
            "The four species",
            "Another letter asks for palm branches, citrons, myrtle and willow to be sent \
             up to the camp, so that Sukkot can be kept as the law commands, even in the \
             war. Ein Gedi, an oasis of palms by the Dead Sea, is held by the rebels.",
        ),
        Pose(Some((Dilemma::FourSpecies, EinGedi))),
        Answer(0),
        Order(EinGedi, Order::Storm),
        Posture(Shephelah, Posture::Forage),
        Posture(Jerusalem, Posture::Recruit),
        Order(Shephelah, Order::Trap { road: Caesarea }),
        Posture(Betar, Posture::LieLow),
        Posture(EinGedi, Posture::Dig),
        End,
        // Month 8
        Say(
            "The men of Tekoa",
            "A letter of the Nasi threatens: any man of Tekoa found shirking with you, the \
             houses they live in will be burned. Meanwhile Hadrian has called his best \
             general, Sextus Julius Severus, from Britain, and legions and detachments from \
             the Danube are on their way.",
        ),
        Pose(Some((Dilemma::Tekoa, Herodium))),
        Answer(0),
        Order(
            Herodium,
            Order::March {
                to: Shephelah,
                count: 1,
            },
        ),
        Order(
            Shephelah,
            Order::March {
                to: Herodium,
                count: 15,
            },
        ),
        Posture(EinGedi, Posture::LieLow),
        Posture(Herodium, Posture::Forage),
        Posture(Jerusalem, Posture::LieLow),
        Posture(Betar, Posture::Recruit),
        End,
        // Month 9
        Say(
            "Julius Severus",
            "Severus did not venture to attack in the open anywhere, Dio writes, seeing \
             their numbers and their desperation; but by intercepting small groups, \
             depriving them of food and shutting them up, he was able, slowly but with \
             little danger, to crush, exhaust and exterminate them. The bands go to ground.",
        ),
        Pose(None),
        Order(Betar, Order::Hide),
        Posture(Betar, Posture::LieLow),
        Order(Herodium, Order::Trap { road: Jerusalem }),
        Posture(EinGedi, Posture::LieLow),
        End,
        // Month 10
        Say(
            "Fifty strongholds",
            "Very few of them survived, says Dio. Fifty of their most important outposts \
             and nine hundred and eighty-five of their best-known villages were razed to \
             the ground. The rebels give up the places they cannot hold.",
        ),
        Pose(None),
        End,
        // Month 11
        Say(
            "Families in the caves",
            "Families fled to the caves of the desert with what they could carry. In the \
             Cave of Letters lay the archive of a woman named Babatha: her marriage \
             contract, her deeds, the keys of her house.",
        ),
        Pose(Some((Dilemma::Refugees, Betar))),
        Answer(0),
        Order(
            Herodium,
            Order::March {
                to: Betar,
                count: 5,
            },
        ),
        End,
        // Month 12
        Say(
            "Under the ground",
            "In the hiding places the air grew foul. Many perished by famine and disease \
             and fire, Dio says; the hunger did more than the sword.",
        ),
        Pose(Some((Dilemma::StaleAir, Betar))),
        Answer(1),
        End,
        // Month 13
        Say(
            "I and the legions are well",
            "Many Romans died too. Writing to the Senate, says Dio, Hadrian left out the \
             opening emperors used: 'If you and your children are in health, it is well; I \
             and the legions are in health.'",
        ),
        Pose(None),
        End,
        // Month 14
        Say(
            "Valley by valley",
            "Severus closes in, place by place. What is left of the bands draws back toward \
             Betar, a walled town on a hill southwest of Jerusalem, above the valley of \
             Sorek.",
        ),
        Pose(None),
        End,
        // Month 15
        Say(
            "Betar",
            "Betar, says the Talmud, was a great city. The last of the bands gather there \
             with the Nasi.",
        ),
        Pose(None),
        End,
        // Month 16
        Say(
            "Shut in",
            "The columns close the roads around Betar. No grain comes in now.",
        ),
        Pose(None),
        End,
        // Month 17
        Say(
            "Hunger and thirst",
            "In the eighteenth year of Hadrian, writes Eusebius, the war reached its height \
             at Betar, a very strong little town not far from Jerusalem; the siege lasted \
             long, and the rebels were driven to destruction by famine and thirst.",
        ),
        Pose(None),
        End,
        // Month 18
        Say("The last month", "Betar holds, for now."),
        Pose(None),
        End,
        Say(
            "Aftermath",
            "Betar fell, by tradition on the ninth of Av, 135, the day both Temples had \
             fallen. Shimon ben Kosiba died there. Rabbi Akiva was put to death by the \
             Romans. Dio counts 580,000 killed in battle, and more by hunger and fire, and \
             Judea almost a desert. Jews were barred from Jerusalem, Aelia Capitolina now; \
             and the province of Judaea was renamed Syria Palaestina. This is where the \
             film ends: Enter plays the war yourself.",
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
    }
}
