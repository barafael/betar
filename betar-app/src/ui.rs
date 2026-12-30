//! The interface, in egui. The labels over the world, the top bar, the
//! button that ends the month and the dialogs are Bevy's own: see `labels`,
//! `bar` and `dialogs`.

use crate::session::{Screen, Session};
use betar_rules::{
    GameState, Holder, MAX_EXPOSURE, MAX_NOISE, MAX_SUPPORT, MAX_TUNNELS, MAX_WRATH, ORDERS, Order,
    Posture, Region, RegionId, STARVING, news, posture_preview, preview, rome,
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts, EguiPrimaryContextPass,
    egui::{
        self, Align2, Color32, FontData, FontFamily, FontTweak, Frame, RichText, Stroke, Ui,
        epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    },
};

pub(crate) const INK: Color32 = Color32::from_rgb(0x3a, 0x28, 0x1a);
pub(crate) const FADED: Color32 = Color32::from_rgb(0x7d, 0x66, 0x4c);
pub(crate) const PAPER: Color32 = Color32::from_rgb(0xe9, 0xdf, 0xc8);
pub(crate) const ROMAN: Color32 = Color32::from_rgb(0x96, 0x26, 0x1c);
pub(crate) const JUDEAN: Color32 = Color32::from_rgb(0x2a, 0x45, 0x78);
pub(crate) const EDGE: Color32 = Color32::from_rgb(0xb0, 0x92, 0x62);

pub(crate) fn holder_look(holder: Holder) -> (&'static str, Color32) {
    match holder {
        Holder::Rebels => ("Free", JUDEAN),
        Holder::Romans => ("Roman", ROMAN),
        Holder::Nobody => ("No one's", FADED),
    }
}

/// The keys for the simple orders, in the order of [`Order::SIMPLE`].
pub(crate) fn seen(reg: &Region) -> &'static str {
    if reg.hidden() { "hidden" } else { "seen" }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Taken>().add_systems(
            EguiPrimaryContextPass,
            (
                fit,
                |mut taken: ResMut<Taken>| taken.now.clear(),
                crate::hud::claim,
                style,
                (strip, region_panel, chronicle, film_caption)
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
/// never in. Only the interface zooms: the window and the 3D view keep their
/// scale.
fn fit(
    mut contexts: EguiContexts,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let (w, h) = (window.width(), window.height());
    if w < 1.0 || h < 1.0 {
        return;
    }
    let zoom = (w / LAID_OUT.x).min(h / LAID_OUT.y).clamp(0.55, 1.0);
    if (ctx.zoom_factor() - zoom).abs() > 0.005 {
        ctx.set_zoom_factor(zoom);
        // Bevy's own interface, the labels over the world, zooms with it.
        scale.0 = zoom;
    }
}

/// Egui panics on a font family it does not know yet, and only learns of new
/// ones at the start of its next frame.
#[derive(Resource)]
struct FontsReady;

/// Where the panels sit on screen, so that nothing is drawn over anything
/// else. The labels over the world are placed before the panels, against
/// last frame's.
#[derive(Resource, Default)]
pub(crate) struct Taken {
    now: Vec<(&'static str, egui::Rect)>,
}

impl Taken {
    pub(crate) fn put(&mut self, name: &'static str, rect: egui::Rect) {
        self.now.push((name, rect));
    }

    /// Where a panel is this frame, if it is drawn.
    fn now(&self, name: &str) -> Option<egui::Rect> {
        self.now.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
    }

    /// Whether a rect is clear of every panel drawn so far: before the panels
    /// of this frame, those of the last.
    pub(crate) fn clear_now(&self, rect: egui::Rect) -> bool {
        !self.now.iter().any(|(_, r)| r.intersects(rect))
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
pub(crate) fn end_month(session: &mut Session, screen: &mut Screen) {
    if !session.end_month() {
        screen.dilemma_aside = false;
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
