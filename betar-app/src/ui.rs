//! The interface, in egui.

use crate::camera::View;
use crate::session::{self, NewGame, Screen, Session};
use crate::terrain::{BUILD, region_pos};
use crate::units::ColumnView;
use betar_rules::{
    GameState, Goal, Holder, Kind, MAX_EXPOSURE, MAX_NOISE, MAX_SUPPORT, MAX_TUNNELS, MAX_WRATH,
    MINT_COST, MONTHS, ORDERS, Order, Outcome, Posture, Region, RegionId, SEVERUS, STARVING,
    TARGET, Why, dilemma, news, posture_preview, preview, rome,
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts, EguiPrimaryContextPass,
    egui::{
        self, Align2, Color32, FontData, FontFamily, FontTweak, Frame, RichText, Stroke, Ui,
        epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    },
};

const INK: Color32 = Color32::from_rgb(0x3a, 0x28, 0x1a);
const FADED: Color32 = Color32::from_rgb(0x7d, 0x66, 0x4c);
const PAPER: Color32 = Color32::from_rgb(0xe9, 0xdf, 0xc8);
const ROMAN: Color32 = Color32::from_rgb(0x96, 0x26, 0x1c);
const JUDEAN: Color32 = Color32::from_rgb(0x2a, 0x45, 0x78);
const EDGE: Color32 = Color32::from_rgb(0xb0, 0x92, 0x62);

fn holder_look(holder: Holder) -> (&'static str, Color32) {
    match holder {
        Holder::Rebels => ("Free", JUDEAN),
        Holder::Romans => ("Roman", ROMAN),
        Holder::Nobody => ("No one's", FADED),
    }
}

/// The keys for the simple orders, in the order of [`Order::SIMPLE`].
fn seen(reg: &Region) -> &'static str {
    if reg.hidden() { "hidden" } else { "seen" }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Taken>().add_systems(
            EguiPrimaryContextPass,
            (
                fit,
                style,
                (
                    labels,
                    top_bar,
                    strip,
                    region_panel,
                    chronicle,
                    dialogs,
                    film_caption,
                )
                    .chain()
                    .run_if(resource_exists::<FontsReady>),
            )
                .chain(),
        );
    }
}

/// The screen the interface is laid out for, in logical pixels.
const LAID_OUT: egui::Vec2 = egui::vec2(1600.0, 900.0);

/// On a smaller screen, or one scaled up (a browser on a high-density display
/// gives far fewer logical pixels), the interface zooms out until it fits,
/// never in. Only egui zooms: the window and the 3D view keep their scale.
fn fit(mut contexts: EguiContexts, window: Single<&Window, With<bevy::window::PrimaryWindow>>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let (w, h) = (window.width(), window.height());
    if w < 1.0 || h < 1.0 {
        return;
    }
    let zoom = (w / LAID_OUT.x).min(h / LAID_OUT.y).clamp(0.55, 1.0);
    if (ctx.zoom_factor() - zoom).abs() > 0.005 {
        ctx.set_zoom_factor(zoom);
    }
}

/// Egui panics on a font family it does not know yet, and only learns of new
/// ones at the start of its next frame.
#[derive(Resource)]
struct FontsReady;

/// Where the panels sit on screen, so that nothing is drawn over anything
/// else: this frame's so far, and last frame's, for the labels over the world,
/// which are placed before the panels are.
#[derive(Resource, Default)]
struct Taken {
    now: Vec<(&'static str, egui::Rect)>,
    last: Vec<(&'static str, egui::Rect)>,
}

impl Taken {
    fn put(&mut self, name: &'static str, rect: egui::Rect) {
        self.now.push((name, rect));
    }

    /// Where a panel is this frame, if it is drawn.
    fn now(&self, name: &str) -> Option<egui::Rect> {
        self.now.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
    }

    /// Whether a rect is clear of every panel of last frame.
    fn clear(&self, rect: egui::Rect) -> bool {
        !self.last.iter().any(|(_, r)| r.intersects(rect))
    }
}

fn style(mut commands: Commands, mut contexts: EguiContexts, mut frames: Local<u32>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    *frames = (*frames + 1).min(4);
    if *frames == 3 {
        commands.insert_resource(FontsReady);
    }
    if *frames > 1 {
        return;
    }
    let font = |name: &str, data: &'static [u8], family: FontFamily| {
        ctx.add_font(FontInsert::new(
            name,
            // Old Standard rides high in its line; bring it to the middle.
            FontData::from_static(data).tweak(FontTweak {
                y_offset_factor: 0.18,
                ..default()
            }),
            vec![InsertFontFamily {
                family,
                priority: FontPriority::Highest,
            }],
        ));
    };
    font(
        "OldStandard",
        include_bytes!("../../assets/fonts/OldStandard-Regular.ttf"),
        FontFamily::Proportional,
    );
    font(
        "OldStandard-Bold",
        include_bytes!("../../assets/fonts/OldStandard-Bold.ttf"),
        FontFamily::Name("bold".into()),
    );
    ctx.set_theme(egui::Theme::Light);
    ctx.style_mut_of(egui::Theme::Light, |s| {
        use egui::{FontId, TextStyle};
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(17.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(17.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(14.0));
        s.visuals.override_text_color = Some(INK);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.interaction.selectable_labels = false;
        s.spacing.scroll.fade.strength = 0.0;
        let w = &mut s.visuals.widgets;
        for (v, fill) in [
            (&mut w.inactive, Color32::from_rgb(0xdb, 0xcd, 0xab)),
            (&mut w.hovered, Color32::from_rgb(0xe9, 0xd8, 0xa8)),
            (&mut w.active, Color32::from_rgb(0xcf, 0xb3, 0x76)),
        ] {
            v.weak_bg_fill = fill;
            v.bg_fill = fill;
            v.bg_stroke = Stroke::new(1.0, EDGE);
        }
    });
}

fn paper() -> Frame {
    Frame::NONE
        .fill(PAPER.gamma_multiply(0.96))
        .stroke(Stroke::new(1.5, EDGE))
        .corner_radius(6)
        .inner_margin(12)
}

fn bold(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s)
        .family(FontFamily::Name("bold".into()))
        .size(size)
}

/// Filled and empty pips.
fn pips(ui: &mut Ui, n: i32, max: i32, color: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(max as f32 * 13.0, 14.0), egui::Sense::hover());
    for i in 0..max {
        let c = rect.left_center() + egui::vec2(6.0 + 13.0 * i as f32, 1.0);
        if i < n {
            ui.painter().circle_filled(c, 4.5, color);
        } else {
            ui.painter().circle_stroke(c, 4.0, Stroke::new(1.0, EDGE));
        }
    }
}

/// Ends the month, or brings its dilemma back up if it is still open.
fn end_month(session: &mut Session, screen: &mut Screen) {
    if !session.end_month() {
        screen.dilemma_aside = false;
    }
}

/// An area of the screen over a point in the world, under which it hangs.
fn world_label(id: egui::Id, pos: egui::Pos2) -> egui::Area {
    egui::Area::new(id)
        .order(egui::Order::Background)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos)
        .constrain(false)
}

/// High enough to clear the place's buildings.
fn label_height(r: RegionId) -> f32 {
    match r {
        RegionId::Herodium => 4.3,
        RegionId::Betar => 3.7,
        _ => 2.9,
    }
}

/// Names over the places, strengths over the columns.
fn labels(
    mut contexts: EguiContexts,
    session: Res<Session>,
    mut screen: ResMut<Screen>,
    cam: Single<(&Camera, &GlobalTransform), With<View>>,
    columns: Query<(&ColumnView, &GlobalTransform)>,
    mut taken: ResMut<Taken>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    taken.last = std::mem::take(&mut taken.now);
    let (camera, tf) = *cam;
    // The camera speaks in logical pixels, egui in points, zoomed by `fit`.
    let zoom = ctx.zoom_factor();
    let spot = |p: Vec3| {
        let q = camera.world_to_viewport(tf, p).ok()?;
        Some(egui::pos2(q.x, q.y) / zoom)
    };
    // Each label goes where it hangs, or higher up, clear of the labels of its
    // kind placed before it; one that would lie under a panel is left out.
    // Columns may pass under the names of places.
    let (mut places, mut legions): (Vec<egui::Rect>, Vec<egui::Rect>) = (vec![], vec![]);
    let place = |placed: &mut Vec<egui::Rect>, id: egui::Id, mut pos: egui::Pos2| {
        let Some(size) = ctx.memory(|m| m.area_rect(id)).map(|r| r.size()) else {
            return Some(pos);
        };
        let at = |pos: egui::Pos2| {
            egui::Rect::from_min_size(pos - egui::vec2(size.x / 2.0, size.y), size).expand(1.0)
        };
        // Wholly on screen, if the place itself is.
        let screen = ctx.content_rect().shrink(4.0);
        if !screen.contains(pos) {
            return None;
        }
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
        if placed.iter().any(|r| r.intersects(rect)) || !taken.clear(rect) {
            return None;
        }
        placed.push(rect);
        Some(pos)
    };
    let s = session.state();
    let intents = session.forecast();
    for r in RegionId::ALL {
        let Some(pos) = spot(region_pos(r) + Vec3::Y * label_height(r) * BUILD) else {
            continue;
        };
        let id = egui::Id::new(("region", r.idx()));
        let Some(pos) = place(&mut places, id, pos) else {
            continue;
        };
        let reg = s.region(r);
        let (_, color) = holder_look(reg.holder());
        let selected = screen.selected == Some(r);
        // Over the columns' labels; never under a panel, as placed.
        let area = world_label(id, pos)
            .order(egui::Order::Middle)
            .sense(egui::Sense::click())
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(PAPER.gamma_multiply(if selected { 1.0 } else { 0.88 }))
                    .stroke(Stroke::new(if selected { 3.0 } else { 1.5 }, color))
                    .corner_radius(5)
                    .inner_margin(egui::vec2(9.0, 3.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
                        ui.vertical_centered(|ui| {
                            ui.set_max_width(130.0);
                            ui.label(bold(r.name(), 18.0).color(color));
                            let mut bits = vec![];
                            if reg.fighters > 0 {
                                let (how, doing) = (seen(reg), reg.posture.doing());
                                bits.push(format!("{} {how}, {doing}", reg.fighters));
                            }
                            if reg.garrison > 0 {
                                bits.push(format!("garrison {}", reg.garrison));
                            }
                            if reg.wrath > 0 {
                                bits.push(format!("wrath {}", reg.wrath));
                            }
                            if !bits.is_empty() {
                                ui.label(RichText::new(bits.join(", ")).size(14.0));
                            }
                        });
                    });
            });
        if area.response.clicked() {
            screen.selected = Some(r);
        }
    }
    for (view, at) in &columns {
        let id = egui::Id::new(("column", view.id.0));
        let pos = spot(at.translation() + Vec3::Y * 1.15).and_then(|p| place(&mut legions, id, p));
        if let (Some(pos), Some(c)) = (pos, s.column(view.id)) {
            world_label(id, pos).interactable(false).show(ctx, |ui| {
                Frame::NONE
                    .fill(ROMAN)
                    .corner_radius(8)
                    .inner_margin(egui::vec2(7.0, 1.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let what = match c.kind {
                                Kind::Train => format!("{} train", c.strength),
                                Kind::Legion => c.strength.to_string(),
                            };
                            ui.label(bold(what, 16.0).color(Color32::WHITE));
                            let plan = intents.iter().find(|i| i.column == c.id);
                            if let Some(plan) = plan {
                                let what = match plan.to {
                                    Some(to) => format!("to {}", to.name()),
                                    None if plan.why == Why::Rest => "rests".into(),
                                    None if plan.why == Why::Haul => "waits".into(),
                                    None => "searches".into(),
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(what).size(13.0).color(PAPER))
                                        .extend(),
                                )
                                .on_hover_text(format!("Next: {}", plan.why.told()));
                            }
                        });
                    });
            });
        }
    }
}

/// A name, and its value in bold, in the top bar.
fn stat(ui: &mut Ui, name: &str, value: impl ToString, color: Color32) -> egui::Response {
    ui.label(name);
    ui.label(bold(value.to_string(), 19.0).color(color))
}

fn top_bar(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut taken: ResMut<Taken>,
    film: Option<Res<crate::film::Film>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let mut help = false;
    let mut decide = false;
    let shown = egui::Area::new(egui::Id::new("top"))
        .anchor(Align2::LEFT_TOP, [14.0, 10.0])
        .show(ctx, |ui| {
            paper().inner_margin(egui::vec2(16.0, 7.0)).show(ui, |ui| {
                let s = session.state();
                // The row's height up front, so that everything in it lines up.
                ui.spacing_mut().interact_size.y = 30.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    let last = s.last_month();
                    ui.label(bold(format!("Month {} of {last}", s.month.min(last)), 19.0));
                    ui.separator();
                    if let Some(t) = s.train() {
                        let at = format!("{} at {}", t.strength, t.at.name());
                        stat(ui, "Supply train", at, ROMAN)
                            .on_hover_text("Destroy it before it reaches Jerusalem");
                    } else {
                        stat(
                            ui,
                            "Legitimacy",
                            format!("{} / {TARGET}", s.legitimacy),
                            JUDEAN,
                        );
                        let income = format!("{:+}", s.legitimacy_income());
                        ui.label(RichText::new(income).color(FADED))
                            .on_hover_text("Each month, from the places where your banner flies");
                    }
                    ui.separator();
                    stat(ui, "Grain", s.grain, INK);
                    let net = s.grain_income() - s.upkeep();
                    let color = if net < 0 { ROMAN } else { FADED };
                    ui.label(RichText::new(format!("{net:+}")).color(color))
                        .on_hover_text(format!(
                            "Harvest {}, eaten {}",
                            s.grain_income(),
                            s.upkeep()
                        ));
                    ui.separator();
                    stat(ui, "Weapons", s.arms, INK)
                        .on_hover_text("Taken from fallen Romans. Recruits need them.");
                    ui.separator();
                    if s.goal == Goal::War {
                        stat(ui, "Silver", s.silver, INK).on_hover_text(format!(
                            "Taken from fallen Romans, and overstruck as your own coins: \
                             minting costs {MINT_COST}."
                        ));
                        ui.separator();
                    }
                    stat(ui, "Fighters", s.fighters(), INK);
                    ui.separator();
                    ui.label("Orders");
                    pips(ui, s.orders, ORDERS, JUDEAN);
                    ui.separator();
                    if let Some(p) = s
                        .dilemma
                        .filter(|_| screen.dilemma_aside && s.outcome.is_none())
                    {
                        let b = egui::Button::new(
                            RichText::new(format!("Decide: {}", p.title())).color(PAPER),
                        )
                        .fill(ROMAN);
                        decide = ui.add(b).clicked();
                        ui.separator();
                    }
                    help = ui.button("?").clicked();
                });
            });
        });
    taken.put("top", shown.response.rect);
    if help {
        screen.show_help = true;
    }
    if decide {
        screen.dilemma_aside = false;
    }

    let romans = session.state().romans_moving();
    let mut end = false;
    let shown = egui::Area::new(egui::Id::new("end"))
        .anchor(Align2::RIGHT_BOTTOM, [-14.0, -14.0])
        .show(ctx, |ui| {
            if romans {
                paper().show(ui, |ui| {
                    ui.add(
                        egui::Label::new(bold("The Romans are moving...", 20.0).color(ROMAN))
                            .extend(),
                    )
                });
            } else if film.is_none() && session.state().outcome.is_none() {
                let b = egui::Button::new(bold("End the month", 22.0).color(PAPER)).fill(JUDEAN);
                end = ui
                    .add_sized([190.0, 48.0], b)
                    .on_hover_text("Space")
                    .clicked();
            }
        });
    taken.put("end", shown.response.rect);
    if end {
        end_month(&mut session, &mut screen);
    }
}

/// What the player chose in the panel.
#[derive(Clone, Copy)]
enum Pick {
    Order(Order),
    Posture(Posture),
}

fn region_panel(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    screen: Res<Screen>,
    mut taken: ResMut<Taken>,
    film: Option<Res<crate::film::Film>>,
) {
    // The film gives its own orders.
    let Some(r) = screen.selected.filter(|_| film.is_none()) else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let mut pick = None;
    let shown = egui::Area::new(egui::Id::new("panel"))
        .anchor(Align2::RIGHT_TOP, [-14.0, 74.0])
        .show(ctx, |ui| {
            let room = ui.ctx().content_rect().height() - 180.0;
            paper().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| {
                        ui.set_width(320.0);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        let s = session.state();
                        stats(ui, s, r);
                        if s.region(r).fighters > 0 {
                            search(ui, s, r);
                            pick = pick.or(postures(ui, s, r).map(Pick::Posture));
                        }
                        pick = pick.or(orders(ui, s, r).map(Pick::Order));
                        pick = pick.or(traps(ui, s, r, session.forecast()).map(Pick::Order));
                        pick = pick.or(marches(ui, s, r).map(Pick::Order));
                    })
            });
        });
    taken.put("panel", shown.response.rect);
    match pick {
        Some(Pick::Order(order)) => session.order(r, order),
        Some(Pick::Posture(p)) => session.posture(r, p),
        None => {}
    }
}

/// A name, and filled and empty pips, in a grid.
fn pip_row(ui: &mut Ui, name: &str, n: i32, max: i32, color: Color32) -> egui::Response {
    let label = ui.label(name);
    pips(ui, n, max, color);
    ui.end_row();
    label
}

/// Who holds the place, and how things stand there.
fn stats(ui: &mut Ui, s: &GameState, r: RegionId) {
    let reg = s.region(r);
    let (status, color) = holder_look(reg.holder());
    ui.vertical_centered(|ui| {
        ui.label(bold(r.name(), 25.0));
        let text = format!("{status}. {}", r.blurb());
        ui.label(RichText::new(text).size(15.0).color(color));
    });
    ui.separator();
    egui::Grid::new("stats")
        .num_columns(2)
        .spacing([14.0, 3.0])
        .show(ui, |ui| {
            ui.label("Fighters");
            ui.label(bold(reg.fighters.to_string(), 17.0).color(JUDEAN));
            ui.end_row();
            ui.label("Garrison");
            ui.horizontal(|ui| {
                ui.label(bold(reg.garrison.to_string(), 17.0).color(ROMAN));
                if reg.cut && reg.garrison > 0 {
                    ui.label(RichText::new(format!("cut off, starving -{STARVING}")).color(ROMAN))
                        .on_hover_text("An ambush cut its supply this month");
                }
            });
            ui.end_row();
            ui.label("Exposure")
                .on_hover_text("How clearly the Romans see you here");
            ui.horizontal(|ui| {
                pips(ui, reg.exposure, MAX_EXPOSURE, ROMAN);
                ui.label(RichText::new(seen(reg)).size(14.0));
            });
            ui.end_row();
            pip_row(ui, "Tunnels", reg.tunnels, MAX_TUNNELS, INK);
            pip_row(ui, "Support", reg.support, MAX_SUPPORT, JUDEAN);
            pip_row(ui, "Noise", reg.noise, MAX_NOISE, ROMAN).on_hover_text(
                "What the Romans hear of here, even from hiding. \
                 Draws columns; fades by 1 a month.",
            );
            pip_row(ui, "Wrath", reg.wrath, MAX_WRATH, ROMAN).on_hover_text(
                "Where Rome bled. It comes back to avenge its dead, whether \
                 or not it sees you; finding no one, it burns the villages. \
                 Fades by 1 a month.",
            );
            if reg.down > 0 {
                ui.label("Air").on_hover_text(
                    "The longer the bands stay down in the tunnels, the \
                     staler the air, and the easier they are to find.",
                );
                ui.label(
                    RichText::new(format!(
                        "stale, {} months: +{}% to be found",
                        reg.down,
                        reg.stale()
                    ))
                    .color(ROMAN),
                );
                ui.end_row();
            }
        });
}

/// Whether Rome's search this month would find the bands.
fn search(ui: &mut Ui, s: &GameState, r: RegionId) {
    let finds = s.search_finds(r);
    let text = format!(
        "A Roman search this month {} find you",
        if finds { "would" } else { "would not" },
    );
    let color = if finds { ROMAN } else { FADED };
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(14.0).color(color))
            .on_hover_text(format!(
                "Rome's dice for this month are known. The odds were {}%.",
                s.search_chance(r)
            ))
    });
}

/// What the bands do each month.
fn postures(ui: &mut Ui, s: &GameState, r: RegionId) -> Option<Posture> {
    let reg = s.region(r);
    let mut chosen = None;
    ui.separator();
    ui.vertical_centered(|ui| {
        ui.label(bold("Each month", 16.0)).on_hover_text(
            "What the bands here do month after month, as the month \
             passes to the Romans. Costs no order, but in a month \
             you give an order here, it rests.",
        );
    });
    ui.columns(4, |cols| {
        for (k, (col, p)) in cols.iter_mut().zip(Posture::ALL).enumerate() {
            col.vertical_centered_justified(|ui| {
                let on = reg.posture == p;
                let name = p.name();
                let b = if on {
                    egui::Button::new(RichText::new(name).color(PAPER)).fill(JUDEAN)
                } else {
                    egui::Button::new(name)
                };
                if ui.add(b).clicked() && !on {
                    chosen = Some(p);
                }
                ui.label(
                    RichText::new(format!("Shift+{}", k + 1))
                        .size(12.0)
                        .color(FADED),
                );
            });
        }
    });
    let mut text = posture_preview(s, r, reg.posture);
    if reg.acted {
        text = format!("Resting this month: an order was given here. {text}");
    }
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(14.0));
    });
    chosen
}

/// The orders that need nothing more than the place.
fn orders(ui: &mut Ui, s: &GameState, r: RegionId) -> Option<Order> {
    let mut chosen = None;
    ui.separator();
    ui.vertical_centered(|ui| {
        ui.label(bold(format!("Orders, {ORDERS} a month"), 16.0));
        for (n, order) in Order::SIMPLE.into_iter().enumerate() {
            let title = format!("{}   {}", n + 1, order.name());
            // Every order a button of one width, with what it would do, or
            // why it cannot be given, under it.
            let size = egui::vec2(ui.available_width(), 28.0);
            let (can, text, color) = match preview(s, r, order) {
                Ok(text) => (true, text, INK),
                Err(e) => (false, e.to_string(), EDGE),
            };
            if ui
                .add_enabled_ui(can, |ui| ui.add_sized(size, egui::Button::new(title)))
                .inner
                .clicked()
            {
                chosen = Some(order);
            }
            ui.label(RichText::new(text).size(14.0).color(color));
        }
    });
    chosen
}

/// Lying in wait on each road, and what is foretold to walk it.
fn traps(
    ui: &mut Ui,
    s: &GameState,
    r: RegionId,
    intents: &[betar_rules::Intent],
) -> Option<Order> {
    if !r
        .neighbors()
        .any(|road| preview(s, r, Order::Trap { road }).is_ok())
    {
        return None;
    }
    let mut chosen = None;
    ui.separator();
    ui.vertical_centered(|ui| {
        ui.label(bold("Lie in wait on the road to   (T, then 1-9)", 16.0))
            .on_hover_text(
                "Quiet until it springs: the first column to walk the \
             road during the Roman phase is struck, as from hiding. \
             If none comes, the order is spent.",
            );
    });
    for (k, road) in r.neighbors().enumerate() {
        ui.horizontal(|ui| {
            let b = egui::Button::new(format!("{} {}", k + 1, road.name()));
            if ui.add_sized([120.0, 28.0], b).clicked() {
                chosen = Some(Order::Trap { road });
            }
            let text = match rome::foretold_on(s, intents, r, road) {
                Some(c) => {
                    let (kill, lose) = s.trap_odds(r, road, c.strength).sure();
                    let wary = if s.wary(r, road) {
                        ", in battle order"
                    } else {
                        ""
                    };
                    RichText::new(format!(
                        "a column of {} comes{wary}: kill {kill}, lose {lose}",
                        c.strength
                    ))
                    .color(ROMAN)
                }
                None if s.wary(r, road) => {
                    RichText::new("no column foretold; Rome is wary of this road").color(FADED)
                }
                None => RichText::new("no column foretold").color(FADED),
            };
            ui.label(text.size(14.0));
        });
    }
    chosen
}

/// Marching half or all of the bands down each path.
fn marches(ui: &mut Ui, s: &GameState, r: RegionId) -> Option<Order> {
    if !r
        .paths()
        .any(|to| preview(s, r, Order::March { to, count: 1 }).is_ok())
    {
        return None;
    }
    let fighters = s.region(r).fighters;
    let mut chosen = None;
    ui.separator();
    ui.vertical_centered(|ui| {
        ui.label(bold(
            "March to   (M, the place, then 1 half or 2 all)",
            16.0,
        ))
    });
    ui.spacing_mut().interact_size.y = 28.0;
    for (k, to) in r.paths().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                [120.0, 28.0],
                egui::Label::new(format!("{} {}", k + 1, to.name())).halign(egui::Align::Center),
            );
            let gap = ui.spacing().item_spacing.x;
            let wide = (ui.available_width() - gap) / 2.0;
            let [half, all] = crate::keys::march_counts(fighters);
            for (count, what) in [(half, "half"), (all, "all")] {
                let b = egui::Button::new(format!("{what} ({count})"));
                if ui.add_sized([wide, 28.0], b).clicked() {
                    chosen = Some(Order::March { to, count });
                }
            }
        });
    }
    chosen
}

/// This month's orders so far, in the order given.
fn strip(mut contexts: EguiContexts, session: Res<Session>, mut taken: ResMut<Taken>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let orders: Vec<_> = session.this_month().collect();
    if orders.is_empty() || session.state().outcome.is_some() {
        return;
    }
    let shown = egui::Area::new(egui::Id::new("strip"))
        .anchor(Align2::LEFT_TOP, [14.0, 64.0])
        .interactable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (at, order) in orders {
                    let text = format!("{}: {}", at.name(), order.name());
                    paper().inner_margin(egui::vec2(9.0, 3.0)).show(ui, |ui| {
                        ui.label(RichText::new(text).size(14.0));
                    });
                }
            });
        });
    taken.put("strip", shown.response.rect);
}

/// What the history film says of the month: a heading, the sources, and its
/// keys. While it runs, the film speaks instead of the game's own dialogs.
fn film_caption(
    mut contexts: EguiContexts,
    film: Option<ResMut<crate::film::Film>>,
    mut taken: ResMut<Taken>,
) {
    let Some(mut film) = film else { return };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    const WIDTH: f32 = 400.0;
    // Under the top bar and this month's orders, over the chronicle.
    let top = ["top", "strip"]
        .iter()
        .filter_map(|n| taken.now(n))
        .map(|r| r.bottom() + 8.0)
        .fold(72.0, f32::max);
    let floor = taken
        .now("chronicle")
        .map_or(ctx.content_rect().bottom(), |r| r.top())
        - 10.0;
    // Room for the text, once the frame and the buttons are counted.
    let room = (floor - top - 90.0).max(60.0);
    let shown = egui::Area::new(egui::Id::new("film"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(14.0, top))
        .show(ctx, |ui| {
            paper().inner_margin(14).show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 6.0;
                // The buttons first, where they stay put as the text changes.
                if film.over() {
                    ui.vertical_centered_justified(|ui| {
                        film.leave |= ui
                            .button(bold("A war of your own   (Enter)", 16.0))
                            .clicked();
                    });
                } else {
                    let pause = if film.paused { "Go on" } else { "Pause" };
                    ui.columns(3, |cols| {
                        let mut button = |k: usize, text: &str, key: &str| {
                            cols[k]
                                .vertical_centered_justified(|ui| {
                                    let b = ui.button(bold(text, 16.0)).clicked();
                                    ui.label(RichText::new(key).size(12.0).color(FADED));
                                    b
                                })
                                .inner
                        };
                        film.step |= button(0, "Next", "Right arrow");
                        if button(1, pause, "Space") {
                            film.paused = !film.paused;
                        }
                        film.leave |= button(2, "Leave", "Esc");
                    });
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        if let Some((title, text)) = film.caption {
                            ui.label(bold(title, 18.0).color(JUDEAN));
                            ui.label(RichText::new(text).size(14.0));
                        }
                        if let Some((title, answer)) = &film.choice {
                            ui.separator();
                            ui.label(RichText::new("The month's choice").size(13.0).color(FADED));
                            ui.label(bold(title, 16.0));
                            if let Some(answer) = answer {
                                ui.label(RichText::new(format!("Answered: {answer}")).size(14.0));
                            }
                        }
                    });
            });
        });
    taken.put("film", shown.response.rect);
}

fn chronicle(mut contexts: EguiContexts, session: Res<Session>, mut taken: ResMut<Taken>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let shown = egui::Area::new(egui::Id::new("chronicle"))
        .anchor(Align2::LEFT_BOTTOM, [14.0, -14.0])
        .show(ctx, |ui| {
            paper().show(ui, |ui| {
                ui.set_width(380.0);
                ui.horizontal(|ui| {
                    ui.label(bold("Chronicle", 18.0));
                    if let Some(news) = news(session.state()) {
                        ui.label(RichText::new(news).size(14.0).color(ROMAN));
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(130.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut last = None;
                        for (month, line) in &session.state().log {
                            if last != Some(*month) {
                                last = Some(*month);
                                ui.label(bold(format!("Month {month}"), 15.0).color(FADED));
                            }
                            ui.label(RichText::new(line).size(15.0));
                        }
                    });
            });
        });
    taken.put("chronicle", shown.response.rect);
}

/// The war measured against history: each measure, what came of it, and
/// what came of it in history beneath.
fn measures(ui: &mut Ui, r: &betar_rules::reckoning::Reckoning) {
    use betar_rules::reckoning::Verdict;
    egui::Grid::new("reckoning")
        .num_columns(2)
        .spacing([16.0, 6.0])
        .min_col_width(140.0)
        .show(ui, |ui| {
            for m in &r.measures {
                let color = match m.verdict {
                    Verdict::Better => JUDEAN,
                    Verdict::AsHistory => INK,
                    Verdict::Worse => ROMAN,
                };
                // Each side top-aligned, so the lines pair up however the
                // history wraps.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(m.name, 16.0));
                    ui.label(RichText::new(m.verdict.told()).size(13.0).color(color));
                });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_max_width(400.0);
                    ui.label(RichText::new(&m.yours).size(16.0).color(color));
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("History: {}", m.history))
                                .size(13.0)
                                .color(FADED),
                        )
                        .wrap(),
                    );
                });
                ui.end_row();
            }
        });
}

fn dialogs(
    mut commands: Commands,
    film: Option<Res<crate::film::Film>>,
    mut taken: ResMut<Taken>,
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut screen: ResMut<Screen>,
    mut new_game: MessageWriter<NewGame>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    // The film answers for itself and tells the ending in its own words.
    let filming = film.is_some();
    let mut dialog = |ctx: &egui::Context, add: &mut dyn FnMut(&mut Ui)| {
        let shown = egui::Area::new(egui::Id::new("dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                paper().inner_margin(26).show(ui, |ui| {
                    ui.set_width(580.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.vertical_centered(|ui| add(ui));
                })
            });
        taken.put("dialog", shown.response.rect);
    };
    if let Some(outcome) = session.state().outcome.filter(|_| !filming) {
        let reckoning = betar_rules::reckoning::reckon(session.state());
        let (title, text) = match (&reckoning, outcome) {
            (Some(r), _) => (r.title, r.text),
            (None, Outcome::Seized { clean: true }) => (
                "The trap closes",
                "The train burns in the pass. By the time the legion climbs back up, there is \
                 nothing left but wheel ruts and ashes, and Betar was never seen. Clean.",
            ),
            (None, Outcome::Seized { clean: false }) => (
                "The train burns, at a price",
                "Jerusalem will go hungry this winter. But the cost was high: too many bands lost, \
                 or Betar seen. A cleaner way exists.",
            ),
            (None, Outcome::Escaped) => (
                "The train gets through",
                "The wagons roll into Jerusalem under the eyes of the legion. Was the legion ever \
                 drawn away from the pass?",
            ),
            (None, _) => (
                "The revolt is broken",
                "The last bands are scattered into the desert caves.",
            ),
        };
        let mut again = false;
        dialog(ctx, &mut |ui| {
            let s = session.state();
            ui.label(bold(title, 30.0));
            ui.label(text);
            if let Some(r) = &reckoning {
                ui.separator();
                ui.label(bold(r.summary(), 17.0));
                measures(ui, r);
                ui.separator();
            }
            ui.label(format!(
                "Roman bands lost: {}. Rebel bands lost: {}.",
                s.roman_losses, s.rebel_losses
            ));
            again = ui.button(bold("Rise again   (Enter)", 20.0)).clicked();
        });
        if again {
            let next = session.again();
            session::start(&mut session, &mut screen, &mut new_game, next);
            screen.show_help = false;
        }
    } else if screen.show_help && session.state().goal != Goal::War {
        let mut close = false;
        dialog(ctx, &mut |ui| {
            ui.label(bold("The Ascent of Beth Horon", 30.0));
            ui.label(
                "A supply train of 6 waits at Caesarea with grain and arms for the legion in \
                 Jerusalem. At the end of month 2 it climbs into the pass of Beth Horon; at the \
                 end of month 3 it reaches Jerusalem. The legion, a column of 8, will come down \
                 to meet it in the pass.",
            );
            ui.label(bold("Destroy the train before it gets through.", 19.0).color(JUDEAN));
            ui.label(
                "A train cannot be ambushed while the legion stands with it, nor behind the \
                 walls of a garrisoned town. The legion goes after the loudest place it hears of: \
                 seizing grain, recruiting, storming. Only bands can use the hill track from \
                 Betar to the pass.",
            );
            ui.label(
                RichText::new(
                    "Clean: the train destroyed, at most 2 bands lost, and Betar unseen.",
                )
                .color(FADED),
            );
            close = ui.button(bold("Begin   (Enter)", 20.0)).clicked();
        });
        if close {
            screen.show_help = false;
        }
    } else if screen.show_help {
        let (mut close, mut puzzle, mut film) = (false, false, false);
        dialog(ctx, &mut |ui| {
            ui.label(bold("Judea, 132 CE", 30.0));
            ui.label(format!(
                "Hadrian is gone, and Bar Kokhba has called the country to arms. In month \
                 {SEVERUS}, Julius Severus takes command, with two great columns from Britain and \
                 the Danube. He searches patiently, and starves out places he can surround."
            ));
            ui.label(
                bold(
                    format!("Do better than history. {TARGET} legitimacy within {MONTHS} months would found a state."),
                    19.0,
                )
                .color(JUDEAN),
            );
            ui.label(
                "History crushed the revolt. At the end you are measured against it: Betar, \
                 Jerusalem, Rome's dead, the villages, Rabbi Akiva, legitimacy.",
            );
            ui.label(
                "Raise your banner where the garrison is gone, then mint coins and hold on: every \
                 free place adds legitimacy each month. Only small garrisons can be stormed; \
                 starve the rest by ambushing the columns on their roads. Victories are sung in \
                 the villages, and dead Romans leave weapons and silver for coins.",
            );
            ui.label(
                "But whatever you do in the open raises exposure, and Roman columns march on what \
                 they can see. The red arrows show where they will march. From hiding (exposure 0 \
                 or 1), an ambush is sure, hits half again as hard and costs you less. Better \
                 still, lie in wait on a road a column is foretold to walk. Go to ground in time, \
                 or be ground down. Rome remembers where it bled: its wrath brings columns \
                 back even when they cannot see you, and finding no one, they burn the \
                 villages. Once caught on a road, Rome walks it in battle order.",
            );
            ui.label(
                "The bands in each place keep to their work month after month: lying low, \
                 digging, foraging or recruiting. Fighters eat grain. Recruits need weapons, \
                 and weapons come from dead Romans. Each month also brings one hard choice, \
                 and some answers come back to you.",
            );
            ui.label(
                RichText::new(format!(
                    "Click a place to set its work and give orders: one per place and {ORDERS} \
                     per month. Space ends the month. Drag or WASD to move, right-drag to turn, \
                     wheel to zoom. From the keyboard: Tab picks a place, 1-4 give its \
                     orders, Shift+1-4 set its work, T lies in wait and M marches; F1 \
                     brings this back."
                ))
                .color(FADED),
            );
            ui.add_space(4.0);
            ui.vertical_centered_justified(|ui| {
                close = ui.button(bold("Begin the war   (Enter)", 21.0)).clicked();
            });
            ui.columns(2, |cols| {
                cols[0].vertical_centered_justified(|ui| {
                    puzzle = ui
                        .button(bold("The Ascent of Beth Horon   (B)", 16.0))
                        .on_hover_text("A three-month puzzle: one supply train, one pass")
                        .clicked();
                });
                cols[1].vertical_centered_justified(|ui| {
                    film = ui
                        .button(bold("Watch the war as it went   (H)", 16.0))
                        .on_hover_text(
                            "A film: the revolt as the sources tell it, played by the rules",
                        )
                        .clicked();
                });
            });
        });
        if film {
            session::start(&mut session, &mut screen, &mut new_game, Session::history());
            screen.show_help = false;
            commands.insert_resource(crate::film::Film::new());
        } else if puzzle {
            session::start(
                &mut session,
                &mut screen,
                &mut new_game,
                Session::beth_horon(),
            );
        } else if close {
            screen.show_help = false;
        }
    } else if let Some(p) = session
        .state()
        .dilemma
        .filter(|_| !filming && !screen.dilemma_aside && session.state().planning())
    {
        let (mut picked, mut aside) = (None, false);
        dialog(ctx, &mut |ui| {
            let s = session.state();
            ui.label(RichText::new(format!("Month {}", s.month)).color(FADED));
            ui.label(bold(p.title(), 30.0));
            ui.label(p.text());
            ui.add_space(4.0);
            for (k, c) in p.choices().iter().enumerate() {
                let can = p.affordable(s, c);
                let b = egui::Button::new(bold(format!("{}   {}", k + 1, c.label), 19.0));
                // One width for every choice, the widest one's.
                if ui
                    .add_enabled(can, b.min_size(egui::vec2(360.0, 0.0)))
                    .clicked()
                {
                    picked = Some(k as u8);
                }
                let what = dilemma::describe(&c.deltas);
                let (what, color) = if can {
                    (what, INK)
                } else {
                    (format!("{what}: cannot be paid"), EDGE)
                };
                ui.label(RichText::new(what).size(14.0).color(color));
            }
            ui.add_space(4.0);
            aside = ui
                .button(RichText::new("Look at the map first   (Esc)").color(FADED))
                .clicked();
        });
        if filming {
            // The film gives the answer history gave.
        } else if let Some(k) = picked {
            session.answer(k);
            screen.dilemma_aside = false;
        } else if aside {
            screen.dilemma_aside = true;
        }
    }
}
