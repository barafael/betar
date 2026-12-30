//! What Bevy's own interface needs that it does not bring: the fonts, hover
//! tips, buttons that light up under the pointer, and panels that tell egui
//! where they are, so that the two interfaces never draw over each other.

use crate::ui::{self, Taken};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_egui::egui;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, fonts)
            .add_systems(Startup, spawn_tip)
            .add_systems(Update, (light, tip));
    }
}

/// Old Standard, as the rest of the interface uses it.
#[derive(Resource)]
pub struct Fonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

impl Fonts {
    pub fn text(&self, bold: bool, size: f32) -> TextFont {
        TextFont {
            font: if bold { &self.bold } else { &self.regular }.into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

fn fonts(mut commands: Commands, mut assets: ResMut<Assets<Font>>) {
    let mut add = |data: &[u8]| assets.add(Font::from_bytes(data.to_vec()));
    commands.insert_resource(Fonts {
        regular: add(include_bytes!("../../assets/fonts/OldStandard-Regular.ttf")),
        bold: add(include_bytes!("../../assets/fonts/OldStandard-Bold.ttf")),
    });
}

/// One of the interface's colors, for Bevy.
pub fn color(c: egui::Color32) -> Color {
    Color::srgba_u8(c.r(), c.g(), c.b(), c.a())
}

/// The fill of egui's buttons, idle and under the pointer, as `ui::style` sets
/// them.
pub const BUTTON: egui::Color32 = egui::Color32::from_rgb(0xdb, 0xcd, 0xab);
pub const BUTTON_LIT: egui::Color32 = egui::Color32::from_rgb(0xe9, 0xd8, 0xa8);

/// A fill that lightens while the pointer is over it.
#[derive(Component, Clone, Copy)]
#[require(Hovered)]
pub struct Lit {
    pub idle: Color,
    pub hover: Color,
}

impl Lit {
    /// A strong color, lightened a little under the pointer.
    pub fn strong(c: egui::Color32) -> Self {
        let idle = color(c);
        Self {
            idle,
            hover: idle.mix(&Color::WHITE, 0.14),
        }
    }

    /// The look of egui's own buttons.
    pub fn plain() -> Self {
        Self {
            idle: color(BUTTON),
            hover: color(BUTTON_LIT),
        }
    }
}

fn light(mut lit: Query<(&Lit, &Hovered, &mut BackgroundColor), Changed<Hovered>>) {
    for (lit, hovered, mut fill) in &mut lit {
        fill.0 = if hovered.0 { lit.hover } else { lit.idle };
    }
}

/// A button: a box that lights up, around a line of text.
pub fn button(lit: Lit, padding: UiRect) -> impl Bundle {
    (
        Node {
            padding,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(3.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(lit.idle),
        BorderColor::all(color(ui::EDGE)),
        lit,
    )
}

/// What is said of a thing while the pointer is over it.
#[derive(Component, Clone, PartialEq)]
#[require(Hovered)]
pub struct Tip(pub String);

#[derive(Component)]
struct TipBox;

fn spawn_tip(mut commands: Commands, fonts: Res<Fonts>) {
    commands
        .spawn((
            TipBox,
            Node {
                position_type: PositionType::Absolute,
                max_width: Val::Px(320.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(color(ui::PAPER)),
            BorderColor::all(color(ui::EDGE)),
            GlobalZIndex(100),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_child((
            Text::default(),
            fonts.text(false, 15.0),
            TextColor(color(ui::INK)),
            Pickable::IGNORE,
        ));
}

/// Shows the tip of what the pointer is over, beside the pointer.
fn tip(
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    scale: Res<UiScale>,
    tips: Query<(&Tip, &Hovered, &InheritedVisibility)>,
    mut boxes: Query<(&mut Node, &mut Visibility, &Children, &ComputedNode), With<TipBox>>,
    mut texts: Query<&mut Text>,
) {
    let Ok((mut node, mut vis, children, computed)) = boxes.single_mut() else {
        return;
    };
    let hovered = tips
        .iter()
        .find(|(_, h, v)| h.0 && v.get())
        .map(|(t, ..)| t);
    let (Some(Tip(says)), Some(cursor)) = (hovered, window.cursor_position()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    for &child in children {
        if let Ok(mut text) = texts.get_mut(child)
            && text.0 != *says
        {
            text.0 = says.clone();
        }
    }
    // Below and right of the pointer, kept on screen.
    let k = scale.0.max(0.01);
    let size = computed.size * computed.inverse_scale_factor;
    let screen = Vec2::new(window.width(), window.height()) / k;
    let at = (cursor / k + Vec2::new(14.0, 20.0))
        .min(screen - size - 4.0)
        .max(Vec2::splat(4.0));
    let (left, top) = (Val::Px(at.x.round()), Val::Px(at.y.round()));
    if node.left != left || node.top != top {
        node.left = left;
        node.top = top;
    }
    vis.set_if_neq(Visibility::Inherited);
}

/// A panel of Bevy's own interface, by the name egui's panels know it by.
#[derive(Component)]
pub struct Panel(pub &'static str);

/// Tells egui where Bevy's panels lie, as last laid out. Runs at the start of
/// egui's frame, once last frame's panels have been forgotten.
pub fn claim(
    mut taken: ResMut<Taken>,
    panels: Query<(
        &Panel,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
) {
    for (panel, node, at, vis) in &panels {
        if !vis.get() || node.size.min_element() <= 0.0 {
            continue;
        }
        let k = node.inverse_scale_factor;
        let (center, size) = (at.translation * k, node.size * k);
        let rect = egui::Rect::from_center_size(
            egui::pos2(center.x, center.y),
            egui::vec2(size.x, size.y),
        );
        taken.put(panel.0, rect);
    }
}
