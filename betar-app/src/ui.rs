//! The interface, in egui.

use crate::camera::View;
use crate::session::Session;
use crate::terrain::{BUILD, region_pos};
use crate::units::ColumnView;
use betar_rules::{
    GameState, Goal, Holder, Kind, MAX_EXPOSURE, MAX_NOISE, MAX_SUPPORT, MAX_TUNNELS, MINT_COST,
    MONTHS, ORDERS, Order, Outcome, Phase, Posture, RegionId, SEVERUS, STARVING, TARGET, Why,
    dilemma, preview, reinforcements, rome,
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

pub const ORDERS_LIST: [(Order, &str, KeyCode); 4] = [
    (Order::Hide, "Go to ground", KeyCode::Digit1),
    (Order::Ambush, "Ambush a column", KeyCode::Digit2),
    (Order::Storm, "Storm the garrison", KeyCode::Digit3),
    (Order::Proclaim, "Mint coins", KeyCode::Digit4),
];

/// What a posture would do in a place each month, in words.
fn posture_effect(s: &GameState, r: RegionId, p: Posture) -> String {
    let reg = s.region(r);
    match p {
        Posture::LieLow => "Keep still: exposure falls by 1 more each month.".into(),
        Posture::Dig if reg.tunnels >= MAX_TUNNELS => "The tunnels are complete.".into(),
        Posture::Dig => "+1 tunnel a month: harder to find, better cover. Quiet.".into(),
        Posture::Forage if reg.support == 0 => "The villages are stripped bare.".into(),
        Posture::Forage => format!(
            "+{} grain a month, -1 support. Noisy: the Romans hear of it.",
            r.requisition()
        ),
        Posture::Recruit => match s.recruits(r) {
            0 if s.arms == 0 => "No weapons to arm recruits with.".into(),
            0 => "Nobody here will join.".into(),
            n => format!("+{n} fighters a month for {n} weapons, -1 support, +1 exposure. Noisy."),
        },
    }
}

/// The column foretold to walk the road between `r` and `road` this month.
fn foretold_on(s: &GameState, r: RegionId, road: RegionId) -> Option<i32> {
    rome::forecast(s).into_iter().find_map(|i| {
        let to = i.to?;
        let walks = (i.from == r && to == road) || (i.from == road && to == r);
        walks.then(|| s.column(i.column).map(|c| c.strength))?
    })
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hotkeys).add_systems(
            EguiPrimaryContextPass,
            (
                style,
                (labels, top_bar, strip, region_panel, chronicle, dialogs)
                    .chain()
                    .run_if(resource_exists::<FontsReady>),
            )
                .chain(),
        );
    }
}

/// Egui panics on a font family it does not know yet, and only learns of new
/// ones at the start of its next frame.
#[derive(Resource)]
struct FontsReady;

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

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn signed(n: i32) -> String {
    format!("{n:+}")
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

fn hotkeys(keys: Res<ButtonInput<KeyCode>>, mut session: ResMut<Session>) {
    if session.show_help || session.state.outcome.is_some() {
        return;
    }
    if keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]) {
        session.end_month();
    }
    if keys.just_pressed(KeyCode::Escape) {
        session.selected = None;
    }
    if let Some(r) = session.selected {
        for (order, _, key) in ORDERS_LIST {
            if keys.just_pressed(key) && preview(&session.state, r, order).is_ok() {
                session.order(r, order);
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

/// Names over the places, strengths over the columns.
fn labels(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    cam: Single<(&Camera, &GlobalTransform), With<View>>,
    columns: Query<(&ColumnView, &GlobalTransform)>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let (camera, tf) = *cam;
    let spot = |p: Vec3| {
        let q = camera.world_to_viewport(tf, p).ok()?;
        Some(egui::pos2(q.x, q.y))
    };
    let planning = session.state.phase == Phase::Rebels && session.state.outcome.is_none();
    let intents = if planning {
        rome::forecast(&session.state)
    } else {
        vec![]
    };
    for (view, at) in &columns {
        if let (Some(pos), Some(c)) = (
            spot(at.translation() + Vec3::Y * 1.15),
            session.state.column(view.id),
        ) {
            egui::Area::new(egui::Id::new(("column", view.id.0)))
                .order(egui::Order::Background)
                .interactable(false)
                .pivot(Align2::CENTER_BOTTOM)
                .fixed_pos(pos)
                .constrain(false)
                .show(ctx, |ui| {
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
                                        egui::Label::new(
                                            RichText::new(what).size(13.0).color(PAPER),
                                        )
                                        .extend(),
                                    )
                                    .on_hover_text(format!("Next: {}", plan.why.told()));
                                }
                            });
                        });
                });
        }
    }
    for r in RegionId::ALL {
        let Some(pos) = spot(region_pos(r) + Vec3::Y * label_height(r) * BUILD) else {
            continue;
        };
        let reg = session.state.region(r).clone();
        let (_, color) = holder_look(reg.holder());
        let selected = session.selected == Some(r);
        let area = egui::Area::new(egui::Id::new(("region", r.idx())))
            .order(egui::Order::Background)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos)
            .constrain(false)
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
                                let how = if reg.hidden() { "hidden" } else { "seen" };
                                let doing = match reg.posture {
                                    Posture::LieLow => "lying low",
                                    Posture::Dig => "digging",
                                    Posture::Forage => "foraging",
                                    Posture::Recruit => "recruiting",
                                };
                                bits.push(format!("{} {how}, {doing}", reg.fighters));
                            }
                            if reg.garrison > 0 {
                                bits.push(format!("garrison {}", reg.garrison));
                            }
                            if !bits.is_empty() {
                                ui.label(RichText::new(bits.join(", ")).size(14.0));
                            }
                        });
                    });
            });
        if area.response.clicked() {
            session.selected = Some(r);
        }
    }
}

fn top_bar(mut contexts: EguiContexts, mut session: ResMut<Session>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let mut help = false;
    let mut decide = false;
    egui::Area::new(egui::Id::new("top"))
        .anchor(Align2::LEFT_TOP, [14.0, 10.0])
        .show(ctx, |ui| {
            paper().inner_margin(egui::vec2(16.0, 7.0)).show(ui, |ui| {
                let s = &session.state;
                // The row's height up front, so that everything in it lines up.
                ui.spacing_mut().interact_size.y = 30.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    let last = s.last_month();
                    ui.label(bold(format!("Month {} of {last}", s.month.min(last)), 19.0));
                    ui.separator();
                    if let Some(t) = s.train() {
                        ui.label("Supply train");
                        ui.label(
                            bold(format!("{} at {}", t.strength, t.at.name()), 19.0).color(ROMAN),
                        )
                        .on_hover_text("Destroy it before it reaches Jerusalem");
                    } else {
                        ui.label("Legitimacy");
                        ui.label(bold(format!("{} / {TARGET}", s.legitimacy), 19.0).color(JUDEAN));
                        ui.label(RichText::new(signed(s.legitimacy_income())).color(FADED))
                            .on_hover_text("Each month, from the places where your banner flies");
                    }
                    ui.separator();
                    ui.label("Grain");
                    ui.label(bold(s.grain.to_string(), 19.0));
                    let net = s.grain_income() - s.upkeep();
                    let color = if net < 0 { ROMAN } else { FADED };
                    ui.label(RichText::new(signed(net)).color(color))
                        .on_hover_text(format!(
                            "Harvest {}, eaten {}",
                            s.grain_income(),
                            s.upkeep()
                        ));
                    ui.separator();
                    ui.label("Weapons");
                    ui.label(bold(s.arms.to_string(), 19.0))
                        .on_hover_text("Taken from fallen Romans. Recruits need them.");
                    ui.separator();
                    if s.goal == Goal::War {
                        ui.label("Silver");
                        ui.label(bold(s.silver.to_string(), 19.0))
                            .on_hover_text(format!(
                                "Taken from fallen Romans, and overstruck as your own coins: \
                         minting costs {MINT_COST}."
                            ));
                        ui.separator();
                    }
                    ui.label("Fighters");
                    ui.label(bold(s.fighters().to_string(), 19.0));
                    ui.separator();
                    ui.label("Orders");
                    pips(ui, s.orders, ORDERS, JUDEAN);
                    ui.separator();
                    if let Some(p) = s.dilemma.filter(|_| session.dilemma_aside) {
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
    if help {
        session.show_help = true;
    }
    if decide {
        session.dilemma_aside = false;
    }

    let romans = session.state.phase == Phase::Romans && session.state.outcome.is_none();
    let mut end = false;
    egui::Area::new(egui::Id::new("end"))
        .anchor(Align2::RIGHT_BOTTOM, [-14.0, -14.0])
        .show(ctx, |ui| {
            if romans {
                paper().show(ui, |ui| {
                    ui.label(bold("The Romans are moving...", 20.0).color(ROMAN))
                });
            } else {
                let b = egui::Button::new(bold("End the month", 22.0).color(PAPER)).fill(JUDEAN);
                end = ui
                    .add_sized([190.0, 48.0], b)
                    .on_hover_text("Space")
                    .clicked();
            }
        });
    if end {
        session.end_month();
    }
}

fn region_panel(mut contexts: EguiContexts, mut session: ResMut<Session>) {
    let Some(r) = session.selected else { return };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let mut chosen = None;
    let mut chosen_posture = None;
    egui::Area::new(egui::Id::new("panel"))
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
                        let s = &session.state;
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
                                        ui.label(
                                            RichText::new(format!("cut off, starving -{STARVING}"))
                                                .color(ROMAN),
                                        )
                                        .on_hover_text("An ambush cut its supply this month");
                                    }
                                });
                                ui.end_row();
                                ui.label("Exposure")
                                    .on_hover_text("How clearly the Romans see you here");
                                ui.horizontal(|ui| {
                                    pips(ui, reg.exposure, MAX_EXPOSURE, ROMAN);
                                    ui.label(
                                        RichText::new(if reg.hidden() { "hidden" } else { "seen" })
                                            .size(14.0),
                                    );
                                });
                                ui.end_row();
                                ui.label("Tunnels");
                                pips(ui, reg.tunnels, MAX_TUNNELS, INK);
                                ui.end_row();
                                ui.label("Support");
                                pips(ui, reg.support, MAX_SUPPORT, JUDEAN);
                                ui.end_row();
                                ui.label("Noise").on_hover_text(
                                    "What the Romans hear of here, even from hiding. \
                                     Draws columns; fades by 1 a month.",
                                );
                                pips(ui, reg.noise, MAX_NOISE, ROMAN);
                                ui.end_row();
                                if reg.down > 0 {
                                    ui.label("Air").on_hover_text(
                                        "The longer the bands stay down in the tunnels, the \
                                         staler the air, and the easier they are to find.",
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "stale, {} months: +{}% to be found",
                                            reg.down,
                                            s.stale(r)
                                        ))
                                        .color(ROMAN),
                                    );
                                    ui.end_row();
                                }
                            });
                        if reg.fighters > 0 {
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
                        if reg.fighters > 0 {
                            ui.separator();
                            ui.vertical_centered(|ui| {
                                ui.label(bold("Each month", 16.0)).on_hover_text(
                                    "What the bands here do month after month, as the month \
                                     passes to the Romans. Costs no order, but in a month \
                                     you give an order here, it rests.",
                                );
                            });
                            ui.columns(4, |cols| {
                                for (col, p) in cols.iter_mut().zip(Posture::ALL) {
                                    col.vertical_centered_justified(|ui| {
                                        let on = reg.posture == p;
                                        let mut b = egui::Button::new(if on {
                                            RichText::new(p.name()).color(PAPER)
                                        } else {
                                            RichText::new(p.name())
                                        });
                                        if on {
                                            b = b.fill(JUDEAN);
                                        }
                                        if ui.add(b).clicked() && !on {
                                            chosen_posture = Some(p);
                                        }
                                    });
                                }
                            });
                            let mut text = posture_effect(s, r, reg.posture);
                            if reg.acted {
                                text =
                                    format!("Resting this month: an order was given here. {text}");
                            }
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(text).size(14.0));
                            });
                        }
                        ui.separator();
                        ui.vertical_centered(|ui| {
                            ui.label(bold(format!("Orders, {ORDERS} a month"), 16.0));
                            for (n, (order, name, _)) in ORDERS_LIST.into_iter().enumerate() {
                                let title = format!("{}   {name}", n + 1);
                                match preview(s, r, order) {
                                    Ok(text) => {
                                        let size = egui::vec2(ui.available_width(), 28.0);
                                        if ui.add_sized(size, egui::Button::new(title)).clicked() {
                                            chosen = Some(order);
                                        }
                                        ui.label(RichText::new(text).size(14.0));
                                    }
                                    Err(e) => {
                                        let text =
                                            format!("{title}: {}", lower_first(&e.to_string()));
                                        ui.label(RichText::new(text).size(15.0).color(EDGE));
                                    }
                                }
                            }
                        });
                        let can_trap = r
                            .neighbors()
                            .any(|road| preview(s, r, Order::Trap { road }).is_ok());
                        if can_trap {
                            ui.separator();
                            ui.vertical_centered(|ui| {
                                ui.label(bold("Lie in wait on the road to", 16.0))
                                    .on_hover_text(
                                        "Quiet until it springs: the first column to walk the \
                                     road during the Roman phase is struck, as from hiding \
                                     and surer still. If none comes, the order is spent.",
                                    );
                            });
                            for road in r.neighbors() {
                                let coming = foretold_on(s, r, road);
                                ui.horizontal(|ui| {
                                    let b = egui::Button::new(road.name());
                                    if ui.add_sized([120.0, 28.0], b).clicked() {
                                        chosen = Some(Order::Trap { road });
                                    }
                                    let text = match coming {
                                        Some(n) => {
                                            let (kill, lose) = s.trap_odds(r, n).sure();
                                            RichText::new(format!(
                                                "a column of {n} comes: kill {kill}, lose {lose}"
                                            ))
                                            .color(ROMAN)
                                        }
                                        None => RichText::new("no column foretold").color(FADED),
                                    };
                                    ui.label(text.size(14.0));
                                });
                            }
                        }
                        let can_march = r
                            .paths()
                            .any(|to| preview(s, r, Order::March { to, count: 1 }).is_ok());
                        if can_march {
                            ui.separator();
                            ui.vertical_centered(|ui| ui.label(bold("March to", 16.0)));
                            ui.spacing_mut().interact_size.y = 28.0;
                            for to in r.paths() {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [120.0, 28.0],
                                        egui::Label::new(to.name()).halign(egui::Align::Center),
                                    );
                                    let gap = ui.spacing().item_spacing.x;
                                    let wide = (ui.available_width() - gap) / 2.0;
                                    let half = (reg.fighters + 1) / 2;
                                    for (count, what) in [(half, "half"), (reg.fighters, "all")] {
                                        let b = egui::Button::new(format!("{what} ({count})"));
                                        if ui.add_sized([wide, 28.0], b).clicked() {
                                            chosen = Some(Order::March { to, count });
                                        }
                                    }
                                });
                            }
                        }
                    })
            });
        });
    if let Some(order) = chosen {
        session.order(r, order);
    }
    if let Some(p) = chosen_posture {
        session.posture(r, p);
    }
}

/// This month's orders so far, in the order given.
fn strip(mut contexts: EguiContexts, session: Res<Session>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let orders: Vec<_> = session.this_month().collect();
    if orders.is_empty() || session.state.outcome.is_some() {
        return;
    }
    egui::Area::new(egui::Id::new("strip"))
        .anchor(Align2::LEFT_TOP, [14.0, 64.0])
        .interactable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (at, order) in orders {
                    let name = match order {
                        Order::March { to, count } => format!("{count} march to {}", to.name()),
                        Order::Trap { road } => format!("lie in wait toward {}", road.name()),
                        o => ORDERS_LIST
                            .iter()
                            .find(|(x, _, _)| *x == o)
                            .map_or(String::new(), |(_, n, _)| n.to_string()),
                    };
                    paper().inner_margin(egui::vec2(9.0, 3.0)).show(ui, |ui| {
                        ui.label(RichText::new(format!("{}: {name}", at.name())).size(14.0));
                    });
                }
            });
        });
}

fn chronicle(mut contexts: EguiContexts, session: Res<Session>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    egui::Area::new(egui::Id::new("chronicle"))
        .anchor(Align2::LEFT_BOTTOM, [14.0, -14.0])
        .show(ctx, |ui| {
            paper().show(ui, |ui| {
                ui.set_width(380.0);
                ui.horizontal(|ui| {
                    ui.label(bold("Chronicle", 18.0));
                    let m = session.state.month;
                    let war = session.state.goal == Goal::War;
                    if war && (SEVERUS.saturating_sub(4)..SEVERUS).contains(&m) {
                        let d = SEVERUS - 1 - m;
                        ui.label(
                            RichText::new(match d {
                                0 => "Severus takes command next month".to_string(),
                                d => format!("Severus takes command in {} months", d + 1),
                            })
                            .size(14.0)
                            .color(ROMAN),
                        );
                    } else if let Some(next) =
                        (m..=m + 3).find(|&k| war && reinforcements(k).is_some())
                    {
                        let n = reinforcements(next).unwrap_or(0);
                        ui.label(
                            RichText::new(match next - m {
                                0 => format!("{n} Roman bands land this month"),
                                1 => format!("{n} Roman bands land next month"),
                                d => format!("{n} Roman bands land in {d} months"),
                            })
                            .size(14.0)
                            .color(ROMAN),
                        );
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height(130.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (month, line) in &session.state.log {
                            ui.label(RichText::new(format!("{month}.  {line}")).size(15.0));
                        }
                    });
            });
        });
}

fn dialogs(mut contexts: EguiContexts, mut session: ResMut<Session>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let dialog = |ctx: &egui::Context, add: &mut dyn FnMut(&mut Ui)| {
        egui::Area::new(egui::Id::new("dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                paper().inner_margin(26).show(ui, |ui| {
                    ui.set_width(580.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.vertical_centered(|ui| add(ui));
                })
            });
    };
    if let Some(outcome) = session.state.outcome {
        let (title, text) = match outcome {
            Outcome::Established => (
                "Year One of the Redemption of Israel",
                "Your coins pass from hand to hand and your courts sit in the open. Severus holds \
                 the coast and writes to Hadrian for more legions. The worst may still be to \
                 come, but for now there is a Jewish state in Judea.",
            ),
            Outcome::Unfinished => (
                "Betar is besieged",
                "Severus never offered battle. Valley by valley he starved the country out, and \
                 now his legions dig in around Betar.",
            ),
            Outcome::Seized { clean: true } => (
                "The trap closes",
                "The train burns in the pass. By the time the legion climbs back up, there is \
                 nothing left but wheel ruts and ashes, and Betar was never seen. Clean.",
            ),
            Outcome::Seized { clean: false } => (
                "The train burns, at a price",
                "Jerusalem will go hungry this winter. But the cost was high: too many bands lost, \
                 or Betar seen. A cleaner way exists.",
            ),
            Outcome::Escaped => (
                "The train gets through",
                "The wagons roll into Jerusalem under the eyes of the legion. Was the legion ever \
                 drawn away from the pass?",
            ),
            Outcome::Crushed => (
                "The revolt is broken",
                "The last bands are scattered into the desert caves, with their letters and the \
                 keys to houses they will not see again.",
            ),
        };
        let mut again = false;
        dialog(ctx, &mut |ui| {
            let s = &session.state;
            ui.label(bold(title, 30.0));
            ui.label(text);
            let score = match s.goal {
                Goal::War => format!("Legitimacy {} of {TARGET}. ", s.legitimacy),
                Goal::Train { .. } => String::new(),
            };
            ui.label(format!(
                "{score}Roman bands lost: {}. Rebel bands lost: {}.",
                s.roman_losses, s.rebel_losses
            ));
            again = ui.button(bold("Rise again", 20.0)).clicked();
        });
        if again {
            *session = session.again();
            session.show_help = false;
        }
    } else if session.show_help && session.state.goal != Goal::War {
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
            close = ui.button(bold("Begin", 20.0)).clicked();
        });
        if close || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            session.show_help = false;
        }
    } else if session.show_help {
        let (mut close, mut puzzle) = (false, false);
        dialog(ctx, &mut |ui| {
            ui.label(bold("Judea, 132 CE", 30.0));
            ui.label(format!(
                "Hadrian is gone, and Bar Kokhba has called the country to arms. In month \
                 {SEVERUS}, Julius Severus takes command, with two great columns from Britain and \
                 the Danube. He searches patiently, and starves out places he can surround."
            ));
            ui.label(
                bold(
                    format!("Reach {TARGET} legitimacy within {MONTHS} months."),
                    19.0,
                )
                .color(JUDEAN),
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
                 or be ground down.",
            );
            ui.label(
                "The bands in each place keep to their work month after month: lying low, \
                 digging, foraging or recruiting. Fighters eat grain. Recruits need weapons, \
                 and weapons come from dead Romans. Each month also brings one hard choice.",
            );
            ui.label(
                RichText::new(format!(
                    "Click a place to set its work and give orders: one per place and {ORDERS} \
                     per month. Space ends the month. Drag or WASD to move, right-drag to turn, \
                     wheel to zoom."
                ))
                .color(FADED),
            );
            ui.horizontal(|ui| {
                close = ui.button(bold("Begin the war", 20.0)).clicked();
                if ui
                    .button(bold("Or: The Ascent of Beth Horon", 17.0))
                    .on_hover_text("A three-month puzzle: one supply train, one pass")
                    .clicked()
                {
                    puzzle = true;
                }
            });
        });
        if puzzle {
            *session = Session::beth_horon();
        } else if close || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            session.show_help = false;
        }
    } else if let Some(p) = session
        .state
        .dilemma
        .filter(|_| !session.dilemma_aside && session.state.phase == Phase::Rebels)
    {
        let (mut picked, mut aside) = (None, false);
        dialog(ctx, &mut |ui| {
            let s = &session.state;
            ui.label(RichText::new(format!("Month {}", s.month)).color(FADED));
            ui.label(bold(p.title(), 30.0));
            ui.label(p.text());
            ui.add_space(4.0);
            for (k, c) in p.choices().iter().enumerate() {
                let can = p.affordable(s, c);
                let b = egui::Button::new(bold(c.label, 19.0));
                if ui.add_enabled(can, b).clicked() {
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
                .button(RichText::new("Look at the map first").color(FADED))
                .clicked();
        });
        if let Some(k) = picked {
            session.answer(k);
        } else if aside {
            session.dilemma_aside = true;
        }
    }
}
