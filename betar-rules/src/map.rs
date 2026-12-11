//! The map: six regions and the roads between them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum RegionId {
    Caesarea,
    Shephelah,
    Betar,
    Jerusalem,
    Herodium,
    EinGedi,
}

use RegionId::*;

pub const ROADS: [(RegionId, RegionId); 8] = [
    (Caesarea, Shephelah),
    (Caesarea, Jerusalem),
    (Shephelah, Betar),
    (Jerusalem, Betar),
    (Jerusalem, Herodium),
    (Betar, Herodium),
    (Herodium, EinGedi),
    (Shephelah, Herodium),
];

impl RegionId {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] = [Caesarea, Shephelah, Betar, Jerusalem, Herodium, EinGedi];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Caesarea => "Caesarea",
            Shephelah => "The Shephelah",
            Betar => "Betar",
            Jerusalem => "Jerusalem",
            Herodium => "Herodium",
            EinGedi => "Ein Gedi",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Caesarea => "Herod's harbor, seat of the governor. Roman reinforcements land here.",
            Shephelah => "Green lowlands riddled with hiding tunnels. The richest farmland.",
            Betar => "The hilltop stronghold of Bar Kokhba.",
            Jerusalem => "The ruined holy city, now the camp of Legio X Fretensis.",
            Herodium => "Herod's palace-fortress inside an artificial mountain.",
            EinGedi => "Palm oasis on the Dead Sea, famous for its dates and balsam.",
        }
    }

    /// Grain a free region brings in each month.
    pub fn fertility(self) -> i32 {
        match self {
            Caesarea | Shephelah => 3,
            Betar | EinGedi => 2,
            Jerusalem | Herodium => 1,
        }
    }

    /// Legitimacy a free region brings in each month.
    pub fn prestige(self) -> i32 {
        if self == Jerusalem { 2 } else { 1 }
    }

    pub fn neighbors(self) -> impl Iterator<Item = RegionId> {
        ROADS.iter().filter_map(move |&(a, b)| {
            if a == self {
                Some(b)
            } else if b == self {
                Some(a)
            } else {
                None
            }
        })
    }

    pub fn borders(self, other: RegionId) -> bool {
        self.neighbors().any(|n| n == other)
    }

    /// Grain that can be seized here at once.
    pub fn requisition(self) -> i32 {
        self.fertility() + 2
    }

    /// Road steps to another region.
    pub fn distance(self, to: RegionId) -> i32 {
        let mut reached = vec![self];
        let mut d = 0;
        while !reached.contains(&to) {
            d += 1;
            let next: Vec<_> = reached.iter().flat_map(|r| r.neighbors()).collect();
            reached.extend(next);
            reached.sort();
            reached.dedup();
        }
        d
    }
}
