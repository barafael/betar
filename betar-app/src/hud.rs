//! What Bevy's own interface needs that it does not bring: the fonts, paper
//! with a grain to it, hover tips, buttons that light up under the pointer,
//! panels that arrive with a little motion, areas that scroll under the wheel
//! or by their thumb, and a record of where the panels lie, so that the labels
//! over the world keep clear of them.

use crate::ui::{EDGE, INK, PAPER};
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::MouseScrollUnit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Taken>()
            .add_systems(PreStartup, (fonts, make_paper))
            .add_systems(Startup, spawn_tip)
            .add_systems(Update, (light, tip, thumbs, grain, arrive, hand))
            .add_observer(lay_paper)
            .add_observer(settle)
            .add_observer(drag)
            // Before anything is placed against them: last frame's layout.
            .add_systems(PreUpdate, claim)
            .add_observer(wheel);
    }
}

/// David Libre (Hebrew + Latin), as the rest of the interface uses it.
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
        regular: add(include_bytes!("../../assets/fonts/DavidLibre-Regular.ttf")),
        bold: add(include_bytes!("../../assets/fonts/DavidLibre-Bold.ttf")),
    });
}

/// The paper's grain: one large sheet, drawn once, of which each panel shows
/// a window its own size, so that the grain is never stretched.
#[derive(Resource)]
struct Sheet(Handle<Image>);

const SHEET: u32 = 1024;

/// A hash of a lattice point, in 0..1.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x8da6_b343)
        .wrapping_add((y as u32).wrapping_mul(0xd816_3841))
        .wrapping_add(seed.wrapping_mul(0xcb1a_b31f));
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise at a scale, in 0..1.
fn noise(x: f32, y: f32, scale: f32, seed: u32) -> f32 {
    let (x, y) = (x / scale, y / scale);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = hash(ix, iy, seed) * (1.0 - sx) + hash(ix + 1, iy, seed) * sx;
    let bottom = hash(ix, iy + 1, seed) * (1.0 - sx) + hash(ix + 1, iy + 1, seed) * sx;
    top * (1.0 - sy) + bottom * sy
}

/// Draws the sheet: a sepia wash, mottled at large scales, grained at the
/// finest, with short fibres laid through it. It goes over the paper's own
/// color, darkening it a little here and there.
fn make_paper(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let n = SHEET as usize;
    let mut shade = vec![0.0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32, y as f32);
            let mottle = noise(fx, fy, 180.0, 1) * 0.5
                + noise(fx, fy, 70.0, 2) * 0.3
                + noise(fx, fy, 22.0, 3) * 0.2;
            let fine = hash(x as i32, y as i32, 4);
            shade[y * n + x] = (mottle - 0.42) * 0.22 + fine * 0.045;
        }
    }
    // Fibres: short, faint strokes, most of them lying one way.
    for k in 0..2600 {
        let (x0, y0) = (hash(k, 0, 5) * n as f32, hash(k, 1, 5) * n as f32);
        let angle = (hash(k, 2, 5) - 0.5) * 1.2 + if k % 5 == 0 { 1.57 } else { 0.0 };
        let length = 6.0 + hash(k, 3, 5) * 18.0;
        let dark = 0.025 + hash(k, 4, 5) * 0.035;
        let (dx, dy) = (angle.cos(), angle.sin());
        for i in 0..length as i32 {
            let (x, y) = (x0 + dx * i as f32, y0 + dy * i as f32);
            let (x, y) = (x as usize % n, y as usize % n);
            shade[y * n + x] += dark;
        }
    }
    let mut data = Vec::with_capacity(n * n * 4);
    for v in shade {
        let alpha = (v.clamp(0.0, 0.3) * 255.0) as u8;
        data.extend_from_slice(&[86, 60, 30, alpha]);
    }
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: SHEET,
            height: SHEET,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    commands.insert_resource(Sheet(images.add(image)));
}

/// David Libre sets its capitals above the middle of the box layout gives
/// them. Every text is drawn this share of its size lower, which moves
/// nothing else.
const RIDES_HIGH: f32 = 0.06;

/// Brings each text down to the middle of its box, as it is spawned.
fn settle(add: On<Add<Text>>, mut texts: Query<(&TextFont, &mut UiTransform)>) {
    if let Ok((font, mut tf)) = texts.get_mut(add.entity) {
        let FontSize::Px(size) = font.font_size else {
            return;
        };
        tf.translation = Val2::px(0.0, (size * RIDES_HIGH).round());
    }
}

/// Splits "<number>  <text>" into its number and its text.
fn numbered(title: &str) -> Option<(&str, &str)> {
    title
        .split_once(char::is_whitespace)
        .filter(|(n, rest)| {
            !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && !rest.trim().is_empty()
        })
        .map(|(n, rest)| (n, rest.trim()))
}

/// One line of a button's face.
fn words(fonts: &Fonts, s: &str, bold: bool, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        fonts.text(bold, size),
        TextColor(color),
        TextLayout::no_wrap(),
    )
}

/// The number of a numbered face, and the thin line after it, both centered
/// on the height of the whole button; then the room that pushes the rest right.
fn number(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    n: &str,
    bold: bool,
    size: f32,
    color: Color,
) {
    row.spawn(words(fonts, n, bold, size, color));
    row.spawn((
        Node {
            width: Val::Px(1.0),
            height: Val::Px(size * 0.9),
            margin: UiRect::horizontal(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(EDGE.with_alpha(0.8)),
    ));
    row.spawn(Node {
        flex_grow: 1.0,
        ..default()
    });
}

/// The face of a button. A title of the form "<number>  <text>" is set as
/// the number on the left, a thin line after it, and the text on the right,
/// so that in a column of such buttons the numbers and the texts line up.
pub fn face(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &str,
    bold: bool,
    size: f32,
    color: Color,
) {
    let Some((n, rest)) = numbered(title) else {
        p.spawn(words(fonts, title, bold, size, color));
        return;
    };
    p.spawn(Node {
        width: Val::Percent(100.0),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        number(row, fonts, n, bold, size, color);
        row.spawn(words(fonts, rest, bold, size, color));
    });
}

/// What pressing a button does, written small inside it: the text, its color,
/// and the width it wraps within.
pub struct Note<'a> {
    pub text: &'a str,
    pub color: Color,
    pub width: f32,
}

/// The face of a button with what pressing it does written small beneath the
/// title, inside the button, so that the consequence belongs to the action.
/// The note wraps within its width; a number stays centered on both lines.
pub fn noted(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &str,
    bold: bool,
    size: f32,
    color: Color,
    note: Note,
) {
    let Note {
        text: note,
        color: note_color,
        width,
    } = note;
    let (n, rest) = match numbered(title) {
        Some((n, rest)) => (Some(n), rest),
        None => (None, title),
    };
    let text = |col: &mut ChildSpawnerCommands, width: f32| {
        col.spawn(words(fonts, rest, bold, size, color));
        col.spawn((
            Text::new(note),
            fonts.text(false, 13.0),
            TextColor(note_color),
            TextLayout::justify(Justify::Right),
            Node {
                max_width: Val::Px(width),
                ..default()
            },
        ));
    };
    let column = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexEnd,
        row_gap: Val::Px(1.0),
        ..default()
    };
    p.spawn(Node {
        width: Val::Percent(100.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::FlexEnd,
        ..default()
    })
    .with_children(|row| match n {
        Some(n) => {
            number(row, fonts, n, bold, size, color);
            row.spawn(column)
                .with_children(|col| text(col, width - 40.0));
        }
        None => {
            row.spawn(column).with_children(|col| text(col, width));
        }
    });
}

/// A node drawn on grained paper, over its background color.
#[derive(Component)]
pub struct Grain;

fn lay_paper(add: On<Add<Grain>>, mut commands: Commands, sheet: Res<Sheet>) {
    commands.entity(add.entity).insert(ImageNode {
        image: sheet.0.clone(),
        image_mode: NodeImageMode::Stretch,
        visual_box: bevy::ui::VisualBox::PaddingBox,
        rect: Some(Rect::new(0.0, 0.0, 1.0, 1.0)),
        ..default()
    });
}

/// Shows each grained node the window of the sheet its own size, somewhere
/// of its own on the sheet.
fn grain(mut grained: Query<(Entity, &ComputedNode, &mut ImageNode), With<Grain>>) {
    let most = SHEET as f32;
    for (entity, node, mut image) in &mut grained {
        let size = (node.size * node.inverse_scale_factor).min(Vec2::splat(most));
        let room = Vec2::splat(most) - size;
        let i = entity.index_u32() as f32;
        let at = Vec2::new((i * 211.7) % room.x.max(1.0), (i * 97.3) % room.y.max(1.0)).floor();
        let want = Rect::from_corners(at, at + size);
        if image
            .rect
            .is_none_or(|r| (r.max - want.max).abs().max_element() > 0.5 || r.min != want.min)
        {
            image.rect = Some(want);
        }
    }
}

/// A panel coming into view: it settles from a little off, and a little
/// small, into place.
#[derive(Component)]
pub struct Arrive {
    from: Vec2,
    scale: f32,
    t: f32,
}

impl Arrive {
    pub fn new(from: Vec2, scale: f32) -> Self {
        Self {
            from,
            scale,
            t: 0.0,
        }
    }
}

/// How long arriving takes, in seconds.
const ARRIVING: f32 = 0.18;

fn arrive(
    mut commands: Commands,
    time: Res<Time>,
    mut arriving: Query<(Entity, &mut Arrive, &mut UiTransform)>,
) {
    for (entity, mut a, mut tf) in &mut arriving {
        a.t = (a.t + time.delta_secs() / ARRIVING).min(1.0);
        // Fast, then easing in.
        let left = (1.0 - a.t).powi(3);
        tf.translation = Val2::px(a.from.x * left, a.from.y * left);
        tf.scale = Vec2::splat(1.0 - (1.0 - a.scale) * left);
        if a.t >= 1.0 {
            *tf = UiTransform::IDENTITY;
            commands.entity(entity).remove::<Arrive>();
        }
    }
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

/// Something that can be clicked though it is not a button: the pointer
/// turns to a hand over it, as over buttons.
#[derive(Component)]
#[require(Hovered)]
pub struct Pointy;

/// The hand over whatever can be clicked, the arrow elsewhere.
#[allow(clippy::type_complexity)]
fn hand(
    mut commands: Commands,
    window: Single<(Entity, Option<&bevy::window::CursorIcon>), With<bevy::window::PrimaryWindow>>,
    clickable: Query<&Hovered, Or<(With<Lit>, With<Pointy>)>>,
) {
    use bevy::window::{CursorIcon, SystemCursorIcon};
    let over = clickable.iter().any(Hovered::get);
    let want = if over {
        SystemCursorIcon::Pointer
    } else {
        SystemCursorIcon::Default
    };
    let (entity, now) = *window;
    if now != Some(&CursorIcon::System(want)) {
        commands.entity(entity).insert(CursorIcon::System(want));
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
        Grain,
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
            Grain,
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
    mut commands: Commands,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    scale: Res<UiScale>,
    tips: Query<(&Tip, &Hovered, &InheritedVisibility)>,
    mut boxes: Query<(Entity, &mut Node, &mut Visibility, &Children, &ComputedNode), With<TipBox>>,
    mut texts: Query<&mut Text>,
) {
    let Ok((entity, mut node, mut vis, children, computed)) = boxes.single_mut() else {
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
    if *vis == Visibility::Hidden {
        commands
            .entity(entity)
            .insert(Arrive::new(Vec2::new(0.0, 4.0), 0.97));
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
        let lit = Lit {
            idle: EDGE.with_alpha(0.75),
            hover: EDGE.darker(0.12),
        };
        o.spawn((
            Thumb(area),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(0.0),
                width: Val::Px(5.0),
                border_radius: BorderRadius::all(Val::Px(2.5)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(lit.idle),
            lit,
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

/// Dragging a thumb scrolls its area: the thumb follows the pointer, and the
/// content goes the other way, as far as the thumb has room to travel.
fn drag(
    mut drag: On<PointerDrag>,
    thumbs: Query<&Thumb>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<Scrolls>>,
    scale: Res<UiScale>,
) {
    let Ok(thumb) = thumbs.get(drag.entity) else {
        return;
    };
    drag.propagate(false);
    let Ok((mut at, area)) = areas.get_mut(thumb.0) else {
        return;
    };
    let k = area.inverse_scale_factor;
    let (seen, all) = (area.size.y * k, area.content_size.y * k);
    let travel = seen - (seen * seen / all).max(16.0);
    if all <= seen || travel <= 0.0 {
        return;
    }
    let now = area.scroll_position.y * k;
    let by = drag.delta.y / scale.0.max(0.01) * (all - seen) / travel;
    at.y = (now + by).clamp(0.0, all - seen);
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
