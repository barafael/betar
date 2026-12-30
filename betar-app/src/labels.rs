//! The labels over the world, in Bevy's own interface: names over the
//! places, strengths over the columns. Each label is spawned once and kept in
//! step with the game.

use crate::camera::View;
use crate::session::{Screen, Session};
use crate::terrain::{BUILD, region_pos};
use crate::ui::{self, Taken};
use crate::units::ColumnView;
use betar_rules::{Kind, RegionId, Why};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_egui::egui;

pub struct LabelsPlugin;

impl Plugin for LabelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (fonts, spawn_places).chain())
            .add_systems(Update, (spawn_columns, write, place).chain());
    }
}

/// Old Standard, as the rest of the interface uses it.
#[derive(Resource)]
struct Fonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

impl Fonts {
    fn text(&self, bold: bool, size: f32) -> TextFont {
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

fn color(c: egui::Color32) -> Color {
    Color::srgba_u8(c.r(), c.g(), c.b(), c.a())
}

/// The label over a place.
#[derive(Component)]
struct PlaceLabel(RegionId);

/// The label over a column, and the column's view it hangs over.
#[derive(Component)]
struct ColumnLabel(Entity);

/// The first line of a label, and the second.
#[derive(Component)]
struct Head;
#[derive(Component)]
struct Line;
/// What a column will do next, and why: shown while the pointer is over it.
#[derive(Component)]
struct Reason;

/// A label hangs from a point in the world, out of the layout, hidden until
/// it is first placed.
fn hanging(z: i32) -> impl Bundle {
    (ZIndex(z), Visibility::Hidden)
}

fn spawn_places(mut commands: Commands, fonts: Res<Fonts>) {
    for r in RegionId::ALL {
        commands
            .spawn((
                PlaceLabel(r),
                hanging(1),
                Node {
                    position_type: PositionType::Absolute,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(color(ui::PAPER)),
                BorderColor::all(color(ui::PAPER)),
            ))
            .with_children(|p| {
                p.spawn((
                    Head,
                    Text::new(r.name()),
                    fonts.text(true, 18.0),
                    TextLayout::justify(Justify::Center),
                ));
                p.spawn((
                    Line,
                    Text::default(),
                    fonts.text(false, 14.0),
                    TextColor(color(ui::INK)),
                    TextLayout::justify(Justify::Center),
                    // The width is bounded here, on the text, so that the box
                    // grows to the lines it wraps into.
                    Node {
                        max_width: Val::Px(130.0),
                        ..default()
                    },
                ));
            })
            .observe(move |_: On<PointerClick>, mut screen: ResMut<Screen>| {
                screen.selected = Some(r);
            });
    }
}

/// A label for every column that has none, and none for one that is gone.
fn spawn_columns(
    mut commands: Commands,
    fonts: Res<Fonts>,
    views: Query<Entity, With<ColumnView>>,
    labels: Query<(Entity, &ColumnLabel)>,
) {
    for (label, of) in &labels {
        if views.get(of.0).is_err() {
            commands.entity(label).despawn();
        }
    }
    for view in &views {
        if labels.iter().any(|(_, of)| of.0 == view) {
            continue;
        }
        commands
            .spawn((
                ColumnLabel(view),
                hanging(0),
                Hovered::default(),
                Node {
                    position_type: PositionType::Absolute,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(7.0), Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(color(ui::ROMAN)),
            ))
            .with_children(|p| {
                p.spawn((
                    Head,
                    Text::default(),
                    fonts.text(true, 16.0),
                    TextColor(Color::WHITE),
                ))
                .with_child((
                    TextSpan::default(),
                    fonts.text(false, 13.0),
                    TextColor(color(ui::PAPER)),
                ));
                p.spawn((
                    Reason,
                    Text::default(),
                    fonts.text(false, 13.0),
                    TextColor(color(ui::PAPER)),
                    TextLayout::justify(Justify::Center),
                    Node {
                        display: Display::None,
                        max_width: Val::Px(220.0),
                        ..default()
                    },
                ));
            });
    }
}

/// Sets a text only when it differs, so that an unchanged label is not laid
/// out again.
fn put(text: &mut Mut<impl std::ops::DerefMut<Target = String>>, to: String) {
    if ***text != to {
        ***text = to;
    }
}

/// Keeps what the labels say in step with the game.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn write(
    session: Res<Session>,
    screen: Res<Screen>,
    mut places: Query<(
        &PlaceLabel,
        &Children,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
    columns: Query<(&ColumnLabel, &Children, &Hovered)>,
    views: Query<&ColumnView>,
    mut heads: Query<(&mut Text, &mut TextColor, Option<&Children>), With<Head>>,
    mut lines: Query<&mut Text, (With<Line>, Without<Head>)>,
    mut spans: Query<&mut TextSpan>,
    mut whys: Query<
        (&mut Text, &mut Node),
        (
            With<Reason>,
            Without<Head>,
            Without<Line>,
            Without<PlaceLabel>,
        ),
    >,
) {
    let s = session.state();
    for (label, children, mut fill, mut border, mut node) in &mut places {
        let reg = s.region(label.0);
        let (_, c) = ui::holder_look(reg.holder());
        let selected = screen.selected == Some(label.0);
        fill.set_if_neq(BackgroundColor(color(ui::PAPER).with_alpha(if selected {
            1.0
        } else {
            0.88
        })));
        border.set_if_neq(BorderColor::all(color(c)));
        let width = Val::Px(if selected { 3.0 } else { 1.5 });
        if node.border.top != width {
            node.border = UiRect::all(width);
        }
        let mut bits = vec![];
        if reg.fighters > 0 {
            let (how, doing) = (ui::seen(reg), reg.posture.doing());
            bits.push(format!("{} {how}, {doing}", reg.fighters));
        }
        if reg.garrison > 0 {
            bits.push(format!("garrison {}", reg.garrison));
        }
        if reg.wrath > 0 {
            bits.push(format!("wrath {}", reg.wrath));
        }
        for &child in children {
            if let Ok((_, mut tc, _)) = heads.get_mut(child) {
                tc.set_if_neq(TextColor(color(c)));
            }
            if let Ok(mut line) = lines.get_mut(child) {
                put(&mut line, bits.join(", "));
            }
        }
    }
    let intents = session.forecast();
    for (label, children, hovered) in &columns {
        let Some(c) = views.get(label.0).ok().and_then(|v| s.column(v.id)) else {
            continue;
        };
        let what = match c.kind {
            Kind::Train => format!("{} train", c.strength),
            Kind::Legion => c.strength.to_string(),
        };
        let plan = intents.iter().find(|i| i.column == c.id);
        let next = plan.map_or(String::new(), |plan| match plan.to {
            Some(to) => format!("  to {}", to.name()),
            None if plan.why == Why::Rest => "  rests".into(),
            None if plan.why == Why::Haul => "  waits".into(),
            None => "  searches".into(),
        });
        let why = plan.map_or(String::new(), |p| format!("Next: {}", p.why.told()));
        for &child in children {
            if let Ok((mut head, _, spans_of)) = heads.get_mut(child) {
                put(&mut head, what.clone());
                for &span in spans_of.into_iter().flatten() {
                    if let Ok(mut span) = spans.get_mut(span) {
                        put(&mut span, next.clone());
                    }
                }
            }
            if let Ok((mut text, mut node)) = whys.get_mut(child) {
                let shown = if hovered.0 && !why.is_empty() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != shown {
                    node.display = shown;
                }
                put(&mut text, why.clone());
            }
        }
    }
}

/// High enough to clear the place's buildings.
fn label_height(r: RegionId) -> f32 {
    match r {
        RegionId::Herodium => 4.3,
        RegionId::Betar => 3.7,
        _ => 2.9,
    }
}

/// Hangs each label under its point in the world, or higher up, clear of the
/// labels of its kind placed before it; one that would lie under a panel, or
/// whose point is off screen, is hidden. Columns may pass under the names of
/// places. Sizes are last frame's layout, in the interface's own pixels.
#[allow(clippy::type_complexity)]
fn place(
    cam: Single<(&Camera, &GlobalTransform), With<View>>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    scale: Res<UiScale>,
    taken: Res<Taken>,
    at: Query<&GlobalTransform, With<ColumnView>>,
    mut places: Query<
        (&PlaceLabel, &ComputedNode, &mut Node, &mut Visibility),
        Without<ColumnLabel>,
    >,
    mut columns: Query<(&ColumnLabel, &ComputedNode, &mut Node, &mut Visibility)>,
) {
    let (camera, tf) = *cam;
    let k = scale.0.max(0.01);
    let screen = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(window.width(), window.height()) / k,
    )
    .shrink(4.0);
    let spot = |p: Vec3| {
        let q = camera.world_to_viewport(tf, p).ok()?;
        Some(egui::pos2(q.x, q.y) / k)
    };
    let fit = |placed: &mut Vec<egui::Rect>, mut pos: egui::Pos2, size: egui::Vec2| {
        if !screen.contains(pos) {
            return None;
        }
        let at = |pos: egui::Pos2| {
            egui::Rect::from_min_size(pos - egui::vec2(size.x / 2.0, size.y), size).expand(1.0)
        };
        let half = size.x / 2.0 + 1.0;
        pos.x = pos.x.clamp(
            screen.left() + half,
            (screen.right() - half).max(screen.left() + half),
        );
        pos.y = pos.y.max(screen.top() + size.y + 1.0);
        for _ in 0..8 {
            match placed.iter().find(|r| r.intersects(at(pos))) {
                Some(r) => pos.y = r.top() - 1.5,
                None => break,
            }
        }
        let rect = at(pos);
        if placed.iter().any(|r| r.intersects(rect)) || !taken.clear_now(rect) {
            return None;
        }
        placed.push(rect);
        Some(rect.min + egui::vec2(1.0, 1.0))
    };
    // Touched only when they change, so that a still label is not laid out
    // again.
    let show = |node: &mut Mut<Node>, vis: &mut Mut<Visibility>, corner: Option<egui::Pos2>| {
        let want = if corner.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        vis.set_if_neq(want);
        if let Some(c) = corner {
            let (left, top) = (Val::Px(c.x.round()), Val::Px(c.y.round()));
            if node.left != left || node.top != top {
                node.left = left;
                node.top = top;
            }
        }
    };
    let size = |n: &ComputedNode| {
        let s = n.size * n.inverse_scale_factor;
        egui::vec2(s.x, s.y)
    };
    let mut placed = vec![];
    let mut order: Vec<_> = places.iter_mut().collect();
    order.sort_by_key(|(l, ..)| l.0.idx());
    for (label, computed, mut node, mut vis) in order {
        let r = label.0;
        let corner = spot(region_pos(r) + Vec3::Y * label_height(r) * BUILD)
            .and_then(|p| fit(&mut placed, p, size(computed)));
        show(&mut node, &mut vis, corner);
    }
    let mut placed = vec![];
    for (label, computed, mut node, mut vis) in &mut columns {
        let corner = at
            .get(label.0)
            .ok()
            .and_then(|t| spot(t.translation() + Vec3::Y * 1.15))
            .and_then(|p| fit(&mut placed, p, size(computed)));
        show(&mut node, &mut vis, corner);
    }
}
