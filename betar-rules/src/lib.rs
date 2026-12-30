//! The rules of the Bar Kokhba revolt prototype, free of any rendering.
//!
//! One turn is a month: the rebels give a few orders, then the Roman columns
//! march toward whatever they can see. All changes go through [`apply_effect`].

mod dice;
pub mod dilemma;
mod effect;
pub mod history;
mod map;
pub mod reckoning;
pub mod rome;
mod state;
#[cfg(test)]
mod tests;

pub use dice::{Dice, Roll};
pub use effect::{
    Effect, Order, RuleError, apply_effect, find_chance, news, posture_idle, posture_preview,
    preview, reinforcements,
};
pub use map::{ROADS, RegionId, TRACKS};
pub use rome::{Intent, Why};
pub mod scenario;
pub use state::*;
