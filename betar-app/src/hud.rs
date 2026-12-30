//! What Bevy's own interface needs that it does not bring: the fonts, hover
//! tips, buttons that light up under the pointer, areas that scroll under the
//! wheel, and a record of where the panels lie, so that the labels over the
//! world keep clear of them.

use crate::ui::{EDGE, INK, PAPER};
use bevy::input::mouse::MouseScrollUnit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Taken>()
            .add_systems(PreStartup, fonts)
            .add_systems(Startup, spawn_tip)
            .add_systems(Update, (light, tip, thumbs, cycle_font))
            // Before anything is placed against them: last frame's layout.
            .add_systems(PreUpdate, claim)
            .add_observer(wheel);
    }
}

struct Face {
    name: &'static str,
    regular: Handle<Font>,
    bold: Handle<Font>,
}

/// The loaded Hebrew + Latin font families; press F to cycle between them.
#[derive(Resource)]
pub struct Fonts {
    faces: [Face; 4],
    current: usize,
}

impl Fonts {
    pub fn name(&self) -> &'static str {
        self.faces[self.current].name
    }

    pub fn text(&self, bold: bool, size: f32) -> TextFont {
        let face = &self.faces[self.current];
        TextFont {
            font: if bold { &face.bold } else { &face.regular }.into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

fn fonts(mut commands: Commands, mut assets: ResMut<Assets<Font>>) {
    let mut add = |data: &[u8]| assets.add(Font::from_bytes(data.to_vec()));
    let faces = [
        Face {
            name: "Frank Ruhl Libre",
            regular: add(include_bytes!(
                "../../assets/fonts/FrankRuhlLibre-Regular.ttf"
            )),
            bold: add(include_bytes!("../../assets/fonts/FrankRuhlLibre-Bold.ttf")),
        },
        Face {
            name: "Cardo",
            regular: add(include_bytes!("../../assets/fonts/Cardo-Regular.ttf")),
            bold: add(include_bytes!("../../assets/fonts/Cardo-Bold.ttf")),
        },
        Face {
            name: "David Libre",
            regular: add(include_bytes!("../../assets/fonts/DavidLibre-Regular.ttf")),
            bold: add(include_bytes!("../../assets/fonts/DavidLibre-Bold.ttf")),
        },
        Face {
            name: "Bona Nova",
            regular: add(include_bytes!("../../assets/fonts/BonaNova-Regular.ttf")),
            bold: add(include_bytes!("../../assets/fonts/BonaNova-Bold.ttf")),
        },
    ];
    info!("Font: {}", faces[0].name);
    commands.insert_resource(Fonts { faces, current: 0 });
}

/// Press F to cycle through the four font families live.
fn cycle_font(
    keys: Res<ButtonInput<KeyCode>>,
    mut fonts: ResMut<Fonts>,
    mut texts: Query<&mut TextFont>,
) {
    if !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    let prev = fonts.current;
    fonts.current = (fonts.current + 1) % fonts.faces.len();
    let old_bold: FontSource = (&fonts.faces[prev].bold).into();
    let old_reg: FontSource = (&fonts.faces[prev].regular).into();
    let new_bold: FontSource = (&fonts.faces[fonts.current].bold).into();
    let new_reg: FontSource = (&fonts.faces[fonts.current].regular).into();
    for mut tf in &mut texts {
        if tf.font == old_bold {
            tf.font = new_bold.clone();
        } else if tf.font == old_reg {
            tf.font = new_reg.clone();
        }
    }
    info!("Font: {}", fonts.name());
}

/// The fill of a button, idle and under the pointer.
pub const BUTTON: Color = Color::srgb_u8(0xdb, 0xcd, 0xab);
pub const BUTTON_LIT: Color = Color::srgb_u8(0xe9, 0xd8, 0xa8);

/// A fill that lightens while the pointer is over it.
#[derive(Component, Clone, Copy)]
#[require(Hovered)]
pub struct Lit {
    pub idle: Color,
    pub hover: Color,
}

impl Lit {
    /// A strong color, lightened a little under the pointer.
    pub fn strong(idle: Color) -> Self {
        Self {
            idle,
            hover: idle.mix(&Color::WHITE, 0.14),
        }
    }

    /// The plain paper button.
    pub fn plain() -> Self {
        Self {
            idle: BUTTON,
            hover: BUTTON_LIT,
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
        BorderColor::all(EDGE),
        lit,
    )
}

/// The paper the panels are drawn on.
pub fn paper(padding: UiRect) -> impl Bundle {
    paper_with(padding, |_| {})
}

/// The paper the panels are drawn on, its box shaped further by `shape`.
pub fn paper_with(padding: UiRect, shape: impl FnOnce(&mut Node)) -> impl Bundle {
    let mut node = Node {
        padding,
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(1.5)),
        border_radius: BorderRadius::all(Val::Px(6.0)),
        ..default()
    };
    shape(&mut node);
    (
        node,
        BackgroundColor(PAPER.with_alpha(0.96)),
        BorderColor::all(EDGE),
    )
}

/// A thin line across a panel.
pub fn rule() -> impl Bundle {
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            margin: UiRect::vertical(Val::Px(4.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(EDGE.with_alpha(0.6)),
    )
}

/// Filled and empty pips, of `max`, `n` of them filled.
pub fn pips(p: &mut ChildSpawnerCommands, n: i32, max: i32, color: Color) {
    p.spawn(Node {
        column_gap: Val::Px(4.0),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|g| {
        for i in 0..max {
            let full = i < n;
            g.spawn((
                Node {
                    width: Val::Px(9.0),
                    height: Val::Px(9.0),
                    border: UiRect::all(Val::Px(if full { 0.0 } else { 1.0 })),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(if full { color } else { Color::NONE }),
                BorderColor::all(EDGE),
            ));
        }
    });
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
            BackgroundColor(PAPER),
            BorderColor::all(EDGE),
            GlobalZIndex(100),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_child((
            Text::default(),
            fonts.text(false, 15.0),
            TextColor(INK),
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

/// An area that scrolls under the wheel.
#[derive(Component)]
pub struct Scrolls;

/// The thumb beside a scrolling area, showing where in it one is.
#[derive(Component)]
struct Thumb(Entity);

/// A scrolling area, at most `max` high, its lines `gap` apart, with its
/// thumb; `inner` goes on the area that holds the content. Returns the area.
pub fn scroller(p: &mut ChildSpawnerCommands, max: Val, gap: f32, inner: impl Bundle) -> Entity {
    let mut area = Entity::PLACEHOLDER;
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        flex_shrink: 1.0,
        min_height: Val::Px(0.0),
        max_height: max,
        width: Val::Percent(100.0),
        ..default()
    })
    .with_children(|o| {
        area = o
            .spawn((
                Scrolls,
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 1.0,
                    min_height: Val::Px(0.0),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::right(Val::Px(8.0)),
                    row_gap: Val::Px(gap),
                    ..default()
                },
                ScrollPosition::default(),
                inner,
            ))
            .id();
        o.spawn((
            Thumb(area),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(0.0),
                width: Val::Px(3.0),
                border_radius: BorderRadius::all(Val::Px(1.5)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(EDGE),
            Pickable::IGNORE,
        ));
    });
    area
}

/// The wheel scrolls the area under the pointer, not the map.
fn wheel(
    mut scroll: On<PointerScroll>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<Scrolls>>,
) {
    let Ok((mut at, node)) = areas.get_mut(scroll.entity) else {
        return;
    };
    let by = match scroll.unit {
        MouseScrollUnit::Line => scroll.y * 30.0,
        MouseScrollUnit::Pixel => scroll.y,
    };
    let k = node.inverse_scale_factor;
    // From where layout clamped it last, not from a position past the end.
    let now = node.scroll_position.y * k;
    let most = ((node.content_size.y - node.size.y) * k).max(0.0);
    at.y = (now - by).clamp(0.0, most);
    scroll.propagate(false);
}

/// Sizes and places each thumb by how much of its area shows, and where.
fn thumbs(mut thumbs: Query<(&Thumb, &mut Node)>, areas: Query<&ComputedNode, With<Scrolls>>) {
    for (thumb, mut node) in &mut thumbs {
        let Ok(area) = areas.get(thumb.0) else {
            continue;
        };
        let k = area.inverse_scale_factor;
        let (seen, all) = (area.size.y * k, area.content_size.y * k);
        let (display, top, height) = if all > seen + 1.0 && seen > 0.0 {
            let height = (seen * seen / all).max(16.0);
            let top = area.scroll_position.y * k / (all - seen) * (seen - height);
            (Display::Flex, Val::Px(top.round()), Val::Px(height.round()))
        } else {
            (Display::None, Val::Auto, Val::Auto)
        };
        if node.display != display || node.top != top || node.height != height {
            node.display = display;
            node.top = top;
            node.height = height;
        }
    }
}

/// A panel, by name, so that the labels over the world keep clear of it.
#[derive(Component)]
pub struct Panel(pub &'static str);

/// Where the panels lie on screen, in the interface's pixels, as last laid
/// out.
#[derive(Resource, Default)]
pub struct Taken(Vec<(&'static str, Rect)>);

impl Taken {
    /// Whether a rect is clear of every panel.
    pub fn clear(&self, rect: Rect) -> bool {
        self.0.iter().all(|(_, r)| r.intersect(rect).is_empty())
    }
}

fn claim(
    mut taken: ResMut<Taken>,
    panels: Query<(
        &Panel,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
) {
    taken.0.clear();
    for (panel, node, at, vis) in &panels {
        if !vis.get() || node.size.min_element() <= 0.0 {
            continue;
        }
        let k = node.inverse_scale_factor;
        let rect = Rect::from_center_size(at.translation * k, node.size * k);
        taken.0.push((panel.0, rect));
    }
}
