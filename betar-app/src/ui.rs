//! What the interface shares: its colors, how a place is held and seen, and
//! how far it zooms out to fit the screen. The panels are in `bar`, `labels`,
//! `dialogs` and `panels`, the means to draw them in `hud`.

use crate::session::{Screen, Session};
use betar_rules::{Holder, Region};
use bevy::prelude::*;

pub const INK: Color = Color::srgb_u8(0x3a, 0x28, 0x1a);
pub const FADED: Color = Color::srgb_u8(0x7d, 0x66, 0x4c);
pub const PAPER: Color = Color::srgb_u8(0xe9, 0xdf, 0xc8);
pub const ROMAN: Color = Color::srgb_u8(0x96, 0x26, 0x1c);
pub const JUDEAN: Color = Color::srgb_u8(0x2a, 0x45, 0x78);
pub const EDGE: Color = Color::srgb_u8(0xb0, 0x92, 0x62);

pub fn holder_look(holder: Holder) -> (&'static str, Color) {
    match holder {
        Holder::Rebels => ("Free", JUDEAN),
        Holder::Romans => ("Roman", ROMAN),
        Holder::Nobody => ("No one's", FADED),
    }
}

pub fn seen(reg: &Region) -> &'static str {
    if reg.hidden() { "hidden" } else { "seen" }
}

/// Ends the month, or brings its dilemma back up if it is still open.
pub fn end_month(session: &mut Session, screen: &mut Screen) {
    if !session.end_month() {
        screen.dilemma_aside = false;
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, fit);
    }
}

/// The screen the interface is laid out for, in logical pixels.
const LAID_OUT: Vec2 = Vec2::new(1600.0, 900.0);

/// On a smaller screen, or one scaled up (a browser on a high-density display
/// gives far fewer logical pixels), the interface zooms out until it fits,
/// never in. Only the interface zooms: the window and the 3D view keep their
/// scale.
fn fit(window: Single<&Window, With<bevy::window::PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let size = Vec2::new(window.width(), window.height());
    if size.min_element() < 1.0 {
        return;
    }
    let zoom = (size / LAID_OUT).min_element().clamp(0.55, 1.0);
    if (scale.0 - zoom).abs() > 0.005 {
        scale.0 = zoom;
    }
}
