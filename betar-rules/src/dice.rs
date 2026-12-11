use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

/// A percentile roll, 0..=99.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Roll(u8);

impl Roll {
    /// A roll of `percent`, at most 99.
    pub const fn new(percent: u8) -> Self {
        Roll(if percent > 99 { 99 } else { percent })
    }

    pub fn percent(self) -> i32 {
        i32::from(self.0.min(99))
    }

    /// Pick from an inclusive range.
    pub fn within(self, (lo, hi): (i32, i32)) -> i32 {
        lo + self.percent() * (hi - lo + 1) / 100
    }

    /// `x` times a factor between `lo` and `hi`, rounded.
    pub fn scale(self, x: f32, lo: f32, hi: f32) -> i32 {
        (x * (lo + (hi - lo) * self.percent() as f32 / 99.0)).round() as i32
    }
}

impl Roll {
    /// A roll drawn from a hash.
    pub(crate) fn from_hash(h: u64) -> Self {
        Roll((((h >> 32) * 100) >> 32) as u8)
    }
}

/// The local source of dice. Never consulted when applying effects.
#[derive(Clone, Debug)]
pub struct Dice(ChaCha8Rng);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(ChaCha8Rng::seed_from_u64(seed))
    }

    pub fn roll(&mut self) -> Roll {
        Roll(((u64::from(self.0.next_u32()) * 100) >> 32) as u8)
    }

    pub fn rolls<const K: usize>(&mut self) -> [Roll; K] {
        std::array::from_fn(|_| self.roll())
    }
}
