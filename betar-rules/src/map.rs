//! The map: seven regions, the roads between them, and the tracks only rebels use.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum RegionId {
    Caesarea,
    Shephelah,
    Betar,
    Jerusalem,
    Herodium,
    EinGedi,
    BethHoron,
}

use RegionId::*;

pub const ROADS: [(RegionId, RegionId); 9] = [
    (Caesarea, Shephelah),
    (Caesarea, BethHoron),
    (BethHoron, Jerusalem),
    (Shephelah, Betar),
    (Jerusalem, Betar),
    (Jerusalem, Herodium),
    (Betar, Herodium),
    (Herodium, EinGedi),
    (Shephelah, Herodium),
];

/// Hill tracks: rebels can march along them, columns cannot follow.
pub const TRACKS: [(RegionId, RegionId); 1] = [(Betar, BethHoron)];

/// Which of the `ROADS` joins `a` and `b`, if one does.
pub fn road(a: RegionId, b: RegionId) -> Option<usize> {
    ROADS
        .iter()
        .position(|&(x, y)| (x, y) == (a, b) || (y, x) == (a, b))
}

/// The other ends of the links that touch `r`.
fn ends(links: &[(RegionId, RegionId)], r: RegionId) -> impl Iterator<Item = RegionId> + '_ {
    links.iter().filter_map(move |&(a, b)| {
        if a == r {
            Some(b)
        } else if b == r {
            Some(a)
        } else {
            None
        }
    })
}

impl RegionId {
    pub const COUNT: usize = 7;
    pub const ALL: [Self; Self::COUNT] = [
        Caesarea, Shephelah, Betar, Jerusalem, Herodium, EinGedi, BethHoron,
    ];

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
            BethHoron => "Beth Horon",
        }
    }

    pub fn hebrew(self) -> &'static str {
        match self {
            Caesarea => "קיסריה",
            Shephelah => "השפלה",
            Betar => "ביתר",
            Jerusalem => "ירושלים",
            Herodium => "הרודיון",
            EinGedi => "עין גדי",
            BethHoron => "בית חורון",
        }
    }

    /// Hebrew name with the romanized name in parentheses, isolated so mixed
    /// RTL/LTR text keeps the parentheses in order.
    pub fn bilingual(self) -> String {
        format!(
            "\u{200E}\u{2067}{}\u{2069} ({})",
            self.hebrew(),
            self.name()
        )
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Caesarea => "Herod's port and seat of the Roman governor. Reinforcements land here.",
            Shephelah => "Chalk foothills riddled with hiding tunnels. Judea's richest farmland.",
            Betar => "Walled hilltop southwest of Jerusalem. Bar Kokhba's headquarters.",
            Jerusalem => "Ruined since 70 CE; now the camp of Legio X Fretensis.",
            Herodium => "Herod's hilltop palace-fortress, used by the rebels as a command post.",
            EinGedi => "Dead Sea oasis of dates and royal balsam, held as a rebel port.",
            BethHoron => "Steep pass to Jerusalem. Judeans ambushed Legio XII here in 66 CE.",
        }
    }

    /// Grain a free region brings in each month.
    pub fn fertility(self) -> i32 {
        match self {
            Caesarea | Shephelah => 3,
            Betar | EinGedi => 2,
            Jerusalem | Herodium | BethHoron => 1,
        }
    }

    /// Legitimacy a free region brings in each month.
    pub fn prestige(self) -> i32 {
        if self == Jerusalem { 2 } else { 1 }
    }

    /// The places one road away: where columns go, and where an ambush reaches.
    pub fn neighbors(self) -> impl Iterator<Item = RegionId> {
        ends(&ROADS, self)
    }

    pub fn borders(self, other: RegionId) -> bool {
        self.neighbors().any(|n| n == other)
    }

    /// Here, or one road away.
    pub fn near(self, other: RegionId) -> bool {
        self == other || self.borders(other)
    }

    /// The places rebels can march to: by road, or by hill track.
    pub fn paths(self) -> impl Iterator<Item = RegionId> {
        self.neighbors().chain(ends(&TRACKS, self))
    }

    pub fn reaches(self, other: RegionId) -> bool {
        self.paths().any(|n| n == other)
    }

    /// A defile, where bands dug into the heights strike twice as hard.
    pub fn is_pass(self) -> bool {
        self == BethHoron
    }

    /// Grain that can be seized here at once.
    pub fn requisition(self) -> i32 {
        self.fertility() + 2
    }

    /// Road steps to another region.
    pub fn distance(self, to: RegionId) -> i32 {
        DISTANCE[self.idx()][to.idx()]
    }
}

/// Road steps between every two regions, worked out once.
const DISTANCE: [[i32; RegionId::COUNT]; RegionId::COUNT] = {
    const FAR: i32 = i32::MAX / 2;
    let mut d = [[FAR; RegionId::COUNT]; RegionId::COUNT];
    let mut i = 0;
    while i < RegionId::COUNT {
        d[i][i] = 0;
        i += 1;
    }
    let mut k = 0;
    while k < ROADS.len() {
        let (a, b) = (ROADS[k].0 as usize, ROADS[k].1 as usize);
        d[a][b] = 1;
        d[b][a] = 1;
        k += 1;
    }
    // Floyd-Warshall.
    let mut via = 0;
    while via < RegionId::COUNT {
        let mut a = 0;
        while a < RegionId::COUNT {
            let mut b = 0;
            while b < RegionId::COUNT {
                if d[a][via] + d[via][b] < d[a][b] {
                    d[a][b] = d[a][via] + d[via][b];
                }
                b += 1;
            }
            a += 1;
        }
        via += 1;
    }
    d
};
