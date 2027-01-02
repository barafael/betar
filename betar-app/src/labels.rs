//! The labels over the world, in Bevy's own interface: names over the
//! places, strengths over the columns. Each label is spawned once and kept in
//! step with the game.

use crate::camera::View;
use crate::hud::{Fonts, Taken};
use crate::session::{Screen, Session};
use crate::terrain::{BUILD, region_pos};
use crate::ui;
use crate::units::ColumnView;
use betar_rules::{Kind, RegionId, Why};
use bevy::picking::hover::Hovered;
use bevy::{ecs::system::SystemParam, prelude::*};

pub struct LabelsPlugin;

impl Plugin for LabelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_places)
            .add_systems(Update, (spawn_columns, write).chain())
            // Once the camera and the columns have moved this frame, and before
            // layout: placed any earlier, labels trail the world by a frame and
            // swim as it moves.
            .add_systems(
                PostUpdate,
                place
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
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
                BackgroundColor(ui::PAPER),
                BorderColor::all(ui::PAPER),
                crate::hud::Grain,
                crate::hud::Pointy,
            ))
            .with_children(|p| {
                p.spawn((
                    Head,
                    Text::new(r.bilingual()),
                    fonts.text(true, 18.0),
                    TextLayout::justify(Justify::Center),
                ));
                p.spawn((
                    Line,
                    Text::default(),
                    fonts.text(false, 14.0),
                    TextColor(ui::INK),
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
                BackgroundColor(ui::ROMAN),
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
                    TextColor(ui::PAPER),
                ));
                p.spawn((
                    Reason,
                    Text::default(),
                    fonts.text(false, 13.0),
                    TextColor(ui::PAPER),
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

/// The labels themselves: of places, of columns, and the columns they name.
#[derive(SystemParam)]
struct Labels<'w, 's> {
    places: Query<
        'w,
        's,
        (
            &'static PlaceLabel,
            &'static Children,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
            &'static mut Node,
            &'static Hovered,
        ),
    >,
    columns: Query<'w, 's, (&'static ColumnLabel, &'static Children, &'static Hovered)>,
    views: Query<'w, 's, &'static ColumnView>,
}

/// The texts within the labels.
#[derive(SystemParam)]
struct Texts<'w, 's> {
    heads: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut TextColor,
            Option<&'static Children>,
        ),
        With<Head>,
    >,
    lines: Query<'w, 's, &'static mut Text, (With<Line>, Without<Head>)>,
    spans: Query<'w, 's, &'static mut TextSpan>,
    whys: Query<'w, 's, (&'static mut Text, &'static mut Node), OnlyReasons>,
}

/// The reasons under column labels, apart from every other text and label.
type OnlyReasons = (
    With<Reason>,
    Without<Head>,
    Without<Line>,
    Without<PlaceLabel>,
);

/// Keeps what the labels say in step with the game.
fn write(session: Res<Session>, screen: Res<Screen>, labels: Labels, texts: Texts) {
    let Labels {
        mut places,
        columns,
        views,
    } = labels;
    let Texts {
        mut heads,
        mut lines,
        mut spans,
        mut whys,
    } = texts;
    let s = session.state();
    for (label, children, mut fill, mut border, mut node, hovered) in &mut places {
        let reg = s.region(label.0);
        let (_, c) = ui::holder_look(reg.holder());
        let selected = screen.selected == Some(label.0);
        // Under the pointer the label brightens: it can be clicked.
        let paper = if hovered.get() {
            ui::PAPER.mix(&Color::WHITE, 0.45)
        } else {
            ui::PAPER.with_alpha(if selected { 1.0 } else { 0.88 })
        };
        fill.set_if_neq(BackgroundColor(paper));
        border.set_if_neq(BorderColor::all(c));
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
                tc.set_if_neq(TextColor(c));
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
    // Device pixels per interface pixel: labels land on whole device pixels.
    let device = k * window.scale_factor();
    let screen = Rect::from_corners(Vec2::ZERO, Vec2::new(window.width(), window.height()) / k)
        .inflate(-4.0);
    let spot = |p: Vec3| Some(camera.world_to_viewport(tf, p).ok()? / k);
    let meets = |a: &Rect, b: &Rect| !a.intersect(*b).is_empty();
    let fit = |placed: &mut Vec<Rect>, mut pos: Vec2, size: Vec2| {
        if !screen.contains(pos) {
            return None;
        }
        let at = |pos: Vec2| {
            Rect::from_corners(
                pos - Vec2::new(size.x / 2.0, size.y),
                pos + Vec2::new(size.x / 2.0, 0.0),
            )
            .inflate(1.0)
        };
        let half = size.x / 2.0 + 1.0;
        pos.x = pos.x.clamp(
            screen.min.x + half,
            (screen.max.x - half).max(screen.min.x + half),
        );
        pos.y = pos.y.max(screen.min.y + size.y + 1.0);
        for _ in 0..8 {
            match placed.iter().find(|r| meets(r, &at(pos))) {
                Some(r) => pos.y = r.min.y - 1.5,
                None => break,
            }
        }
        let rect = at(pos);
        if placed.iter().any(|r| meets(r, &rect)) || !taken.clear(rect) {
            return None;
        }
        placed.push(rect);
        Some(rect.min + Vec2::ONE)
    };
    // Touched only when they change, so that a still label is not laid out
    // again.
    let show = |node: &mut Mut<Node>, vis: &mut Mut<Visibility>, corner: Option<Vec2>| {
        let want = if corner.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        vis.set_if_neq(want);
        if let Some(c) = corner {
            let c = (c * device).round() / device;
            let (left, top) = (Val::Px(c.x), Val::Px(c.y));
            if node.left != left || node.top != top {
                node.left = left;
                node.top = top;
            }
        }
    };
    // Unrounded: the rounded size depends on where the label lies, which
    // depends on its size, and the two would chase each other a pixel.
    let size = |n: &ComputedNode| n.unrounded_size * n.inverse_scale_factor;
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
